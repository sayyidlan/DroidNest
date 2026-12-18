//! Embedded binary assets (fonts + logo) as base64 text.
//!
//! The binary files under `assets/` cannot be pushed to GitHub through
//! the connector (UTF-8 text only), so a fresh clone / CI checkout used
//! to fail with `couldn't read ../assets/font.ttf`. The same bytes are
//! stored gzip+base64-encoded under `src/assets_data/*.b64` (plain
//! text, pushable) and decoded once at runtime. Local builds work the
//! same whether or not `assets/` exists.
//!
//! Regenerate after changing an asset:
//! `gzip -9 -c assets/font.ttf | base64 -w 100 > src/assets_data/font.b64`
//! (appicon.b64 is raw base64, decoded by build.rs.)

use std::io::Read;
use std::sync::OnceLock;

fn b64_val(c: u8) -> Option<u8> {
    match c {
        b'A'..=b'Z' => Some(c - b'A'),
        b'a'..=b'z' => Some(c - b'a' + 26),
        b'0'..=b'9' => Some(c - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

fn b64_decode(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let mut acc: u32 = 0;
    let mut nbits = 0;
    for &c in s.as_bytes() {
        if c == b'=' {
            break;
        }
        let Some(v) = b64_val(c) else { continue };
        acc = (acc << 6) | v as u32;
        nbits += 6;
        if nbits >= 8 {
            nbits -= 8;
            out.push((acc >> nbits) as u8);
        }
    }
    out
}

fn decode_gz_b64(s: &str) -> &'static [u8] {
    let gz = b64_decode(s);
    let mut raw = Vec::new();
    flate2::read::GzDecoder::new(&gz[..])
        .read_to_end(&mut raw)
        .expect("embedded asset gzip decode");
    Box::leak(raw.into_boxed_slice())
}

macro_rules! asset {
    ($fn_name:ident, $file:literal) => {
        pub fn $fn_name() -> &'static [u8] {
            static CELL: OnceLock<&'static [u8]> = OnceLock::new();
            *CELL.get_or_init(|| decode_gz_b64(include_str!($file)))
        }
    };
}

asset!(font, "assets_data/font.b64");
asset!(font_arabic, "assets_data/font_arabic.b64");
asset!(font_bengali, "assets_data/font_bengali.b64");
asset!(font_devanagari, "assets_data/font_devanagari.b64");
asset!(font_sans, "assets_data/font_sans.b64");
asset!(serif_latin, "assets_data/serif_latin.b64");
asset!(serif_sc, "assets_data/serif_sc.b64");
asset!(logo_png, "assets_data/logo.b64");
asset!(logo_small_png, "assets_data/logo_small.b64");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_assets_decode() {
        // TTF magic 0x00010000, PNG magic.
        for f in [
            font(),
            font_arabic(),
            font_bengali(),
            font_devanagari(),
            font_sans(),
            serif_latin(),
            serif_sc(),
        ] {
            assert!(f.len() > 10_000);
            assert_eq!(&f[..4], &[0, 1, 0, 0]);
        }
        assert_eq!(font().len(), 2_305_096);
        assert_eq!(&logo_png()[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(logo_png().len(), 93_621);
        assert_eq!(&logo_small_png()[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(logo_small_png().len(), 28_677);
    }
}
