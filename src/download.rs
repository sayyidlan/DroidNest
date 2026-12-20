//! HTTPS download (ureq; rustls + bundled Mozilla roots primary,
//! OS-store native-tls fallback — see `agent`).
//!
//! No child process is spawned, so nothing can flash on screen.
//! Downloads are resumable (Range request against the `.part`
//! file), size-checked against the server's declared length, and
//! SHA-256 verified when the expected digest is known (GitHub
//! Release assets publish one). A partial or corrupt file is
//! never renamed into place — the old "incomplete package" bugs
//! (declared-complete-but-wasn't, guessed minimum sizes) must not
//! come back.

use crate::i18n::{log_fill, log_strings};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// Hard ceiling for any single downloaded file (runtime package,
/// Google component, APK). The largest legitimate file is the
/// ~1.4 GB runtime zip; 8 GiB leaves generous headroom while a
/// hostile/broken server cannot fill the disk.
pub(crate) const MAX_DOWNLOAD_BYTES: u64 = 8 * 1024 * 1024 * 1024;
/// Cap for JSON/XML metadata bodies (GitHub release, Google repo).
pub(crate) const MAX_API_BODY_BYTES: u64 = 16 * 1024 * 1024;
pub(crate) const USER_AGENT: &str = concat!("DroidNest/", env!("CARGO_PKG_VERSION"));

fn build_agent(provider: ureq::tls::TlsProvider, roots: ureq::tls::RootCerts) -> ureq::Agent {
    // https_only: no plaintext fetch and no redirect downgrade to
    // http, for every caller (runtime, Google, Lawnchair, Magisk,
    // update check). http_status_as_error off: callers check the
    // status themselves (206/416 resume handling needs the raw
    // status, not an opaque error).
    ureq::Agent::config_builder()
        .https_only(true)
        .http_status_as_error(false)
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .provider(provider)
                .root_certs(roots)
                .build(),
        )
        .build()
        .new_agent()
}

/// Primary TLS stack: rustls with the bundled Mozilla root
/// store (webpki-roots). This deliberately does NOT depend on
/// the OS certificate store. The previous stack — native-tls
/// (Windows SChannel) with webpki roots injected as
/// user-specified roots and built-in roots disabled — failed on
/// a real Windows machine switching Android versions with
/// "native-tls: unable to find any user-specified roots in the
/// final cert chain" before any byte was downloaded. rustls
/// verifies GitHub/Google chains identically on every OS.
pub(crate) fn agent() -> ureq::Agent {
    // ring provider, installed once; ignore "already installed".
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
    build_agent(
        ureq::tls::TlsProvider::Rustls,
        ureq::tls::RootCerts::WebPki,
    )
}

/// Fallback TLS stack: native-tls (SChannel / Secure Transport /
/// OpenSSL) trusting the OS certificate store. Covers networks
/// where TLS is intercepted by a locally installed CA (Clash /
/// antivirus / corporate proxy) that Mozilla roots rightly
/// reject but the OS store was told to trust. Never the old
/// webpki-into-SChannel combination that broke chain building.
fn agent_fallback() -> ureq::Agent {
    build_agent(
        ureq::tls::TlsProvider::NativeTls,
        ureq::tls::RootCerts::PlatformVerifier,
    )
}

/// True for errors where the other TLS stack might succeed:
/// certificate/TLS failures and connection-level IO. HTTP
/// status, bad URI and timeouts are not retried (the fallback
/// would hit the same wall and only double the wait).
fn tls_fallback_worth_trying(e: &ureq::Error) -> bool {
    matches!(
        e,
        ureq::Error::Tls(_) | ureq::Error::Io(_) | ureq::Error::ConnectionFailed
    )
}

/// GET with TLS fallback: rustls+webpki first, OS-store
/// native-tls second. Every network caller goes through here
/// so a certificate-store problem on one stack can never again
/// block runtime/version/update downloads outright. Both
/// stacks verify certificates fully; there is no
/// accept-invalid-certs path anywhere.
pub(crate) fn http_get(
    url: &str,
    headers: &[(&str, &str)],
) -> Result<ureq::http::Response<ureq::Body>, String> {
    let attempt = |agent: ureq::Agent| {
        let mut req = agent.get(url);
        for (k, v) in headers {
            req = req.header(*k, *v);
        }
        req.call()
    };
    match attempt(agent()) {
        Ok(resp) => Ok(resp),
        Err(e) if tls_fallback_worth_trying(&e) => attempt(agent_fallback())
            .map_err(|e2| format!("{e} (fallback TLS also failed: {e2})")),
        Err(e) => Err(e.to_string()),
    }
}

/// Validate an https URL: scheme exactly https, a plain DNS host
/// (optionally restricted to `allowed_hosts`), no userinfo, no
/// non-443 port, no whitespace/control/quote/backslash anywhere,
/// and `%` only as a well-formed %XX escape. Returns the host.
pub(crate) fn validate_https_url(
    url: &str,
    allowed_hosts: Option<&[&str]>,
) -> Result<String, String> {
    let bad = || "invalid or non-https URL".to_string();
    if url.len() > 4096
        || url.chars().any(|c| {
            c.is_control() || c.is_whitespace() || matches!(c, '"' | '\'' | '`' | '\\' | '<' | '>' | '^' | '|' | '{' | '}')
        })
    {
        return Err(bad());
    }
    // `%` must be a %XX escape, never a bare percent (cmd/env
    // expansion bait, malformed encoding).
    let bytes = url.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len()
                || !bytes[i + 1].is_ascii_hexdigit()
                || !bytes[i + 2].is_ascii_hexdigit()
            {
                return Err(bad());
            }
            i += 3;
        } else {
            i += 1;
        }
    }
    let rest = url
        .strip_prefix("https://")
        .ok_or_else(bad)?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return Err(bad());
    }
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) if !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) => {
            (h, Some(p))
        }
        _ => (authority, None),
    };
    if port.is_some_and(|p| p != "443") {
        return Err(bad());
    }
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty()
        || host.len() > 253
        || host.starts_with(['.', '-'])
        || host.ends_with('-')
        || host.contains("..")
        || !host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
        || !host.contains('.')
    {
        return Err(bad());
    }
    if let Some(allowed) = allowed_hosts {
        if !allowed.iter().any(|a| *a == host) {
            return Err(bad());
        }
    }
    Ok(host)
}

