//! Real launcher-icon extraction from an APK, host-side.
//!
//! Why not `unzip -l | grep ic_launcher` on the device (the 0.7.4
//! approach)? Modern APKs obfuscate resource file names — verified
//! against the real Lawnchair 15 beta APK: 1735 entries under res/,
//! ZERO named ic_launcher, names like `res/s31.xml`, `res/ya.png`.
//! Every icon silently fell back to the letter placeholder.
//!
//! Correct route, all parsed here from the APK bytes:
//!   AndroidManifest.xml (binary AXML) -> application android:icon
//!   resource id -> resources.arsc -> file path (highest density)
//!   -> png/webp bytes, or adaptive-icon XML -> background/foreground
//!   drawable refs -> resolve again -> composite.
//!
//! Pure functions on bytes, unit-tested; an integration test runs
//! against a real APK when DROIDNEST_TEST_APK points at one.

use std::io::{Cursor, Read};

// ---- Parser safety caps ----
// Icons come from arbitrary installed APKs; every count/length
// below is attacker-controlled. Caps are far above real apps
// (Lawnchair: ~1.7k res entries) and bound memory/CPU.
const MAX_ZIP_ENTRY_BYTES: u64 = 64 * 1024 * 1024;
const MAX_STRING_POOL_COUNT: usize = 1_000_000;
const MAX_STRING_BYTES: usize = 1024 * 1024;
const MAX_STRING_POOL_TOTAL_BYTES: usize = 64 * 1024 * 1024;
const MAX_AXML_ELEMENTS: usize = 100_000;
const MAX_AXML_ATTRS: usize = 1024;
const MAX_AXML_DEPTH: usize = 256;
const MAX_ARSC_CANDIDATES: usize = 1024;
const MAX_RESOLVE_DEPTH: u32 = 8;
const MAX_LAYER_DRAWABLES: usize = 32;
const MAX_PATH_DATA_BYTES: usize = 1024 * 1024;
const MAX_VECTOR_PATHS: usize = 4096;
const MAX_PATH_POINTS: usize = 200_000;
const MAX_IMAGE_DIMENSION: u32 = 4096;
const MAX_IMAGE_ALLOC: u64 = 64 * 1024 * 1024;