fn valid_sha256_hex(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Parse `Content-Range: bytes <start>-<end>/<total|*>`.
fn parse_content_range(v: &str) -> Option<(u64, u64, Option<u64>)> {
    let rest = v.trim().strip_prefix("bytes ")?;
    let (range, total) = rest.split_once('/')?;
    let (start, end) = range.split_once('-')?;
    let start: u64 = start.trim().parse().ok()?;
    let end: u64 = end.trim().parse().ok()?;
    if end < start {
        return None;
    }
    let total = if total.trim() == "*" {
        None
    } else {
        Some(total.trim().parse().ok()?)
    };
    Some((start, end, total))
}

/// Progress snapshot for the UI: bytes done, total if known,
/// current speed in bytes/sec (smoothed).
#[derive(Clone, Copy, Default)]
pub struct Progress {
    pub done: u64,
    pub total: Option<u64>,
    pub speed: u64,
}

impl Progress {
    pub fn pct(&self) -> u8 {
        match self.total {
            Some(t) if t > 0 => ((self.done.saturating_mul(100)) / t).min(100) as u8,
            _ => 0,
        }
    }
}

/// Download `url` to `dest`, resuming from an existing `.part`
/// file when the server honours Range. `expected_size` /
/// `expected_sha256` come from the release metadata when known;
/// the finished file must match both exactly or it is rejected
/// (and the `.part` kept for resume only when it is a strict
/// prefix — a size/hash mismatch on a complete-length file means
/// corruption, so it is deleted rather than resumed forever).
pub fn download_resumable(
    url: &str,
    dest: &Path,
    expected_size: Option<u64>,
    expected_sha256: Option<&str>,
    progress: &dyn Fn(Progress),
) -> Result<PathBuf, String> {
    download_resumable_inner(url, dest, expected_size, expected_sha256, progress, true)
}

fn download_resumable_inner(
    url: &str,
    dest: &Path,
    expected_size: Option<u64>,
    expected_sha256: Option<&str>,
    progress: &dyn Fn(Progress),
    may_restart: bool,
) -> Result<PathBuf, String> {
    // https only, always: custom runtime URLs included. A plain
    // http link is rejected before any request is made.
    validate_https_url(url, None)
        .map_err(|e| log_fill(&log_fill(&log_strings().err_failed, "what", "download"), "error", &e))?;
    if let Some(size) = expected_size {
        if size == 0 || size > MAX_DOWNLOAD_BYTES {
            return Err(log_strings().err_size_mismatch);
        }
    }
    if let Some(want) = expected_sha256 {
        // A malformed digest must fail closed, never silently
        // degrade to "no verification".
        if !valid_sha256_hex(want) {
            return Err(log_strings().err_checksum);
        }
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| log_fill(&log_fill(&log_strings().err_create, "what", "download"), "error", &e.to_string()))?;
    }
    // Append, don't replace the extension: runtime.zip.part-00 and
    // part-01 must not share one .part file.
    let part = PathBuf::from(format!("{}.part", dest.display()));
    // A symlinked .part would let the download write through to
    // an arbitrary file; never resume through one.
    if part
        .symlink_metadata()
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(false)
    {
        let _ = std::fs::remove_file(&part);
    }
    let mut have = part.metadata().map(|m| m.len()).unwrap_or(0);
    if have > MAX_DOWNLOAD_BYTES {
        let _ = std::fs::remove_file(&part);
        have = 0;
    }
    if let Some(size) = expected_size {
        if have > size {
            // Longer than the real file: corrupt, start over.
            let _ = std::fs::remove_file(&part);
            have = 0;
        } else if have == size && have > 0 {
            // Already complete (e.g. crashed before rename):
            // verify and finalize instead of asking the server
            // for a range past EOF (416) and re-downloading.
            let ok = match expected_sha256 {
                Some(want) => sha256_file(&part)
                    .map(|got| got.eq_ignore_ascii_case(want))
                    .unwrap_or(false),
                None => true,
            };
            if ok {
                let _ = std::fs::remove_file(dest);
                std::fs::rename(&part, dest).map_err(|e| {
                    log_fill(
                        &log_fill(&log_strings().err_write, "what", &dest.display().to_string()),
                        "error",
                        &e.to_string(),
                    )
                })?;
                progress(Progress { done: have, total: expected_size, speed: 0 });
                return Ok(dest.to_path_buf());
            }
            let _ = std::fs::remove_file(&part);
            have = 0;
        }
    }

    let range = format!("bytes={have}-");
    let mut headers: Vec<(&str, &str)> = vec![("User-Agent", USER_AGENT)];
    if have > 0 {
        headers.push(("Range", &range));
    }
    let mut resp = http_get(url, &headers).map_err(|e| log_fill(&log_fill(&log_strings().err_failed, "what", "download"), "error", &e))?;
    let status = resp.status().as_u16();
    if status == 416 && have > 0 && may_restart {
        // Range not satisfiable: our .part does not match the
        // server's file (changed/truncated upstream). Drop it
        // and restart once from zero instead of failing forever.
        drop(resp);
        let _ = std::fs::remove_file(&part);
        return download_resumable_inner(
            url,
            dest,
            expected_size,
            expected_sha256,
            progress,
            false,
        );
    }
    let resumed = status == 206 && have > 0;
    if status != 200 && !resumed {
        return Err(log_fill(&log_strings().err_http, "status", &status.to_string()));
    }
    let body_len = resp.body().content_length();
    if resumed {
        // A 206 must prove it continues exactly where our .part
        // ends; otherwise appending splices two different files.
        let cr = resp
            .headers()
            .get("content-range")
            .and_then(|v| v.to_str().ok())
            .and_then(parse_content_range);
        let range_len_ok = match (cr, body_len) {
            (Some((start, end, _)), Some(bl)) => end - start + 1 == bl,
            (Some(_), None) => true,
            _ => false,
        };
        let total_ok = match (cr, expected_size) {
            (Some((_, _, Some(t))), Some(size)) => t == size,
            (Some((_, _, Some(t))), None) => t <= MAX_DOWNLOAD_BYTES,
            (Some(_), _) => true,
            _ => false,
        };
        if cr.map(|(start, _, _)| start) != Some(have) || !range_len_ok || !total_ok {
            drop(resp);
            let _ = std::fs::remove_file(&part);
            if may_restart {
                return download_resumable_inner(
                    url,
                    dest,
                    expected_size,
                    expected_sha256,
                    progress,
                    false,
                );
            }
            return Err(log_strings().err_size_mismatch);
        }
    }
    if !resumed {
        have = 0; // server ignored Range; full body follows
    }
    let total = expected_size.or_else(|| body_len.map(|b| b + have));
    // Download cap: exact expected size when known, else the
    // declared total, else the hard ceiling. Overshoot aborts
    // (and the oversized .part is deleted, never resumed).
    let cap = total
        .map(|t| t.min(MAX_DOWNLOAD_BYTES))
        .unwrap_or(MAX_DOWNLOAD_BYTES);
    if total.is_some_and(|t| t > MAX_DOWNLOAD_BYTES)
        || body_len.is_some_and(|b| have + b > cap)
    {
        drop(resp);
        let _ = std::fs::remove_file(&part);
        return Err(log_strings().err_size_mismatch);
    }

    let mut file = if resumed {
        std::fs::OpenOptions::new()
            .append(true)
            .open(&part)
            .map_err(|e| log_fill(&log_fill(&log_strings().err_open, "what", &part.display().to_string()), "error", &e.to_string()))?
    } else {
        std::fs::File::create(&part)
            .map_err(|e| log_fill(&log_fill(&log_strings().err_create, "what", &part.display().to_string()), "error", &e.to_string()))?
    };
    let mut reader = resp.body_mut().as_reader();
    let mut buf = vec![0u8; 256 * 1024];
    let mut done = have;
    let mut last_report = std::time::Instant::now();
    let mut last_done = done;
    let mut speed: u64 = 0;
    progress(Progress { done, total, speed: 0 });
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| log_fill(&log_strings().err_download_interrupted, "error", &e.to_string()))?;
        if n == 0 {
            break;
        }
        if done + n as u64 > cap {
            // Abort on overshoot without writing the excess.
            drop(file);
            let _ = std::fs::remove_file(&part);
            return Err(log_strings().err_size_mismatch);
        }
        file.write_all(&buf[..n])
            .map_err(|e| log_fill(&log_fill(&log_strings().err_write, "what", &part.display().to_string()), "error", &e.to_string()))?;
        done += n as u64;
        if last_report.elapsed() >= std::time::Duration::from_millis(250) {
            let dt = last_report.elapsed().as_secs_f64();
            let inst = ((done - last_done) as f64 / dt) as u64;
            speed = if speed == 0 { inst } else { (speed * 3 + inst) / 4 };
            last_report = std::time::Instant::now();
            last_done = done;
            progress(Progress { done, total, speed });
        }
    }
    file.flush().ok();
    drop(file);

    // Completeness: exact size when known, never a guessed minimum.
    if let Some(size) = total {
        if done < size {
            return Err(log_fill(
                &log_fill(&log_strings().err_incomplete, "done", &done.to_string()),
                "size",
                &size.to_string(),
            ));
        }
        if done > size {
            let _ = std::fs::remove_file(&part);
            return Err(log_strings().err_size_mismatch);
        }
    }
    if done == 0 {
        let _ = std::fs::remove_file(&part);
        return Err(log_strings().err_empty);
    }
    if let Some(want) = expected_sha256 {
        let got = sha256_file(&part)?;
        if !got.eq_ignore_ascii_case(want) {
            let _ = std::fs::remove_file(&part);
            return Err(log_strings().err_checksum);
        }
    }
    let _ = std::fs::remove_file(dest);
    std::fs::rename(&part, dest).map_err(|e| log_fill(&log_fill(&log_strings().err_write, "what", &dest.display().to_string()), "error", &e.to_string()))?;
    progress(Progress { done, total, speed });
    Ok(dest.to_path_buf())
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file =
        std::fs::File::open(path).map_err(|e| log_fill(&log_fill(&log_strings().err_open, "what", &path.display().to_string()), "error", &e.to_string()))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| log_fill(&log_fill(&log_strings().err_read, "what", &path.display().to_string()), "error", &e.to_string()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

/// Simple one-shot download (Lawnchair APK): percent callback,
/// resumable underneath.
pub fn download_to(
    url: &str,
    dest: &Path,
    progress: &dyn Fn(u8),
) -> Result<PathBuf, String> {
    // Only caller is the Lawnchair APK from its official GitHub
    // release. No digest is published in a form we can pin here,
    // so pin the origin instead: https + github.com exactly
    // (redirects stay https via the agent), size capped by
    // download_resumable.
    validate_https_url(url, Some(&["github.com"]))
        .map_err(|e| log_fill(&log_fill(&log_strings().err_failed, "what", "download"), "error", &e))?;
    download_resumable(url, dest, None, None, &|p| progress(p.pct()))
}

/// One downloadable piece of the runtime package.
#[derive(Clone, Debug)]
pub struct RuntimePart {
    pub name: String,
    pub url: String,
    pub size: u64,
    pub sha256: Option<String>,
}

pub const RELEASE_API: &str =
    "https://api.github.com/repos/sayyidlan/DroidNest/releases/latest";

/// Fallback release carrying the Windows runtime package. The
/// v1.1.0 release ships `DroidNest.exe` without re-uploading the
/// unchanged 1.36 GB `runtime.zip`, so when the latest release
/// has no runtime asset the v1.0.0 asset is used instead (same
/// size/digest verification via the API metadata).
pub const RUNTIME_FALLBACK_API: &str =
    "https://api.github.com/repos/sayyidlan/DroidNest/releases/tags/v1.0.0";

/// Runtime package asset base name for this OS. Windows keeps the
/// historic `runtime.zip`; Linux/macOS packages must be named
/// `runtime-linux.zip` / `runtime-macos.zip` (split parts:
/// `runtime-linux.zip.part-00`, …) so a Windows runtime — whose
/// emulator/adb binaries cannot run elsewhere — is never offered
/// to the wrong OS.
pub fn runtime_asset_base() -> &'static str {
    match crate::platform::os_key() {
        "linux" => "runtime-linux.zip",
        "macos" => "runtime-macos.zip",
        _ => "runtime.zip",
    }
}

/// Ask GitHub for the latest release and pick the runtime assets
/// for this OS: a single zip if published, otherwise split parts
/// in order. Sizes and SHA-256 digests come from the API, so
/// verification uses exact expected values, never guesses.
fn fetch_release_body(url: &str) -> Result<String, String> {
    let mut resp = http_get(
        url,
        &[
            ("User-Agent", USER_AGENT),
            ("Accept", "application/vnd.github+json"),
        ],
    )
    .map_err(|e| log_fill(&log_strings().err_release, "error", &e))?;
    if resp.status().as_u16() != 200 {
        return Err(log_fill(
            &log_strings().err_http,
            "status",
            &resp.status().as_u16().to_string(),
        ));
    }
    resp.body_mut()
        .with_config()
        .limit(4 * 1024 * 1024)
        .read_to_string()
        .map_err(|e| log_fill(&log_strings().err_release, "error", &e.to_string()))
}

/// Only a latest release with no runtime asset at all falls
/// back; malformed metadata/digests fail closed as before.
fn should_fallback_to_v100(err: &str) -> bool {
    err == log_strings().err_no_asset
}

pub fn fetch_runtime_parts() -> Result<Vec<RuntimePart>, String> {
    let body = fetch_release_body(RELEASE_API)?;
    match parse_runtime_parts(&body) {
        Err(e) if should_fallback_to_v100(&e) => {
            let fallback = fetch_release_body(RUNTIME_FALLBACK_API)?;
            parse_runtime_parts(&fallback)
        }
        other => other,
    }
}