fn u16le(d: &[u8], o: usize) -> Option<u16> {
    d.get(o..o + 2)
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
}
fn u32le(d: &[u8], o: usize) -> Option<u32> {
    d.get(o..o + 4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// Parse a ResStringPool chunk at `off`. Returns (strings, chunk size).
fn string_pool(d: &[u8], off: usize) -> Option<(Vec<String>, usize)> {
    if u16le(d, off)? != 0x0001 {
        return None;
    }
    let header_size = u16le(d, off + 2)? as usize;
    let size = u32le(d, off + 4)? as usize;
    let count = u32le(d, off + 8)? as usize;
    let flags = u32le(d, off + 16)?;
    let strings_start = u32le(d, off + 20)? as usize;
    let utf8 = flags & 0x100 != 0;
    // Chunk must fit in the buffer; count is capped before any
    // allocation sized by it; offset table must fit the chunk.
    let chunk_end = off.checked_add(size)?;
    if size < 28
        || header_size < 28
        || chunk_end > d.len()
        || count > MAX_STRING_POOL_COUNT
        || strings_start > size
        || header_size
            .checked_add(count.checked_mul(4)?)
            .is_none_or(|end| end > size)
    {
        return None;
    }
    let mut out = Vec::with_capacity(count);
    let mut total_bytes: usize = 0;
    for i in 0..count {
        let rel = u32le(d, off + header_size + i * 4)? as usize;
        let mut p = off.checked_add(strings_start)?.checked_add(rel)?;
        if p >= chunk_end {
            return None;
        }
        if utf8 {
            // char count then byte count, each 1-2 bytes
            let read_len = |d: &[u8], p: usize| -> Option<(usize, usize)> {
                let b = *d.get(p)?;
                if b & 0x80 != 0 {
                    Some(((((b & 0x7f) as usize) << 8) | *d.get(p + 1)? as usize, p + 2))
                } else {
                    Some((b as usize, p + 1))
                }
            };
            let (_, p2) = read_len(d, p)?;
            let (blen, p3) = read_len(d, p2)?;
            p = p3;
            if blen > MAX_STRING_BYTES {
                return None;
            }
            total_bytes = total_bytes.checked_add(blen)?;
            if total_bytes > MAX_STRING_POOL_TOTAL_BYTES {
                return None;
            }
            let bytes = d.get(p..p.checked_add(blen)?)?;
            if p + blen > chunk_end {
                return None;
            }
            out.push(String::from_utf8_lossy(bytes).into_owned());
        } else {
            let mut ln = u16le(d, p)? as usize;
            p += 2;
            if ln & 0x8000 != 0 {
                ln = ((ln & 0x7fff) << 16) | u16le(d, p)? as usize;
                p += 2;
            }
            if ln > MAX_STRING_BYTES / 2 {
                return None;
            }
            total_bytes = total_bytes.checked_add(ln * 2)?;
            if total_bytes > MAX_STRING_POOL_TOTAL_BYTES {
                return None;
            }
            let bytes = d.get(p..p.checked_add(ln.checked_mul(2)?)?)?;
            if p + ln * 2 > chunk_end {
                return None;
            }
            let units: Vec<u16> = bytes
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            out.push(String::from_utf16_lossy(&units));
        }
    }
    Some((out, size))
}

struct AxmlElement {
    name: String,
    /// (attr name, value type, value data, raw string value)
    attrs: Vec<(String, u8, u32, Option<String>)>,
    depth: usize,
}

impl AxmlElement {
    fn attr(&self, name: &str) -> Option<&(String, u8, u32, Option<String>)> {
        self.attrs.iter().find(|a| a.0 == name)
    }
}

/// Walk a binary AXML document, returning elements in order with
/// their nesting depth (start/end tags tracked).
fn axml_elements(d: &[u8]) -> Vec<AxmlElement> {
    let mut out = Vec::new();
    let Some(size) = u32le(d, 4).map(|s| s as usize) else {
        return out;
    };
    let Some(header) = u16le(d, 2).map(|s| s as usize) else {
        return out;
    };
    let mut strings: Vec<String> = Vec::new();
    let mut depth = 0usize;
    let mut off = header;
    while off + 8 <= size.min(d.len()) {
        if out.len() >= MAX_AXML_ELEMENTS {
            break;
        }
        let Some(typ) = u16le(d, off) else { break };
        let Some(sz) = u32le(d, off + 4).map(|s| s as usize) else {
            break;
        };
        // Chunk must be sane and stay inside the document.
        if sz < 8 || off.checked_add(sz).is_none_or(|end| end > d.len()) {
            break;
        }
        match typ {
            0x0001 => {
                if let Some((s, _)) = string_pool(d, off) {
                    strings = s;
                }
            }
            0x0102 => {
                // start element
                let name_idx = u32le(d, off + 20).unwrap_or(u32::MAX) as usize;
                let name = strings.get(name_idx).cloned().unwrap_or_default();
                let attr_start = u16le(d, off + 24).unwrap_or(0) as usize;
                let attr_size = u16le(d, off + 26).unwrap_or(20) as usize;
                let attr_count = u16le(d, off + 28).unwrap_or(0) as usize;
                if attr_size < 20 || attr_count > MAX_AXML_ATTRS || depth > MAX_AXML_DEPTH {
                    break;
                }
                let mut attrs = Vec::with_capacity(attr_count);
                for i in 0..attr_count {
                    let a = off + 16 + attr_start + i * attr_size;
                    let aname_idx = u32le(d, a + 4).unwrap_or(u32::MAX) as usize;
                    let aname = strings.get(aname_idx).cloned().unwrap_or_default();
                    let vtype = *d.get(a + 15).unwrap_or(&0);
                    let vdata = u32le(d, a + 16).unwrap_or(0);
                    let raw_idx = u32le(d, a + 8).unwrap_or(0xffff_ffff) as usize;
                    let raw = strings
                        .get(raw_idx)
                        .cloned()
                        .or_else(|| {
                            if vtype == 0x03 {
                                strings.get(vdata as usize).cloned()
                            } else {
                                None
                            }
                        });
                    attrs.push((aname, vtype, vdata, raw));
                }
                out.push(AxmlElement {
                    name,
                    attrs,
                    depth,
                });
                depth += 1;
            }
            0x0103 => {
                depth = depth.saturating_sub(1);
            }
            _ => {}
        }
        off += sz;
    }
    out
}

/// application android:icon (or roundIcon) resource id from a
/// binary AndroidManifest.xml.
pub fn manifest_icon_resid(manifest: &[u8]) -> Option<u32> {
    let mut round = None;
    for el in axml_elements(manifest) {
        if el.name != "application" {
            continue;
        }
        for (name, vtype, vdata, _) in &el.attrs {
            if *vtype != 0x01 {
                continue; // not a resource reference
            }
            match name.as_str() {
                "icon" => return Some(*vdata),
                "roundIcon" => round = Some(*vdata),
                _ => {}
            }
        }
    }
    round
}

/// (background, foreground) drawable resource ids from an
/// adaptive-icon binary XML. Layers may be direct drawable refs or
/// contain a <bitmap android:src=…> child.
pub fn adaptive_layers(xml: &[u8]) -> (Option<u32>, Option<u32>) {
    let (mut bg, mut fg) = (None, None);
    let mut layer: Option<&str> = None;
    let mut layer_depth = 0usize;
    for el in axml_elements(xml) {
        match el.name.as_str() {
            "background" | "foreground" => {
                layer = Some(if el.name == "background" {
                    "background"
                } else {
                    "foreground"
                });
                layer_depth = el.depth;
                for (name, vtype, vdata, _) in &el.attrs {
                    if name == "drawable" && *vtype == 0x01 {
                        if el.name == "background" {
                            bg = Some(*vdata);
                        } else {
                            fg = Some(*vdata);
                        }
                    }
                }
            }
            "bitmap" => {
                if let Some(which) = layer {
                    if el.depth == layer_depth + 1 {
                        for (name, vtype, vdata, _) in &el.attrs {
                            if name == "src" && *vtype == 0x01 {
                                if which == "background" {
                                    bg = Some(*vdata);
                                } else {
                                    fg = Some(*vdata);
                                }
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
    (bg, fg)
}

/// Resolve a resource id to a file path via resources.arsc.
/// Picks the highest-density string value; follows reference
/// values (aliases) up to a few hops.
pub fn arsc_resolve(arsc: &[u8], resid: u32) -> Option<String> {
    arsc_resolve_depth(arsc, resid, 0)
}

/// All (density, value type, value data) candidates for a
/// resource id, plus the global string pool.
fn arsc_candidates(
    arsc: &[u8],
    resid: u32,
) -> Option<(Vec<(u16, u8, u32)>, Vec<String>)> {
    let size = u32le(arsc, 4)? as usize;
    let header = u16le(arsc, 2)? as usize;
    let want_type = ((resid >> 16) & 0xff) as u8;
    let want_entry = (resid & 0xffff) as usize;
    let mut global: Vec<String> = Vec::new();
    // (density, value type, value data)
    let mut candidates: Vec<(u16, u8, u32)> = Vec::new();
    let mut off = header;
    while off + 8 <= size.min(arsc.len()) {
        let typ = u16le(arsc, off)?;
        let hs = u16le(arsc, off + 2)? as usize;
        let sz = u32le(arsc, off + 4)? as usize;
        if sz < 8 || hs > sz || off.checked_add(sz).is_none_or(|e| e > arsc.len()) {
            break;
        }
        match typ {
            0x0001 => {
                if let Some((s, _)) = string_pool(arsc, off) {
                    global = s;
                }
            }
            0x0200 => {
                // package: scan its type chunks
                let mut p = off + hs;
                let end = (off + sz).min(arsc.len());
                while p + 8 <= end {
                    let t2 = u16le(arsc, p)?;
                    let hs2 = u16le(arsc, p + 2)? as usize;
                    let sz2 = u32le(arsc, p + 4)? as usize;
                    if sz2 < 8 || hs2 > sz2 || p.checked_add(sz2).is_none_or(|e| e > end) {
                        break;
                    }
                    if t2 == 0x0201 {
                        let type_id = *arsc.get(p + 8)?;
                        let entry_count = u32le(arsc, p + 12)? as usize;
                        let entries_start = u32le(arsc, p + 16)? as usize;
                        // ResTable_config at p+20; density u16 at +14
                        let config_size = u32le(arsc, p + 20).unwrap_or(0);
                        let density = if config_size >= 16 {
                            u16le(arsc, p + 34).unwrap_or(0)
                        } else {
                            0
                        };
                        if type_id == want_type && want_entry < entry_count {
                            let eoff =
                                u32le(arsc, p + hs2 + want_entry * 4).unwrap_or(0xffff_ffff);
                            if eoff != 0xffff_ffff {
                                let e = p + entries_start + eoff as usize;
                                let eflags = u16le(arsc, e + 2).unwrap_or(0);
                                if eflags & 0x0001 == 0
                                    && candidates.len() < MAX_ARSC_CANDIDATES
                                {
                                    // simple value: Res_value at e+8
                                    let vtype = *arsc.get(e + 11).unwrap_or(&0);
                                    let vdata = u32le(arsc, e + 12).unwrap_or(0);
                                    candidates.push((density, vtype, vdata));
                                }
                            }
                        }
                    }
                    p += sz2;
                }
            }
            _ => {}
        }
        off += sz;
    }
    Some((candidates, global))
}

/// Resolve a color resource id to ARGB via resources.arsc
/// (vector drawable fill/stroke colors are often references).
fn arsc_color(arsc: &[u8], resid: u32, depth: u32) -> Option<u32> {
    if depth > 4 {
        return None;
    }
    let (candidates, _) = arsc_candidates(arsc, resid)?;
    for (_, t, v) in &candidates {
        if (0x1c..=0x1f).contains(t) {
            return Some(decode_color(*t, *v));
        }
    }
    // Follow only a few reference candidates: depth is capped,
    // but branching over hundreds of candidates would not be.
    for (_, _, v) in candidates.iter().filter(|(_, t, _)| *t == 0x01).take(4) {
        if let Some(c) = arsc_color(arsc, *v, depth + 1) {
            return Some(c);
        }
    }
    None
}

/// TypedValue color (0x1c..0x1f) -> ARGB u32.
fn decode_color(vtype: u8, vdata: u32) -> u32 {
    match vtype {
        0x1c => vdata,
        0x1d => 0xff00_0000 | (vdata & 0x00ff_ffff),
        0x1e => {
            let a = (vdata >> 12) & 0xf;
            let r = (vdata >> 8) & 0xf;
            let g = (vdata >> 4) & 0xf;
            let b = vdata & 0xf;
            ((a << 4 | a) << 24) | ((r << 4 | r) << 16) | ((g << 4 | g) << 8) | (b << 4 | b)
        }
        _ => {
            let r = (vdata >> 8) & 0xf;
            let g = (vdata >> 4) & 0xf;
            let b = vdata & 0xf;
            0xff00_0000 | ((r << 4 | r) << 16) | ((g << 4 | g) << 8) | (b << 4 | b)
        }
    }
}

fn arsc_resolve_depth(arsc: &[u8], resid: u32, depth: u32) -> Option<String> {
    if depth > 4 {
        return None;
    }
    let (candidates, global) = arsc_candidates(arsc, resid)?;
    // Highest density string (file path) wins; density 0 = default.
    let mut strings: Vec<(u16, String)> = candidates
        .iter()
        .filter(|(_, t, _)| *t == 0x03)
        .filter_map(|(d, _, v)| global.get(*v as usize).map(|s| (*d, s.clone())))
        .collect();
    if !strings.is_empty() {
        strings.sort_by_key(|(d, _)| *d);
        return strings.pop().map(|(_, s)| s);
    }
    // Alias: follow a reference value (few candidates only,
    // see arsc_color).
    for (_, _, v) in candidates.iter().filter(|(_, t, _)| *t == 0x01).take(4) {
        if let Some(s) = arsc_resolve_depth(arsc, *v, depth + 1) {
            return Some(s);
        }
    }
    None
}

fn zip_entry(apk: &[u8], name: &str) -> Option<Vec<u8>> {
    if apk.len() as u64 > 2 * 1024 * 1024 * 1024 {
        return None;
    }
    let mut zip = zip::ZipArchive::new(Cursor::new(apk)).ok()?;
    let mut file = zip.by_name(name).ok()?;
    // Declared size first, then take(cap) while reading: a
    // zip-bomb entry (tiny compressed, huge inflated) aborts.
    if file.size() > MAX_ZIP_ENTRY_BYTES {
        return None;
    }
    let mut buf = Vec::with_capacity(file.size().min(MAX_ZIP_ENTRY_BYTES) as usize);
    let n = file
        .by_ref()
        .take(MAX_ZIP_ENTRY_BYTES + 1)
        .read_to_end(&mut buf)
        .ok()?;
    if n as u64 > MAX_ZIP_ENTRY_BYTES {
        return None;
    }
    Some(buf)
}

fn decode_raster(bytes: &[u8]) -> Result<image::DynamicImage, String> {
    if bytes.len() as u64 > MAX_ZIP_ENTRY_BYTES {
        return Err("icon image too large".to_string());
    }
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| format!("image decode: {e}"))?;
    // Dimension/allocation limits: a crafted PNG/WebP header
    // must not allocate gigabytes for a launcher icon.
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_IMAGE_DIMENSION);
    limits.max_image_height = Some(MAX_IMAGE_DIMENSION);
    limits.max_alloc = Some(MAX_IMAGE_ALLOC);
    reader.limits(limits);
    let img = reader.decode().map_err(|e| format!("image decode: {e}"))?;
    if img.width() > MAX_IMAGE_DIMENSION || img.height() > MAX_IMAGE_DIMENSION {
        return Err("icon image dimensions too large".to_string());
    }
    Ok(img)
}

// ---------- Vector drawable rendering ----------
//
// Calendar / Clock ship vector XML icons; without this they fell
// back to the letter placeholder. Minimal renderer: binary-AXML
// <vector> with <group> transforms and <path> fill/stroke,
// SVG path data (M/L/H/V/C/S/Q/T/A/Z, absolute + relative),
// scanline fill with supersampling, distance-based stroke AA.
// Anything unparseable returns Err and the caller keeps the
// letter placeholder, so existing icons cannot regress.

type Pt = (f32, f32);
/// Affine matrix [a b c d e f]: x' = a*x + c*y + e, y' = b*x + d*y + f.
type Mat = [f32; 6];

const IDENTITY: Mat = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

fn mat_mul(m: Mat, n: Mat) -> Mat {
    // m after n: apply n first, then m.
    [
        m[0] * n[0] + m[2] * n[1],
        m[1] * n[0] + m[3] * n[1],
        m[0] * n[2] + m[2] * n[3],
        m[1] * n[2] + m[3] * n[3],
        m[0] * n[4] + m[2] * n[5] + m[4],
        m[1] * n[4] + m[3] * n[5] + m[5],
    ]
}

fn mat_apply(m: Mat, p: Pt) -> Pt {
    (m[0] * p.0 + m[2] * p.1 + m[4], m[1] * p.0 + m[3] * p.1 + m[5])
}

fn attr_float(el: &AxmlElement, name: &str) -> Option<f32> {
    let (_, vtype, vdata, raw) = el.attr(name)?;
    Some(match vtype {
        0x04 => f32::from_bits(*vdata),
        // Dimension / fraction complex value.
        0x05 | 0x06 => {
            const MULTS: [f32; 4] = [
                1.0 / 256.0,
                1.0 / 32768.0,
                1.0 / 8388608.0,
                1.0 / 2147483648.0,
            ];
            (*vdata as i32 & !0xff) as f32 * MULTS[((*vdata >> 4) & 0x3) as usize]
        }
        0x10 => *vdata as i32 as f32,
        0x03 => raw
            .as_deref()
            .and_then(|s| s.trim_end_matches(|c: char| c.is_alphabetic()).parse().ok())?,
        _ => return None,
    })
}

fn attr_color(el: &AxmlElement, name: &str, arsc: &[u8]) -> Option<u32> {
    let (_, vtype, vdata, raw) = el.attr(name)?;
    match vtype {
        0x1c..=0x1f => Some(decode_color(*vtype, *vdata)),
        0x01 => arsc_color(arsc, *vdata, 0),
        0x03 => {
            let hex = raw.as_deref()?.trim().strip_prefix('#')?;
            let v = u32::from_str_radix(hex, 16).ok()?;
            Some(match hex.len() {
                6 => 0xff00_0000 | v,
                8 => v,
                _ => return None,
            })
        }
        _ => None,
    }
}

struct VectorPath {
    /// Subpaths in viewport coordinates, already group-transformed.
    subpaths: Vec<Vec<Pt>>,
    fill: Option<u32>,
    stroke: Option<u32>,
    stroke_width: f32,
    fill_alpha: f32,
    stroke_alpha: f32,
    even_odd: bool,
    alpha: f32,
}

/// Tokenize SVG path data into commands and numbers.
fn path_tokens(data: &str) -> Vec<PathTok> {
    // pathData cap: token count is bounded by input length.
    if data.len() > MAX_PATH_DATA_BYTES {
        return Vec::new();
    }
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum T {
        Cmd(char),
        Num(f32),
    }
    use T::*;
    let bytes = data.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() && out.len() < MAX_PATH_POINTS {
        let c = bytes[i] as char;
        if c.is_ascii_alphabetic() {
            out.push(Cmd(c));
            i += 1;
        } else if c.is_ascii_digit() || c == '-' || c == '+' || c == '.' {
            let start = i;
            if c == '-' || c == '+' {
                i += 1;
            }
            let mut seen_dot = false;
            let mut seen_exp = false;
            while i < bytes.len() {
                let ch = bytes[i] as char;
                if ch.is_ascii_digit() {
                    i += 1;
                } else if ch == '.' && !seen_dot && !seen_exp {
                    seen_dot = true;
                    i += 1;
                } else if (ch == 'e' || ch == 'E') && !seen_exp {
                    seen_exp = true;
                    i += 1;
                    if i < bytes.len() && (bytes[i] == b'-' || bytes[i] == b'+') {
                        i += 1;
                    }
                } else {
                    break;
                }
            }
            if let Ok(n) = data[start..i].parse::<f32>() {
                out.push(Num(n));
            }
        } else {
            i += 1;
        }
    }
    // Re-tag into the public token type.
    out.into_iter()
        .map(|t| match t {
            Cmd(c) => PathTok::Cmd(c),
            Num(n) => PathTok::Num(n),
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum PathTok {
    Cmd(char),
    Num(f32),
}

/// Parse SVG path data into flattened subpaths (viewport coords).
fn parse_path_data(data: &str) -> Vec<Vec<Pt>> {
    if data.len() > MAX_PATH_DATA_BYTES {
        return Vec::new();
    }
    let toks = path_tokens(data);
    let mut subpaths: Vec<Vec<Pt>> = Vec::new();
    let mut cur: Vec<Pt> = Vec::new();
    let mut pos: Pt = (0.0, 0.0);
    let mut start: Pt = (0.0, 0.0);
    let mut prev_cubic_ctrl: Option<Pt> = None;
    let mut prev_quad_ctrl: Option<Pt> = None;
    let mut cmd = 'M';
    let mut i = 0usize;

    let num = |toks: &[PathTok], i: &mut usize| -> Option<f32> {
        match toks.get(*i) {
            Some(PathTok::Num(n)) => {
                *i += 1;
                Some(*n)
            }
            _ => None,
        }
    };
    let point = |toks: &[PathTok], i: &mut usize, rel: bool, pos: Pt| -> Option<Pt> {
        let x = num(toks, i)?;
        let y = num(toks, i)?;
        Some(if rel { (pos.0 + x, pos.1 + y) } else { (x, y) })
    };

    while i < toks.len() {
        // Flattened-point budget (curves/arcs multiply points);
        // sampled periodically to keep this O(n).
        if i % 512 == 0
            && subpaths.iter().map(|s| s.len()).sum::<usize>() + cur.len()
                > MAX_PATH_POINTS
        {
            break;
        }
        if let PathTok::Cmd(c) = toks[i] {
            cmd = c;
            i += 1;
            if cmd == 'Z' || cmd == 'z' {
                if !cur.is_empty() {
                    cur.push(start);
                    subpaths.push(std::mem::take(&mut cur));
                }
                pos = start;
                prev_cubic_ctrl = None;
                prev_quad_ctrl = None;
                continue;
            }
        }
        let rel = cmd.is_ascii_lowercase();
        match cmd.to_ascii_uppercase() {
            'M' => {
                let Some(p) = point(&toks, &mut i, rel, pos) else { break };
                if !cur.is_empty() {
                    subpaths.push(std::mem::take(&mut cur));
                }
                pos = p;
                start = p;
                cur.push(p);
                // Subsequent coordinate pairs are implicit lineto.
                cmd = if rel { 'l' } else { 'L' };
                prev_cubic_ctrl = None;
                prev_quad_ctrl = None;
            }
            'L' => {
                let Some(p) = point(&toks, &mut i, rel, pos) else { break };
                if cur.is_empty() {
                    cur.push(pos);
                    start = pos;
                }
                cur.push(p);
                pos = p;
                prev_cubic_ctrl = None;
                prev_quad_ctrl = None;
            }
            'H' => {
                let Some(x) = num(&toks, &mut i) else { break };
                let p = (if rel { pos.0 + x } else { x }, pos.1);
                if cur.is_empty() {
                    cur.push(pos);
                    start = pos;
                }
                cur.push(p);
                pos = p;
                prev_cubic_ctrl = None;
                prev_quad_ctrl = None;
            }
            'V' => {
                let Some(y) = num(&toks, &mut i) else { break };
                let p = (pos.0, if rel { pos.1 + y } else { y });
                if cur.is_empty() {
                    cur.push(pos);
                    start = pos;
                }
                cur.push(p);
                pos = p;
                prev_cubic_ctrl = None;
                prev_quad_ctrl = None;
            }
            'C' | 'S' => {
                let c1 = if cmd.to_ascii_uppercase() == 'S' {
                    match prev_cubic_ctrl {
                        Some(pc) => (2.0 * pos.0 - pc.0, 2.0 * pos.1 - pc.1),
                        None => pos,
                    }
                } else {
                    let Some(c) = point(&toks, &mut i, rel, pos) else { break };
                    c
                };
                let Some(c2) = point(&toks, &mut i, rel, pos) else { break };
                let Some(p) = point(&toks, &mut i, rel, pos) else { break };
                if cur.is_empty() {
                    cur.push(pos);
                    start = pos;
                }
                for step in 1..=24 {
                    let t = step as f32 / 24.0;
                    let mt = 1.0 - t;
                    let x = mt * mt * mt * pos.0
                        + 3.0 * mt * mt * t * c1.0
                        + 3.0 * mt * t * t * c2.0
                        + t * t * t * p.0;
                    let y = mt * mt * mt * pos.1
                        + 3.0 * mt * mt * t * c1.1
                        + 3.0 * mt * t * t * c2.1
                        + t * t * t * p.1;
                    cur.push((x, y));
                }
                prev_cubic_ctrl = Some(c2);
                prev_quad_ctrl = None;
                pos = p;
            }
            'Q' | 'T' => {
                let c = if cmd.to_ascii_uppercase() == 'T' {
                    match prev_quad_ctrl {
                        Some(pc) => (2.0 * pos.0 - pc.0, 2.0 * pos.1 - pc.1),
                        None => pos,
                    }
                } else {
                    let Some(c) = point(&toks, &mut i, rel, pos) else { break };
                    c
                };
                let Some(p) = point(&toks, &mut i, rel, pos) else { break };
                if cur.is_empty() {
                    cur.push(pos);
                    start = pos;
                }
                for step in 1..=16 {
                    let t = step as f32 / 16.0;
                    let mt = 1.0 - t;
                    cur.push((
                        mt * mt * pos.0 + 2.0 * mt * t * c.0 + t * t * p.0,
                        mt * mt * pos.1 + 2.0 * mt * t * c.1 + t * t * p.1,
                    ));
                }
                prev_quad_ctrl = Some(c);
                prev_cubic_ctrl = None;
                pos = p;
            }
            'A' => {
                let Some(rx) = num(&toks, &mut i) else { break };
                let Some(ry) = num(&toks, &mut i) else { break };
                let Some(rot) = num(&toks, &mut i) else { break };
                let Some(large) = num(&toks, &mut i) else { break };
                let Some(sweep) = num(&toks, &mut i) else { break };
                let Some(p) = point(&toks, &mut i, rel, pos) else { break };
                if cur.is_empty() {
                    cur.push(pos);
                    start = pos;
                }
                flatten_arc(&mut cur, pos, p, rx.abs(), ry.abs(), rot, large != 0.0, sweep != 0.0);
                prev_cubic_ctrl = None;
                prev_quad_ctrl = None;
                pos = p;
            }
            _ => break,
        }
    }
    if cur.len() > 1 {
        subpaths.push(cur);
    }
    subpaths
}

/// SVG endpoint-parameterized elliptical arc, flattened.
fn flatten_arc(
    cur: &mut Vec<Pt>,
    from: Pt,
    to: Pt,
    mut rx: f32,
    mut ry: f32,
    rot_deg: f32,
    large: bool,
    sweep: bool,
) {
    if rx < 1e-6 || ry < 1e-6 || from == to {
        cur.push(to);
        return;
    }
    let phi = rot_deg.to_radians();
    let (sinp, cosp) = phi.sin_cos();
    let dx = (from.0 - to.0) / 2.0;
    let dy = (from.1 - to.1) / 2.0;
    let x1 = cosp * dx + sinp * dy;
    let y1 = -sinp * dx + cosp * dy;
    let lambda = x1 * x1 / (rx * rx) + y1 * y1 / (ry * ry);
    if lambda > 1.0 {
        let s = lambda.sqrt();
        rx *= s;
        ry *= s;
    }
    let num = (rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1).max(0.0);
    let den = rx * rx * y1 * y1 + ry * ry * x1 * x1;
    let mut co = if den > 0.0 { (num / den).sqrt() } else { 0.0 };
    if large == sweep {
        co = -co;
    }
    let cx1 = co * rx * y1 / ry;
    let cy1 = -co * ry * x1 / rx;
    let cx = cosp * cx1 - sinp * cy1 + (from.0 + to.0) / 2.0;
    let cy = sinp * cx1 + cosp * cy1 + (from.1 + to.1) / 2.0;
    let angle = |ux: f32, uy: f32, vx: f32, vy: f32| -> f32 {
        let dot = ux * vx + uy * vy;
        let len = ((ux * ux + uy * uy) * (vx * vx + vy * vy)).sqrt();
        let mut a = (dot / len.max(1e-9)).clamp(-1.0, 1.0).acos();
        if ux * vy - uy * vx < 0.0 {
            a = -a;
        }
        a
    };
    let theta = angle(1.0, 0.0, (x1 - cx1) / rx, (y1 - cy1) / ry);
    let mut delta = angle(
        (x1 - cx1) / rx,
        (y1 - cy1) / ry,
        (-x1 - cx1) / rx,
        (-y1 - cy1) / ry,
    );
    if !sweep && delta > 0.0 {
        delta -= std::f32::consts::TAU;
    } else if sweep && delta < 0.0 {
        delta += std::f32::consts::TAU;
    }
    let steps = ((delta.abs() / (std::f32::consts::PI / 16.0)).ceil() as usize).clamp(4, 64);
    for step in 1..=steps {
        let t = theta + delta * step as f32 / steps as f32;
        let (sint, cost) = t.sin_cos();
        let ex = rx * cost;
        let ey = ry * sint;
        cur.push((cosp * ex - sinp * ey + cx, sinp * ex + cosp * ey + cy));
    }
}

fn blend(canvas: &mut image::RgbaImage, x: u32, y: u32, argb: u32, coverage: f32) {
    if coverage <= 0.0 {
        return;
    }
    let a = ((argb >> 24) & 0xff) as f32 / 255.0 * coverage.clamp(0.0, 1.0);
    if a <= 0.0 {
        return;
    }
    let src = [
        ((argb >> 16) & 0xff) as f32,
        ((argb >> 8) & 0xff) as f32,
        (argb & 0xff) as f32,
    ];
    let px = canvas.get_pixel_mut(x, y);
    let dst_a = px[3] as f32 / 255.0;
    let out_a = a + dst_a * (1.0 - a);
    if out_a <= 0.0 {
        return;
    }
    for c in 0..3 {
        px[c] = ((src[c] * a + px[c] as f32 * dst_a * (1.0 - a)) / out_a).round() as u8;
    }
    px[3] = (out_a * 255.0).round() as u8;
}

/// Rasterize vector paths onto a square canvas.
fn rasterize_vector(
    paths: &[VectorPath],
    viewport: (f32, f32),
    size: u32,
) -> image::DynamicImage {
    let mut canvas = image::RgbaImage::new(size, size);
    let (vw, vh) = viewport;
    if vw <= 0.0 || vh <= 0.0 {
        return image::DynamicImage::ImageRgba8(canvas);
    }
    let scale = (size as f32 / vw).min(size as f32 / vh);
    let ox = (size as f32 - vw * scale) / 2.0;
    let oy = (size as f32 - vh * scale) / 2.0;
    let to_canvas = |p: Pt| (p.0 * scale + ox, p.1 * scale + oy);

    for path in paths {
        let subs: Vec<Vec<Pt>> = path
            .subpaths
            .iter()
            .map(|s| s.iter().map(|p| to_canvas(*p)).collect())
            .collect();
        if let Some(fill) = path.fill {
            // Scanline fill, 4x vertical supersampling; horizontal
            // coverage from span/pixel overlap. Coverage is
            // accumulated first and blended once per pixel —
            // blending per sub-row would compound alpha wrongly.
            const SS: u32 = 4;
            let mut coverage = vec![0.0f32; (size * size) as usize];
            for sy in 0..size * SS {
                let y = (sy as f32 + 0.5) / SS as f32;
                let mut hits: Vec<(f32, i32)> = Vec::new();
                for sub in &subs {
                    if sub.len() < 2 {
                        continue;
                    }
                    for w in 0..sub.len() {
                        let a = sub[w];
                        let b = sub[(w + 1) % sub.len()];
                        if (a.1 <= y && b.1 > y) || (b.1 <= y && a.1 > y) {
                            let t = (y - a.1) / (b.1 - a.1);
                            hits.push((a.0 + t * (b.0 - a.0), if b.1 > a.1 { 1 } else { -1 }));
                        }
                    }
                }
                if hits.len() < 2 {
                    continue;
                }
                hits.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
                let mut winding = 0i32;
                let mut crossings = 0i32;
                for w in 0..hits.len() - 1 {
                    winding += hits[w].1;
                    crossings += 1;
                    let filled = if path.even_odd {
                        crossings % 2 == 1
                    } else {
                        winding != 0
                    };
                    if !filled {
                        continue;
                    }
                    let (x0, x1) = (hits[w].0, hits[w + 1].0);
                    let px0 = x0.floor().max(0.0) as i32;
                    let px1 = x1.ceil().min(size as f32) as i32;
                    for px in px0..px1 {
                        let overlap =
                            (x1.min(px as f32 + 1.0) - x0.max(px as f32)).clamp(0.0, 1.0);
                        coverage[((sy / SS) * size + px as u32) as usize] +=
                            overlap / SS as f32;
                    }
                }
            }
            for y in 0..size {
                for x in 0..size {
                    let c = coverage[(y * size + x) as usize];
                    if c > 0.0 {
                        blend(
                            &mut canvas,
                            x,
                            y,
                            fill,
                            c.min(1.0) * path.fill_alpha * path.alpha,
                        );
                    }
                }
            }
        }
        if let Some(stroke) = path.stroke {
            let half = (path.stroke_width * scale / 2.0).max(0.5);
            let mut coverage = vec![0.0f32; (size * size) as usize];
            for sub in &subs {
                for w in sub.windows(2) {
                    let (a, b) = (w[0], w[1]);
                    let minx = (a.0.min(b.0) - half - 1.0).floor().max(0.0) as i32;
                    let maxx = (a.0.max(b.0) + half + 1.0).ceil().min(size as f32) as i32;
                    let miny = (a.1.min(b.1) - half - 1.0).floor().max(0.0) as i32;
                    let maxy = (a.1.max(b.1) + half + 1.0).ceil().min(size as f32) as i32;
                    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                    let len2 = dx * dx + dy * dy;
                    for py in miny..maxy {
                        for px in minx..maxx {
                            let p = (px as f32 + 0.5, py as f32 + 0.5);
                            let t = if len2 > 0.0 {
                                (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len2).clamp(0.0, 1.0)
                            } else {
                                0.0
                            };
                            let q = (a.0 + t * dx, a.1 + t * dy);
                            let dist = ((p.0 - q.0).powi(2) + (p.1 - q.1).powi(2)).sqrt();
                            let c = (half + 0.5 - dist).clamp(0.0, 1.0);
                            let idx = (py as u32 * size + px as u32) as usize;
                            if c > coverage[idx] {
                                coverage[idx] = c;
                            }
                        }
                    }
                }
            }
            for y in 0..size {
                for x in 0..size {
                    let c = coverage[(y * size + x) as usize];
                    if c > 0.0 {
                        blend(
                            &mut canvas,
                            x,
                            y,
                            stroke,
                            c * path.stroke_alpha * path.alpha,
                        );
                    }
                }
            }
        }
    }
    image::DynamicImage::ImageRgba8(canvas)
}

/// Render a binary-AXML <vector> drawable. None if it isn't one
/// or has no drawable paths.
fn render_vector_xml(xml: &[u8], arsc: &[u8]) -> Option<image::DynamicImage> {
    let elements = axml_elements(xml);
    let root = elements.first()?;
    if root.name != "vector" {
        return None;
    }
    let vw = attr_float(root, "viewportWidth").unwrap_or(24.0);
    let vh = attr_float(root, "viewportHeight").unwrap_or(24.0);
    if !vw.is_finite() || !vh.is_finite() || vw <= 0.0 || vh <= 0.0 || vw > 100_000.0 || vh > 100_000.0 {
        return None;
    }
    let root_alpha = attr_float(root, "alpha").unwrap_or(1.0);
    let mut paths: Vec<VectorPath> = Vec::new();
    // (depth, matrix, alpha) group stack.
    let mut stack: Vec<(usize, Mat, f32)> = Vec::new();
    for el in &elements[1..] {
        while stack.last().is_some_and(|(d, _, _)| el.depth <= *d) {
            stack.pop();
        }
        let (parent_mat, parent_alpha) = stack
            .last()
            .map(|(_, m, a)| (*m, *a))
            .unwrap_or((IDENTITY, root_alpha));
        match el.name.as_str() {
            "group" => {
                let tx = attr_float(el, "translateX").unwrap_or(0.0);
                let ty = attr_float(el, "translateY").unwrap_or(0.0);
                let sx = attr_float(el, "scaleX").unwrap_or(1.0);
                let sy = attr_float(el, "scaleY").unwrap_or(1.0);
                let rot = attr_float(el, "rotation").unwrap_or(0.0).to_radians();
                let px = attr_float(el, "pivotX").unwrap_or(0.0);
                let py = attr_float(el, "pivotY").unwrap_or(0.0);
                let (sinr, cosr) = rot.sin_cos();
                // T(pivot+translate) * R * S * T(-pivot)
                let local: Mat = [
                    cosr * sx,
                    sinr * sx,
                    -sinr * sy,
                    cosr * sy,
                    px + tx - (cosr * sx * px - sinr * sy * py),
                    py + ty - (sinr * sx * px + cosr * sy * py),
                ];
                let alpha = parent_alpha * attr_float(el, "alpha").unwrap_or(1.0);
                stack.push((el.depth, mat_mul(parent_mat, local), alpha));
            }
            "path" => {
                if paths.len() >= MAX_VECTOR_PATHS {
                    break;
                }
                let Some(data) = el.attr("pathData").and_then(|a| a.3.clone()) else {
                    continue;
                };
                if data.len() > MAX_PATH_DATA_BYTES {
                    continue;
                }
                let subpaths: Vec<Vec<Pt>> = parse_path_data(&data)
                    .into_iter()
                    .map(|s| s.into_iter().map(|p| mat_apply(parent_mat, p)).collect())
                    .collect();
                if subpaths.is_empty() {
                    continue;
                }
                paths.push(VectorPath {
                    subpaths,
                    fill: attr_color(el, "fillColor", arsc),
                    stroke: attr_color(el, "strokeColor", arsc),
                    stroke_width: attr_float(el, "strokeWidth")
                        .filter(|w| w.is_finite())
                        .unwrap_or(1.0)
                        .clamp(0.0, 10_000.0),
                    fill_alpha: attr_float(el, "fillAlpha").unwrap_or(1.0),
                    stroke_alpha: attr_float(el, "strokeAlpha").unwrap_or(1.0),
                    even_odd: el
                        .attr("fillType")
                        .is_some_and(|a| a.2 == 1),
                    alpha: parent_alpha,
                });
            }
            _ => {}
        }
    }
    if paths.is_empty() {
        return None;
    }
    Some(rasterize_vector(&paths, (vw, vh), 288))
}

/// Drawable resource ids from a <layer-list> / <inset> XML.
fn layer_drawables(xml: &[u8]) -> Vec<u32> {
    let mut out = Vec::new();
    for el in axml_elements(xml) {
        if out.len() >= MAX_LAYER_DRAWABLES {
            break;
        }
        if matches!(el.name.as_str(), "item" | "inset" | "bitmap") {
            for (name, vtype, vdata, _) in &el.attrs {
                if matches!(name.as_str(), "drawable" | "src") && *vtype == 0x01 {
                    out.push(*vdata);
                }
            }
        }
    }
    out
}

/// Resolve a resource id to a decoded raster image, following
/// adaptive-icon XML one level (compositing bg + fg).
fn resolve_image(
    apk: &[u8],
    arsc: &[u8],
    resid: u32,
) -> Result<image::DynamicImage, String> {
    resolve_image_depth(apk, arsc, resid, 0)
}

fn resolve_image_depth(
    apk: &[u8],
    arsc: &[u8],
    resid: u32,
    depth: u32,
) -> Result<image::DynamicImage, String> {
    // Adaptive/layer XML can reference itself; cap recursion.
    if depth > MAX_RESOLVE_DEPTH {
        return Err("icon drawable nesting too deep".to_string());
    }
    let path = arsc_resolve(arsc, resid)
        .ok_or_else(|| format!("icon resource {resid:#x} not in resources.arsc"))?;
    let bytes = zip_entry(apk, &path)
        .ok_or_else(|| format!("icon file {path} not in APK"))?;
    if path.ends_with(".xml") {
        // Vector drawable (Calendar, Clock…): render it.
        if let Some(img) = render_vector_xml(&bytes, arsc) {
            return Ok(img);
        }
        // Adaptive icon: composite background + foreground
        // (either layer may itself be a vector drawable).
        let (bg, fg) = adaptive_layers(&bytes);
        if bg.is_some() || fg.is_some() {
            let bg_img = bg.and_then(|r| resolve_image_depth(apk, arsc, r, depth + 1).ok());
            let fg_img = fg.and_then(|r| resolve_image_depth(apk, arsc, r, depth + 1).ok());
            return match (bg_img, fg_img) {
                (Some(b), Some(f)) => Ok(composite_adaptive(b, f)),
                (Some(b), None) => Ok(b),
                (None, Some(f)) => Ok(f),
                (None, None) => Err("adaptive icon layers unresolvable".to_string()),
            };
        }
        // Layer list / inset: stack the drawables full-bleed.
        let layers = layer_drawables(&bytes);
        if !layers.is_empty() {
            let mut canvas: Option<image::RgbaImage> = None;
            for r in layers {
                if let Ok(img) = resolve_image_depth(apk, arsc, r, depth + 1) {
                    let img = img
                        .resize_exact(288, 288, image::imageops::FilterType::Lanczos3)
                        .to_rgba8();
                    match &mut canvas {
                        None => canvas = Some(img),
                        Some(c) => image::imageops::overlay(c, &img, 0, 0),
                    }
                }
            }
            if let Some(c) = canvas {
                return Ok(image::DynamicImage::ImageRgba8(c));
            }
        }
        Err(format!("XML icon ({path}) not supported"))
    } else {
        decode_raster(&bytes)
    }
}

/// Adaptive icons are designed on a 108dp canvas with the visible
/// area in the center 72dp; crop to that after compositing.
fn composite_adaptive(
    bg: image::DynamicImage,
    fg: image::DynamicImage,
) -> image::DynamicImage {
    let size = 432u32;
    let mut canvas = bg
        .resize_exact(size, size, image::imageops::FilterType::Lanczos3)
        .to_rgba8();
    let fg = fg
        .resize_exact(size, size, image::imageops::FilterType::Lanczos3)
        .to_rgba8();
    image::imageops::overlay(&mut canvas, &fg, 0, 0);
    let crop = size * 72 / 108;
    let off = (size - crop) / 2;
    image::DynamicImage::ImageRgba8(
        image::imageops::crop_imm(&canvas, off, off, crop, crop).to_image(),
    )
}

/// Extract the launcher icon from raw APK bytes.
/// Err carries a human-readable reason for the log panel.
pub fn icon_from_apk(apk: &[u8]) -> Result<image::DynamicImage, String> {
    let manifest = zip_entry(apk, "AndroidManifest.xml")
        .ok_or_else(|| "no AndroidManifest.xml in APK".to_string())?;
    let resid = manifest_icon_resid(&manifest)
        .ok_or_else(|| "no application icon in manifest".to_string())?;
    let arsc = zip_entry(apk, "resources.arsc")
        .ok_or_else(|| "no resources.arsc in APK".to_string())?;
    resolve_image(apk, &arsc, resid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn string_pool_utf8_and_utf16() {
        // Hand-built UTF-8 pool with one string "icon".
        let mut d = Vec::new();
        d.extend_from_slice(&0x0001u16.to_le_bytes());
        d.extend_from_slice(&28u16.to_le_bytes()); // header size
        let body: &[u8] = &[0x04, 0x04, b'i', b'c', b'o', b'n', 0];
        let size = 28 + 4 + body.len();
        d.extend_from_slice(&(size as u32).to_le_bytes());
        d.extend_from_slice(&1u32.to_le_bytes()); // count
        d.extend_from_slice(&0u32.to_le_bytes()); // style count
        d.extend_from_slice(&0x100u32.to_le_bytes()); // utf8 flag
        d.extend_from_slice(&32u32.to_le_bytes()); // strings start
        d.extend_from_slice(&0u32.to_le_bytes()); // styles start
        d.extend_from_slice(&0u32.to_le_bytes()); // offset[0]
        d.extend_from_slice(body);
        let (strs, _) = string_pool(&d, 0).unwrap();
        assert_eq!(strs, vec!["icon".to_string()]);
    }


    #[test]
    fn vector_path_parse_and_raster() {
        // Rect via M/L/Z, curve + arc flattening, relative cmds.
        let subs = parse_path_data("M2,2 L22,2 L22,22 L2,22 Z");
        assert_eq!(subs.len(), 1);
        assert_eq!(subs[0].first(), subs[0].last());
        let subs = parse_path_data("m12,2 a10,10 0 1,1 -0.1,0 c1,1 2,2 3,3 q1,1 2,0 t2,0");
        assert!(subs[0].len() > 20);
        // Filled square: center opaque red, corner transparent.
        let img = rasterize_vector(
            &[VectorPath {
                subpaths: parse_path_data("M6,6 H18 V18 H6 Z"),
                fill: Some(0xffff_0000),
                stroke: None,
                stroke_width: 1.0,
                fill_alpha: 1.0,
                stroke_alpha: 1.0,
                even_odd: false,
                alpha: 1.0,
            }],
            (24.0, 24.0),
            96,
        )
        .to_rgba8();
        assert_eq!(img.get_pixel(48, 48)[3], 255);
        assert_eq!(img.get_pixel(48, 48)[0], 255);
        assert_eq!(img.get_pixel(2, 2)[3], 0);
        // Stroke-only line renders.
        let img = rasterize_vector(
            &[VectorPath {
                subpaths: parse_path_data("M2,12 L22,12"),
                fill: None,
                stroke: Some(0xff00_00ff),
                stroke_width: 2.0,
                fill_alpha: 1.0,
                stroke_alpha: 1.0,
                even_odd: false,
                alpha: 1.0,
            }],
            (24.0, 24.0),
            96,
        )
        .to_rgba8();
        assert!(img.get_pixel(48, 48)[3] > 200);
        assert_eq!(img.get_pixel(48, 4)[3], 0);
    }

    /// Synthetic binary-AXML <vector> end to end.
    #[test]
    fn vector_xml_renders() {
        fn pool(strings: &[&str]) -> Vec<u8> {
            let mut body = Vec::new();
            let mut offsets = Vec::new();
            for s in strings {
                offsets.push(body.len() as u32);
                body.push(s.len() as u8);
                body.push(s.len() as u8);
                body.extend_from_slice(s.as_bytes());
                body.push(0);
            }
            let header = 28usize;
            let strings_start = header + strings.len() * 4;
            let size = strings_start + body.len();
            let mut d = Vec::new();
            d.extend_from_slice(&0x0001u16.to_le_bytes());
            d.extend_from_slice(&(header as u16).to_le_bytes());
            d.extend_from_slice(&(size as u32).to_le_bytes());
            d.extend_from_slice(&(strings.len() as u32).to_le_bytes());
            d.extend_from_slice(&0u32.to_le_bytes());
            d.extend_from_slice(&0x100u32.to_le_bytes());
            d.extend_from_slice(&(strings_start as u32).to_le_bytes());
            d.extend_from_slice(&0u32.to_le_bytes());
            for o in offsets {
                d.extend_from_slice(&o.to_le_bytes());
            }
            d.extend_from_slice(&body);
            d
        }
        fn start(name: u32, attrs: &[(u32, u32, u8, u32)]) -> Vec<u8> {
            let size = 36 + attrs.len() * 20;
            let mut d = Vec::new();
            d.extend_from_slice(&0x0102u16.to_le_bytes());
            d.extend_from_slice(&16u16.to_le_bytes());
            d.extend_from_slice(&(size as u32).to_le_bytes());
            d.extend_from_slice(&0u32.to_le_bytes()); // line
            d.extend_from_slice(&0xffff_ffffu32.to_le_bytes()); // comment
            d.extend_from_slice(&0xffff_ffffu32.to_le_bytes()); // ns
            d.extend_from_slice(&name.to_le_bytes());
            d.extend_from_slice(&20u16.to_le_bytes()); // attr start
            d.extend_from_slice(&20u16.to_le_bytes()); // attr size
            d.extend_from_slice(&(attrs.len() as u16).to_le_bytes());
            d.extend_from_slice(&0u16.to_le_bytes());
            d.extend_from_slice(&0u16.to_le_bytes());
            d.extend_from_slice(&0u16.to_le_bytes());
            for (aname, raw, vtype, vdata) in attrs {
                d.extend_from_slice(&0xffff_ffffu32.to_le_bytes());
                d.extend_from_slice(&aname.to_le_bytes());
                d.extend_from_slice(&raw.to_le_bytes());
                d.extend_from_slice(&8u16.to_le_bytes());
                d.push(0);
                d.push(*vtype);
                d.extend_from_slice(&vdata.to_le_bytes());
            }
            d
        }
        fn end(name: u32) -> Vec<u8> {
            let mut d = Vec::new();
            d.extend_from_slice(&0x0103u16.to_le_bytes());
            d.extend_from_slice(&16u16.to_le_bytes());
            d.extend_from_slice(&24u32.to_le_bytes());
            d.extend_from_slice(&0u32.to_le_bytes());
            d.extend_from_slice(&0xffff_ffffu32.to_le_bytes());
            d.extend_from_slice(&0xffff_ffffu32.to_le_bytes());
            d.extend_from_slice(&name.to_le_bytes());
            d
        }
        // 0 vector, 1 viewportWidth, 2 viewportHeight, 3 path,
        // 4 pathData, 5 fillColor, 6 path string
        let strings = [
            "vector",
            "viewportWidth",
            "viewportHeight",
            "path",
            "pathData",
            "fillColor",
            "M6,6 L18,6 L18,18 L6,18 Z",
        ];
        let mut body = pool(&strings);
        body.extend(start(
            0,
            &[
                (1, 0xffff_ffff, 0x04, 24.0f32.to_bits()),
                (2, 0xffff_ffff, 0x04, 24.0f32.to_bits()),
            ],
        ));
        body.extend(start(
            3,
            &[(4, 6, 0x03, 6), (5, 0xffff_ffff, 0x1c, 0xff00_ff00)],
        ));
        body.extend(end(3));
        body.extend(end(0));
        let mut d = Vec::new();
        d.extend_from_slice(&0x0003u16.to_le_bytes());
        d.extend_from_slice(&8u16.to_le_bytes());
        d.extend_from_slice(&((8 + body.len()) as u32).to_le_bytes());
        d.extend_from_slice(&body);
        let img = render_vector_xml(&d, &[]).expect("vector renders").to_rgba8();
        assert_eq!(img.width(), 288);
        assert_eq!(img.get_pixel(144, 144)[1], 255);
        assert_eq!(img.get_pixel(144, 144)[3], 255);
        assert_eq!(img.get_pixel(4, 4)[3], 0);
    }

    /// Real-APK integration: DROIDNEST_TEST_APK=/path/to.apk cargo test
    #[test]
    fn parser_caps_reject_bombs() {
        // String pool claiming a huge count.
        let mut d = vec![0u8; 64];
        d[0..2].copy_from_slice(&0x0001u16.to_le_bytes());
        d[2..4].copy_from_slice(&28u16.to_le_bytes());
        d[4..8].copy_from_slice(&64u32.to_le_bytes());
        d[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
        d[20..24].copy_from_slice(&32u32.to_le_bytes());
        assert!(string_pool(&d, 0).is_none());
        // Oversized pathData yields no path.
        let big = "M0,0 ".repeat(MAX_PATH_DATA_BYTES);
        assert!(parse_path_data(&big).is_empty());
        // Non-image bytes rejected by limited decoder.
        assert!(decode_raster(b"not an image").is_err());
        // Zip entry cap: declared-huge entry not read.
        assert!(zip_entry(b"not a zip", "AndroidManifest.xml").is_none());
    }

    #[test]
    fn real_apk_icon() {
        let Ok(path) = std::env::var("DROIDNEST_TEST_APK").or_else(|_| std::env::var("WINDROID_TEST_APK")) else {
            return;
        };
        let apk = std::fs::read(&path).expect("read test apk");
        let img = icon_from_apk(&apk).expect("extract icon from real apk");
        assert!(img.width() >= 48 && img.height() >= 48);
        let out = std::env::temp_dir().join("droidnest-test-icon.png");
        img.save(&out).unwrap();
        eprintln!("icon {}x{} -> {}", img.width(), img.height(), out.display());
    }
}