/// True when the error is exactly "latest release has no such
/// asset" — the one case where another source may be tried.
/// Malformed metadata / missing digest / wrong host are NOT
/// this: those fail closed and must never silently reroute.
pub(crate) fn is_no_asset_error(err: &str) -> bool {
    err == log_strings().err_no_asset
}

/// Release asset base name for an Android-version runtime
/// package: `runtime-android13.zip` on Windows,
/// `runtime-android13-linux.zip` / `-macos.zip` elsewhere (same
/// per-OS rule as runtime_asset_base — a Windows package must
/// never be offered to Linux/macOS). Split parts append
/// `.part-NN` as usual.
pub fn version_asset_base(slug: &str) -> String {
    match crate::platform::os_key() {
        "linux" => format!("runtime-android{slug}-linux.zip"),
        "macos" => format!("runtime-android{slug}-macos.zip"),
        _ => format!("runtime-android{slug}.zip"),
    }
}

/// Fetch one Android-version runtime package from the latest
/// GitHub release. No v1.0.0 fallback: that release predates
/// version packages, and "asset absent" is a meaningful answer
/// the caller may handle (Google system-image assembly).
/// Size + SHA-256 verification is identical to the bundled
/// runtime: digest-less or malformed assets fail closed.
pub fn fetch_version_parts(slug: &str) -> Result<Vec<RuntimePart>, String> {
    let body = fetch_release_body(RELEASE_API)?;
    parse_runtime_parts_for(&body, &version_asset_base(slug))
}

pub fn parse_runtime_parts(json: &str) -> Result<Vec<RuntimePart>, String> {
    parse_runtime_parts_for(json, runtime_asset_base())
}

/// parse_runtime_parts for an explicit asset base name (the
/// Android-version packages). All validation is shared: exact
/// name or `<base>.part-NN`, https on github.com only, exact
/// size, well-formed SHA-256 digest required.
pub fn parse_runtime_parts_for(json: &str, base: &str) -> Result<Vec<RuntimePart>, String> {
    if json.len() as u64 > MAX_API_BODY_BYTES {
        return Err(log_fill(&log_strings().err_release, "error", "release metadata too large"));
    }
    let v: serde_json::Value =
        serde_json::from_str(json).map_err(|e| log_fill(&log_strings().err_release, "error", &e.to_string()))?;
    let assets = v
        .get("assets")
        .and_then(|a| a.as_array())
        .ok_or_else(|| log_fill(&log_strings().err_release, "error", "no assets"))?;
    if assets.len() > 512 {
        return Err(log_fill(&log_strings().err_release, "error", "too many assets"));
    }
    // (part index; None = single zip, part)
    let mut found: Vec<(Option<u32>, RuntimePart)> = Vec::new();
    for a in assets {
        let name = a.get("name").and_then(|n| n.as_str()).unwrap_or("");
        // Filename validation: exactly the base name, or
        // `<base>.part-NN` with a 2-3 digit index. Anything else
        // claiming to be a runtime asset (path separators, ADS
        // colon, trailing dot/space, odd suffix) is rejected,
        // never joined onto the exe folder.
        let index: Option<Option<u32>> = if name == base {
            Some(None)
        } else if let Some(suffix) = name
            .strip_prefix(base)
            .and_then(|r| r.strip_prefix(".part-"))
        {
            if (2..=3).contains(&suffix.len())
                && suffix.bytes().all(|b| b.is_ascii_digit())
            {
                suffix.parse::<u32>().ok().map(Some)
            } else {
                None
            }
        } else {
            None
        };
        let Some(index) = index else { continue };
        if found.iter().any(|(i, p)| *i == index || p.name == name) {
            return Err(log_fill(&log_strings().err_release, "error", "duplicate runtime asset"));
        }
        let url = a
            .get("browser_download_url")
            .and_then(|u| u.as_str())
            .unwrap_or("")
            .to_string();
        // Official package: https on github.com only.
        validate_https_url(&url, Some(&["github.com"]))
            .map_err(|e| log_fill(&log_strings().err_release, "error", &e))?;
        let size = a.get("size").and_then(|s| s.as_u64()).unwrap_or(0);
        if size == 0 || size > MAX_DOWNLOAD_BYTES {
            return Err(log_fill(&log_strings().err_release, "error", "bad runtime asset size"));
        }
        // Digest fail-closed: GitHub publishes sha256 for release
        // assets; a runtime asset without a well-formed digest
        // is not downloaded unverified.
        let sha256 = a
            .get("digest")
            .and_then(|d| d.as_str())
            .and_then(|d| d.strip_prefix("sha256:"))
            .filter(|d| valid_sha256_hex(d))
            .map(|d| d.to_ascii_lowercase());
        let Some(sha256) = sha256 else {
            return Err(log_fill(&log_strings().err_release, "error", "runtime asset missing sha256 digest"));
        };
        found.push((
            index,
            RuntimePart {
                name: name.to_string(),
                url,
                size,
                sha256: Some(sha256),
            },
        ));
    }
    // Single zip wins; otherwise split parts must be contiguous
    // from part-00 with no gaps or duplicates.
    if let Some((_, single)) = found.iter().find(|(i, _)| i.is_none()) {
        return Ok(vec![single.clone()]);
    }
    if found.is_empty() {
        return Err(log_strings().err_no_asset);
    }
    if found.len() > 256 {
        return Err(log_fill(&log_strings().err_release, "error", "too many runtime parts"));
    }
    found.sort_by_key(|(i, _)| *i);
    let mut total: u64 = 0;
    for (expect, (index, part)) in found.iter().enumerate() {
        if *index != Some(expect as u32) {
            return Err(log_fill(&log_strings().err_release, "error", "runtime parts not contiguous"));
        }
        total = total
            .checked_add(part.size)
            .filter(|t| *t <= MAX_DOWNLOAD_BYTES)
            .ok_or_else(|| log_fill(&log_strings().err_release, "error", "runtime package too large"))?;
    }
    Ok(found.into_iter().map(|(_, p)| p).collect())
}

// ---- Google official runtime components (Linux / macOS) ----
//
// The published runtime.zip contains Windows binaries and cannot
// run elsewhere. Until per-OS runtime packages are published on
// GitHub Releases, Linux/macOS builds download the three official
// components from Google (dl.google.com) and assemble the same
// runtime/ layout: emulator + platform-tools + Android 14
// google_apis_playstore system image for the host ABI. Sizes come
// from Google's repository XML and are verified exactly; the
// components remain under the Android SDK license terms.

#[cfg_attr(windows, allow(dead_code))]
pub struct GoogleComponent {
    pub name: String,
    pub url: String,
    pub size: u64,
}

#[cfg_attr(windows, allow(dead_code))]
fn fetch_text(url: &str) -> Result<String, String> {
    // Google repository XML only: https + dl.google.com pinned.
    validate_https_url(url, Some(&["dl.google.com"]))
        .map_err(|e| log_fill(&log_strings().err_release, "error", &e))?;
    let mut resp = http_get(url, &[("User-Agent", USER_AGENT)])
        .map_err(|e| log_fill(&log_strings().err_release, "error", &e))?;
    if resp.status().as_u16() != 200 {
        return Err(log_fill(
            &log_strings().err_http,
            "status",
            &resp.status().as_u16().to_string(),
        ));
    }
    resp.body_mut()
        .with_config()
        .limit(MAX_API_BODY_BYTES)
        .read_to_string()
        .map_err(|e| log_fill(&log_strings().err_release, "error", &e.to_string()))
}

/// A plain archive filename from Google's XML: no separators,
/// no `..`, no colon/ADS, no trailing dot/space, `.zip` only.
/// It is joined onto the download folder, so it must never be
/// able to escape it.
fn valid_google_filename(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 255
        && name.ends_with(".zip")
        && !name.starts_with('.')
        && !name.ends_with(['.', ' '])
        && !name.contains("..")
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

/// Pick the stable archive for `package` matching host-os/arch
/// from Android repository XML. Preview entries carry no
/// <revision> and are skipped; highest revision wins.
/// Returns (filename, exact size).
#[cfg_attr(windows, allow(dead_code))]
pub fn parse_google_archive(
    xml: &str,
    package: &str,
    host_os: &str,
    host_arch: Option<&str>,
) -> Option<(String, u64)> {
    let mut best: Option<((u64, u64, u64), String, u64)> = None;
    for chunk in xml.split("<remotePackage ").skip(1) {
        let Some(path_end) = chunk.find('"') else { continue };
        // chunk starts after `<remotePackage `, first attr is path="…"
        let head = &chunk[..chunk.find('>').unwrap_or(chunk.len())];
        if !head.contains(&format!("path=\"{package}\"")) {
            continue;
        }
        let _ = path_end;
        let body = chunk.split("</remotePackage>").next().unwrap_or(chunk);
        // Stable channel only: dev/beta entries (channel-1/2)
        // can carry HIGHER revisions than stable — first-match
        // or max-revision alone would ship a dev emulator.
        if body.contains("channelRef") && !body.contains("channelRef ref=\"channel-0\"") {
            continue;
        }
        // Stable only: must carry a revision.
        let Some(rev) = tag_text(body, "revision") else {
            continue;
        };
        let num = |tag: &str| {
            tag_text(&rev, tag)
                .and_then(|s| s.trim().parse::<u64>().ok())
                .unwrap_or(0)
        };
        let revision = (num("major"), num("minor"), num("micro"));
        for archive in body.split("<archive>").skip(1) {
            let archive = archive.split("</archive>").next().unwrap_or(archive);
            let os = tag_text(archive, "host-os");
            if let Some(os) = &os {
                if os.trim() != host_os {
                    continue;
                }
            }
            if let (Some(want), Some(got)) = (host_arch, tag_text(archive, "host-arch")) {
                if got.trim() != want {
                    continue;
                }
            }
            let (Some(url), Some(size)) = (
                tag_text(archive, "url"),
                tag_text(archive, "size").and_then(|s| s.trim().parse::<u64>().ok()),
            ) else {
                continue;
            };
            let url = url.trim().to_string();
            if !valid_google_filename(&url) || size == 0 || size > MAX_DOWNLOAD_BYTES {
                continue;
            }
            if best.as_ref().map(|(r, _, _)| revision > *r).unwrap_or(true) {
                best = Some((revision, url, size));
            }
        }
    }
    best.map(|(_, url, size)| (url, size))
}

#[cfg_attr(windows, allow(dead_code))]
fn tag_text(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = xml.find(&open)? + open.len();
    let end = xml[start..].find(&close)? + start;
    Some(xml[start..end].to_string())
}

/// Resolve the three Google components for this host.
/// Order: emulator, platform-tools, system image.
#[cfg_attr(windows, allow(dead_code))]
pub fn fetch_google_components() -> Result<Vec<GoogleComponent>, String> {
    let (host_os, host_arch) = match crate::platform::os_key() {
        "linux" => ("linux", Some("x64")),
        "macos" => (
            "macosx",
            Some(if cfg!(target_arch = "aarch64") {
                "aarch64"
            } else {
                "x64"
            }),
        ),
        _ => return Err(log_strings().err_no_asset),
    };
    let repo = fetch_text("https://dl.google.com/android/repository/repository2-3.xml")?;
    let mut out = Vec::new();
    for package in ["emulator", "platform-tools"] {
        // platform-tools archives carry no host-arch.
        let arch = if package == "emulator" { host_arch } else { None };
        let (file, size) = parse_google_archive(&repo, package, host_os, arch)
            .ok_or_else(|| log_strings().err_no_asset)?;
        let url = format!("https://dl.google.com/android/repository/{file}");
        validate_https_url(&url, Some(&["dl.google.com"]))
            .map_err(|e| log_fill(&log_strings().err_release, "error", &e))?;
        out.push(GoogleComponent {
            name: file.clone(),
            url,
            size,
        });
    }
    out.push(fetch_google_system_image("34")?);
    Ok(out)
}

/// Resolve Google's official google_apis_playstore system image
/// for one API level and this host's ABI from the sys-img
/// repository XML (dl.google.com, https pinned). Verified
/// obtainable 2026-12-18: android-33 (x86_64-33_r09.zip,
/// arm64-v8a-33_r09.zip) and android-35 (x86_64-35_r09.zip,
/// arm64-v8a-35_r09.zip) are both listed, same as android-34.
/// The exact size comes from Google's XML and is verified on
/// download; Google publishes only a SHA-1 in this XML, which
/// we do not verify (no SHA-1 in the dependency tree) — same
/// trust level as the existing Linux/macOS Google deploy.
/// Extension-level variants (android-35-ext15, page_size_16kb)
/// are different package paths and are never picked: the path
/// match is exact.
pub fn fetch_google_system_image(api: &str) -> Result<GoogleComponent, String> {
    let host_os = match crate::platform::os_key() {
        "linux" => "linux",
        "macos" => "macosx",
        _ => "windows",
    };
    let abi = crate::platform::host_abi();
    let sys_xml = fetch_text(
        "https://dl.google.com/android/repository/sys-img/google_apis_playstore/sys-img2-3.xml",
    )?;
    let package = format!("system-images;android-{api};google_apis_playstore;{abi}");
    let (file, size) = parse_google_archive(&sys_xml, &package, host_os, None)
        .ok_or_else(|| log_strings().err_no_asset)?;
    let url = format!(
        "https://dl.google.com/android/repository/sys-img/google_apis_playstore/{file}"
    );
    validate_https_url(&url, Some(&["dl.google.com"]))
        .map_err(|e| log_fill(&log_strings().err_release, "error", &e))?;
    Ok(GoogleComponent {
        name: file,
        url,
        size,
    })
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tls_fallback_only_for_tls_and_connection_errors() {
        // Certificate/TLS and connection failures may succeed on
        // the OS-store stack; HTTP status / bad URI must not
        // retry (same wall, double wait).
        assert!(tls_fallback_worth_trying(&ureq::Error::Tls(
            "unable to find any user-specified roots in the final cert chain"
        )));
        assert!(tls_fallback_worth_trying(&ureq::Error::ConnectionFailed));
        assert!(tls_fallback_worth_trying(&ureq::Error::Io(
            std::io::Error::new(std::io::ErrorKind::InvalidData, "bad cert")
        )));
        assert!(!tls_fallback_worth_trying(&ureq::Error::StatusCode(404)));
        assert!(!tls_fallback_worth_trying(&ureq::Error::BadUri(
            "x".into()
        )));
        assert!(!tls_fallback_worth_trying(&ureq::Error::HostNotFound));
    }

    /// Manual live check (network): both TLS stacks must verify
    /// GitHub and Google. Run with
    /// `cargo test live_tls -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn live_tls_github_and_google() {
        for url in [
            RELEASE_API,
            "https://dl.google.com/android/repository/sys-img/google_apis_playstore/sys-img2-3.xml",
        ] {
            let resp = http_get(url, &[("User-Agent", USER_AGENT)]).unwrap();
            // 403 = GitHub unauthenticated rate limit; either way
            // TLS verified and HTTP answered.
            assert!(matches!(resp.status().as_u16(), 200 | 403), "{url}");
            // Fallback stack alone must also verify.
            let resp = agent_fallback()
                .get(url)
                .header("User-Agent", USER_AGENT)
                .call()
                .unwrap();
            assert!(
                matches!(resp.status().as_u16(), 200 | 403),
                "fallback {url}"
            );
        }
    }

    #[test]
    fn parse_split_parts_with_digests() {
        let base = runtime_asset_base();
        let json = format!(
            r#"{{"assets":[
            {{"name":"WinDroid-Setup.exe","size":10,"browser_download_url":"https://github.com/x/s","digest":"sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}},
            {{"name":"runtime-otheros.zip.part-00","size":999,"browser_download_url":"https://github.com/x/win","digest":"sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}},
            {{"name":"{base}.part-01","size":200,"browser_download_url":"https://github.com/x/1","digest":"sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"}},
            {{"name":"{base}.part-00","size":300,"browser_download_url":"https://github.com/x/0","digest":"sha256:cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"}}
        ]}}"#
        );
        let parts = parse_runtime_parts(&json).unwrap();
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[0].name, format!("{base}.part-00"));
        assert_eq!(parts[0].size, 300);
        assert_eq!(parts[0].sha256.as_deref(), Some("cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"));
    }

    #[test]
    fn runtime_fallback_only_when_latest_lacks_asset() {
        assert!(RUNTIME_FALLBACK_API.ends_with("/releases/tags/v1.0.0"));
        assert!(RELEASE_API.ends_with("/releases/latest"));
        // No runtime asset in latest -> fallback allowed.
        let none = parse_runtime_parts(r#"{"assets":[]}"#).unwrap_err();
        assert!(should_fallback_to_v100(&none));
        // Malformed asset (missing digest) -> no fallback.
        let base = runtime_asset_base();
        let bad = format!(
            r#"{{"assets":[{{"name":"{base}","size":100,"browser_download_url":"https://github.com/x/z"}}]}}"#
        );
        assert!(!should_fallback_to_v100(&parse_runtime_parts(&bad).unwrap_err()));
    }

    #[test]
    fn parse_single_zip_preferred() {
        let base = runtime_asset_base();
        let json = format!(
            r#"{{"assets":[
            {{"name":"{base}.part-00","size":300,"browser_download_url":"https://github.com/x/0","digest":"sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}},
            {{"name":"{base}","size":500,"browser_download_url":"https://github.com/x/z","digest":"sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"}}
        ]}}"#
        );
        let parts = parse_runtime_parts(&json).unwrap();
        assert_eq!(parts.len(), 1);
        assert_eq!(parts[0].name, base);
    }

    #[test]
    fn version_asset_parts_parse_and_fail_closed() {
        // Catalog asset names: plain on Windows, per-OS suffix
        // elsewhere; never the bundled runtime.zip name.
        let base13 = version_asset_base("13");
        assert!(base13.starts_with("runtime-android13"));
        assert!(base13.ends_with(".zip"));
        assert_ne!(base13, runtime_asset_base());
        assert!(version_asset_base("15").starts_with("runtime-android15"));
        let d = "e".repeat(64);
        let json = format!(
            r#"{{"assets":[
            {{"name":"runtime.zip","size":500,"browser_download_url":"https://github.com/x/z","digest":"sha256:{d}"}},
            {{"name":"{base13}.part-01","size":200,"browser_download_url":"https://github.com/x/1","digest":"sha256:{d}"}},
            {{"name":"{base13}.part-00","size":300,"browser_download_url":"https://github.com/x/0","digest":"sha256:{d}"}}
        ]}}"#
        );
        let parts = parse_runtime_parts_for(&json, &base13).unwrap();
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[0].name, format!("{base13}.part-00"));
        // Absent version asset -> the no-asset error specifically
        // (caller may fall back to Google); a digest-less version
        // asset is a hard failure, not "absent".
        let absent = parse_runtime_parts_for(r#"{"assets":[]}"#, &base13).unwrap_err();
        assert!(is_no_asset_error(&absent));
        let bad = format!(
            r#"{{"assets":[{{"name":"{base13}","size":100,"browser_download_url":"https://github.com/x/z"}}]}}"#
        );
        let err = parse_runtime_parts_for(&bad, &base13).unwrap_err();
        assert!(!is_no_asset_error(&err));
        // Wrong-OS version package is not this OS's asset.
        let other = if base13.contains("-linux") || base13.contains("-macos") {
            "runtime-android13.zip".to_string()
        } else {
            "runtime-android13-linux.zip".to_string()
        };
        let json = format!(
            r#"{{"assets":[{{"name":"{other}","size":100,"browser_download_url":"https://github.com/x/z","digest":"sha256:{d}"}}]}}"#
        );
        assert!(is_no_asset_error(
            &parse_runtime_parts_for(&json, &base13).unwrap_err()
        ));
    }

    #[test]
    fn sha256_known_vector() {
        let dir = std::env::temp_dir().join("droidnest-sha-test");
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("abc.bin");
        std::fs::write(&p, b"abc").unwrap();
        assert_eq!(
            sha256_file(&p).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn google_xml_picks_stable_host_archive() {
        // Trimmed shape of dl.google.com repository2-3.xml: a
        // preview entry (no revision) and a stable entry; only
        // the stable archive for our host-os/arch may be picked.
        let xml = r#"
        <remotePackage path="emulator">
          <channelRef ref="channel-2"/>
          <revision><major>99</major><minor>0</minor><micro>0</micro></revision>
          <archives><archive><complete><size>1</size>
          <url>emulator_linux_x64-999.zip</url></complete>
          <host-os>linux</host-os><host-arch>x64</host-arch></archive></archives>
        </remotePackage>
        <remotePackage path="emulator">
          <channelRef ref="channel-0"/>
          <revision><major>37</major><minor>4</minor><micro>3</micro></revision>
          <archives>
          <archive><complete><size>353571953</size>
          <url>emulator-linux_x64-17110731.zip</url></complete>
          <host-os>linux</host-os><host-arch>x64</host-arch></archive>
          <archive><complete><size>417393611</size>
          <url>emulator-darwin_aarch64-17110731.zip</url></complete>
          <host-os>macosx</host-os><host-arch>aarch64</host-arch></archive>
          </archives>
        </remotePackage>"#;
        let linux = parse_google_archive(xml, "emulator", "linux", Some("x64")).unwrap();
        assert_eq!(linux.0, "emulator-linux_x64-17110731.zip");
        assert_eq!(linux.1, 353571953);
        let mac = parse_google_archive(xml, "emulator", "macosx", Some("aarch64")).unwrap();
        assert_eq!(mac.0, "emulator-darwin_aarch64-17110731.zip");
        assert!(parse_google_archive(xml, "emulator", "windows", Some("x64")).is_none());
    }

    #[test]
    fn metadata_validation_fails_closed() {
        let base = runtime_asset_base();
        let d = "d".repeat(64);
        let mk = |name: &str, url: &str, digest: Option<&str>| {
            let dg = digest
                .map(|x| format!(r#","digest":"sha256:{x}""#))
                .unwrap_or_default();
            format!(
                r#"{{"assets":[{{"name":"{name}","size":100,"browser_download_url":"{url}"{dg}}}]}}"#
            )
        };
        // http, wrong host, missing/short digest: all rejected.
        assert!(parse_runtime_parts(&mk(&base, "http://github.com/x/z", Some(&d))).is_err());
        assert!(parse_runtime_parts(&mk(&base, "https://evil.example.com/z", Some(&d))).is_err());
        assert!(parse_runtime_parts(&mk(&base, "https://github.com/x/z", None)).is_err());
        assert!(parse_runtime_parts(&mk(&base, "https://github.com/x/z", Some("abcd"))).is_err());
        // Gap in part numbering (only part-01) rejected.
        assert!(parse_runtime_parts(&mk(
            &format!("{base}.part-01"),
            "https://github.com/x/1",
            Some(&d)
        ))
        .is_err());
        // Traversal-ish names are not runtime assets at all.
        assert!(parse_runtime_parts(&mk(
            &format!("../{base}"),
            "https://github.com/x/z",
            Some(&d)
        ))
        .is_err());
        // URL validator basics.
        assert!(validate_https_url("https://github.com/a%20b", Some(&["github.com"])).is_ok());
        assert!(validate_https_url("https://github.com/%PATH%", None).is_err());
        assert!(validate_https_url("https://user@github.com/", None).is_err());
        assert!(validate_https_url("https://github.com:8443/", None).is_err());
        assert!(validate_https_url("http://github.com/", None).is_err());
        assert_eq!(
            parse_content_range("bytes 100-199/500"),
            Some((100, 199, Some(500)))
        );
        assert_eq!(parse_content_range("bytes 100-199/*"), Some((100, 199, None)));
        assert_eq!(parse_content_range("bytes */500"), None);
    }
}
