//! Lab （实验室） features: Magisk one-click root, shared folder
//! sync, render-quality application. Google-environment / audio /
//! camera / Vulkan switches live in settings + runtime/emulator
//! config; this module owns the parts that act on a running guest.

use crate::adb::Adb;
use crate::i18n::{lab_log, log_fill};
use crate::runtime::Runtime;
use std::path::{Path, PathBuf};
use std::time::Duration;

// ---------- Magisk ----------

pub const MAGISK_PKG: &str = "com.topjohnwu.magisk";
/// Official Magisk releases API — the APK is downloaded from
/// topjohnwu's own GitHub release at patch time, never bundled.
const MAGISK_RELEASE_API: &str =
    "https://api.github.com/repos/topjohnwu/Magisk/releases/latest";

/// Patched ramdisk lives next to the runtime root (same place the
/// Electron build kept it, so an existing patch carries over).
pub fn patched_ramdisk_path(rt: &Runtime) -> PathBuf {
    rt.root.join("ramdisk-magisk.img")
}

pub fn patched_ramdisk_ready(rt: &Runtime) -> bool {
    let p = patched_ramdisk_path(rt);
    p.metadata().map(|m| m.len() > 1024 * 1024).unwrap_or(false)
        && sniff_ramdisk(&p)
}

/// Ramdisk magic: gzip / lz4 / cpio newc|odc. A patched ramdisk
/// must be one of these; anything else is a corrupt pull and must
/// never be handed to the emulator.
pub fn sniff_ramdisk(path: &Path) -> bool {
    use std::io::Read;
    let Ok(mut f) = std::fs::File::open(path) else {
        return false;
    };
    let mut head = [0u8; 6];
    if f.read_exact(&mut head).is_err() {
        return false;
    }
    head[..2] == [0x1f, 0x8b]              // gzip
        || head[..4] == [0x04, 0x22, 0x4d, 0x18] // lz4 frame
        || head[..4] == [0x02, 0x21, 0x4c, 0x18] // lz4 legacy (stock + patched emulator ramdisk)
        || &head == b"070701"              // cpio newc
        || &head == b"070707" // cpio odc
}

/// Emulator launch args for root: `-ramdisk <patched>` when the
/// Lab switch is on and a valid patched ramdisk exists. Empty
/// otherwise — root off / not patched yet boots stock, never
/// bricks the boot.
pub fn magisk_launch_args(rt: &Runtime, enabled: bool) -> Vec<String> {
    if enabled && patched_ramdisk_ready(rt) {
        vec![
            "-ramdisk".to_string(),
            patched_ramdisk_path(rt).to_string_lossy().into_owned(),
        ]
    } else {
        Vec::new()
    }
}

/// Pick the Magisk APK asset (Magisk-vXX.Y.apk) from a GitHub
/// release JSON. Pure function, unit-tested.
pub fn parse_magisk_apk(json: &str) -> Option<(String, u64)> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    for a in v.get("assets")?.as_array()? {
        let name = a.get("name").and_then(|n| n.as_str()).unwrap_or("");
        if name.starts_with("Magisk-") && name.ends_with(".apk") {
            let url = a
                .get("browser_download_url")
                .and_then(|u| u.as_str())
                .unwrap_or("")
                .to_string();
            let size = a.get("size").and_then(|s| s.as_u64()).unwrap_or(0);
            if !url.is_empty() && size > 0 {
                return Some((url, size));
            }
        }
    }
    None
}

fn fetch_magisk_apk_url() -> Result<(String, u64), String> {
    let mut resp = crate::download::agent()
        .get(MAGISK_RELEASE_API)
        .header("User-Agent", concat!("DroidNest/", env!("CARGO_PKG_VERSION")))
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| e.to_string())?;
    let body = resp
        .body_mut()
        .read_to_string()
        .map_err(|e| e.to_string())?;
    parse_magisk_apk(&body).ok_or_else(|| "no Magisk APK asset".to_string())
}

/// Wrap a raw ramdisk in a minimal boot image (header v2, empty
/// kernel). The Magisk app only patches boot images — handing it
/// the emulator's raw lz4-cpio ramdisk.img fails with "Unable to
/// unpack boot image" (verified with Magisk 31.1 + the real
/// ramdisk). This wrapper is what the manual fallback patches;
/// the ramdisk section is extracted back out afterwards.
pub fn wrap_boot_image(ramdisk: &[u8]) -> Vec<u8> {
    const PAGE: usize = 4096;
    let mut hdr = [0u8; 1660];
    hdr[..8].copy_from_slice(b"ANDROID!");
    let put = |hdr: &mut [u8; 1660], off: usize, v: u32| {
        hdr[off..off + 4].copy_from_slice(&v.to_le_bytes());
    };
    put(&mut hdr, 8, 0); // kernel_size
    put(&mut hdr, 12, 0x1000_8000); // kernel_addr
    put(&mut hdr, 16, ramdisk.len() as u32); // ramdisk_size
    put(&mut hdr, 20, 0x1100_0000); // ramdisk_addr
    put(&mut hdr, 36, PAGE as u32); // page_size
    put(&mut hdr, 40, 2); // header_version
    put(&mut hdr, 1644, 1660); // header_size
    let mut out = Vec::with_capacity(PAGE + ramdisk.len() + PAGE);
    out.extend_from_slice(&hdr);
    out.resize(PAGE, 0);
    out.extend_from_slice(ramdisk);
    let total = out.len().div_ceil(PAGE) * PAGE;
    out.resize(total, 0);
    out
}

/// Extract the ramdisk section from a boot image (header v0-v2).
/// Returns None for anything that isn't a plausible boot image.
pub fn extract_boot_ramdisk(boot: &[u8]) -> Option<Vec<u8>> {
    if boot.len() < 1660 || &boot[..8] != b"ANDROID!" {
        return None;
    }
    let get = |off: usize| -> usize {
        u32::from_le_bytes(boot[off..off + 4].try_into().unwrap()) as usize
    };
    let kernel_size = get(8);
    let ramdisk_size = get(16);
    let page = get(36);
    if page == 0 || !page.is_power_of_two() || ramdisk_size == 0 {
        return None;
    }
    let align = |n: usize| n.div_ceil(page) * page;
    let off = page + align(kernel_size);
    let end = off.checked_add(ramdisk_size)?;
    if end > boot.len() {
        return None;
    }
    Some(boot[off..end].to_vec())
}

/// Extract the x86_64 Magisk binaries from the official APK
/// (a zip) into `dir` as magiskboot / magiskinit / magisk /
/// init-ld — the exact files boot_patch.sh uses.
fn extract_magisk_binaries(apk: &Path, dir: &Path) -> Result<(), String> {
    let file = std::fs::File::open(apk).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    for (entry, out) in [
        ("lib/x86_64/libmagiskboot.so", "magiskboot"),
        ("lib/x86_64/libmagiskinit.so", "magiskinit"),
        ("lib/x86_64/libmagisk.so", "magisk"),
        ("lib/x86_64/libinit-ld.so", "init-ld"),
    ] {
        let mut f = zip.by_name(entry).map_err(|e| e.to_string())?;
        let mut buf = Vec::new();
        std::io::Read::read_to_end(&mut f, &mut buf).map_err(|e| e.to_string())?;
        if buf.len() < 1024 {
            return Err(format!("{entry} too small"));
        }
        std::fs::write(dir.join(out), buf).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Device-side patch script: the same cpio steps boot_patch.sh
/// runs, driven by magiskboot directly on the raw ramdisk, so no
/// tap inside the Magisk app is needed. Verified end-to-end on
/// the real ramdisk with Magisk 31.1 binaries (cpio test flips
/// stock -> Magisk, lz4_legacy roundtrip identical).
const PATCH_SCRIPT: &str = r#"#!/system/bin/sh
set -e
cd /data/local/tmp/droidnest-magisk
chmod 755 magiskboot magisk magiskinit init-ld
rm -f ramdisk.cpio ramdisk.cpio.orig ramdisk-magisk.img verify.cpio config magisk.xz init-ld.xz
./magiskboot decompress ramdisk.img ramdisk.cpio
STATUS=0
./magiskboot cpio ramdisk.cpio test || STATUS=$?
[ "$STATUS" = "0" ] || exit 3
cp ramdisk.cpio ramdisk.cpio.orig
./magiskboot compress=xz magisk magisk.xz
./magiskboot compress=xz init-ld init-ld.xz
printf 'KEEPVERITY=false\nKEEPFORCEENCRYPT=false\nRECOVERYMODE=false\nVENDORBOOT=false\n' > config
PRE=$(./magisk --preinit-device 2>/dev/null || true)
[ -n "$PRE" ] && echo "PREINITDEVICE=$PRE" >> config
KEEPVERITY=false KEEPFORCEENCRYPT=false ./magiskboot cpio ramdisk.cpio \
  'add 0750 init magiskinit' \
  'mkdir 0750 overlay.d' \
  'mkdir 0750 overlay.d/sbin' \
  'add 0644 overlay.d/sbin/magisk.xz magisk.xz' \
  'add 0644 overlay.d/sbin/init-ld.xz init-ld.xz' \
  'patch' \
  'backup ramdisk.cpio.orig' \
  'mkdir 000 .backup' \
  'add 000 .backup/.magisk config'
./magiskboot compress=lz4_legacy ramdisk.cpio ramdisk-magisk.img
./magiskboot decompress ramdisk-magisk.img verify.cpio
STATUS=0
./magiskboot cpio verify.cpio test || STATUS=$?
[ "$STATUS" = "1" ] || exit 4
echo WD_MAGISK_OK
"#;

/// Fully automatic one-click patch (background thread, Android
/// booted). The user clicks the Lab button once; everything else
/// is done for them:
/// 1. Download the official Magisk APK (never bundled), install
///    the manager app, extract magiskboot + binaries from it.
/// 2. Push binaries + stock ramdisk to /data/local/tmp and run
///    the patch script in-device via adb shell (shell user, no
///    root needed, no tap inside Magisk).
/// 3. Pull the patched ramdisk, verify magic + size, save as
///    ramdisk-magisk.img. Next boot with the switch on = root.
/// If the automatic route fails, fall back to the manual route:
/// a wrapped boot.img in /sdcard/Download for the Magisk app to
/// patch, then extract the ramdisk back out host-side.
pub fn magisk_patch(rt: &Runtime, log: &dyn Fn(String)) -> Result<(), String> {
    let l = lab_log();
    let adb = Adb::new(rt);
    if adb.device_state() != "device" || !adb.boot_completed() {
        return Err(log_fill(&l.log_magisk_failed, "error", "Android not running"));
    }
    let stock = rt.image.dir.join("ramdisk.img");
    if !stock.is_file() {
        return Err(log_fill(&l.log_magisk_failed, "error", "ramdisk.img missing"));
    }
    // Official APK: needed for the manager app AND the binaries.
    let apk = crate::settings::data_dir().join("magisk.apk");
    if !apk.is_file() {
        log(l.log_magisk_downloading.clone());
        let (url, size) = fetch_magisk_apk_url()
            .map_err(|e| log_fill(&l.log_magisk_failed, "error", &e))?;
        crate::download::download_resumable(&url, &apk, Some(size), None, &|_| {})
            .map_err(|e| log_fill(&l.log_magisk_failed, "error", &e))?;
    }
    let pm = adb
        .shell(&["pm", "list", "packages", MAGISK_PKG], Duration::from_secs(20))
        .unwrap_or_default();
    if !pm.contains(MAGISK_PKG) {
        log(l.log_magisk_installing.clone());
        adb.install_apk(&apk)
            .map_err(|e| log_fill(&l.log_magisk_failed, "error", e.trim()))?;
    }
    match magisk_patch_auto(rt, &adb, &apk, &stock, log) {
        Ok(()) => Ok(()),
        Err(auto_err) => {
            log(auto_err);
            magisk_patch_manual(rt, &adb, &stock, log)
        }
    }
}

fn save_patched_ramdisk(rt: &Runtime, bytes: &[u8]) -> Result<(), String> {
    let dest = patched_ramdisk_path(rt);
    let tmp = rt.root.join("ramdisk-magisk.img.part");
    std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
    let ok = bytes.len() > 1024 * 1024 && sniff_ramdisk(&tmp);
    if !ok {
        let _ = std::fs::remove_file(&tmp);
        return Err("bad patched ramdisk".to_string());
    }
    std::fs::rename(&tmp, &dest).map_err(|e| e.to_string())
}

fn magisk_patch_auto(
    rt: &Runtime,
    adb: &Adb,
    apk: &Path,
    stock: &Path,
    log: &dyn Fn(String),
) -> Result<(), String> {
    let l = lab_log();
    let fail = |e: &str| log_fill(&l.log_magisk_failed, "error", e);
    let dir = crate::settings::data_dir().join("magisk-patch");
    extract_magisk_binaries(apk, &dir).map_err(|e| fail(&e))?;
    std::fs::write(dir.join("patch.sh"), PATCH_SCRIPT).map_err(|e| fail(&e.to_string()))?;
    let remote = "/data/local/tmp/droidnest-magisk";
    let mkdir = format!("mkdir -p {}", shell_quote(remote));
    let _ = adb.shell(&[&mkdir], Duration::from_secs(20));
    for name in ["magiskboot", "magiskinit", "magisk", "init-ld", "patch.sh"] {
        adb.run(
            &[
                "-s",
                &rt.serial(),
                "push",
                &dir.join(name).to_string_lossy(),
                &format!("{remote}/{name}"),
            ],
            Duration::from_secs(120),
        )
        .map_err(|e| fail(e.trim()))?;
    }
    adb.run(
        &[
            "-s",
            &rt.serial(),
            "push",
            &stock.to_string_lossy(),
            &format!("{remote}/ramdisk.img"),
        ],
        Duration::from_secs(120),
    )
    .map_err(|e| fail(e.trim()))?;
    log(l.log_magisk_pushed.clone());
    let out = adb
        .shell(
            &["sh", &format!("{remote}/patch.sh")],
            Duration::from_secs(180),
        )
        .map_err(|e| fail(e.trim()))?;
    if !out.contains("WD_MAGISK_OK") {
        let tail: String = out.chars().rev().take(400).collect::<String>()
            .chars().rev().collect();
        return Err(fail(tail.trim()));
    }
    let tmp = rt.root.join("ramdisk-magisk.img.part");
    adb.run(
        &[
            "-s",
            &rt.serial(),
            "pull",
            &format!("{remote}/ramdisk-magisk.img"),
            &tmp.to_string_lossy(),
        ],
        Duration::from_secs(180),
    )
    .map_err(|e| fail(e.trim()))?;
    let bytes = std::fs::read(&tmp).map_err(|e| fail(&e.to_string()))?;
    let _ = std::fs::remove_file(&tmp);
    save_patched_ramdisk(rt, &bytes).map_err(|e| fail(&e))?;
    log(l.log_magisk_ok.clone());
    Ok(())
}

/// Manual fallback: wrap the ramdisk in a boot image, put it (and
/// the raw ramdisk, for reference) in /sdcard/Download, open
/// Magisk, wait for the user to patch boot.img there, then pull
/// magisk_patched-*.img and extract its ramdisk section.
fn magisk_patch_manual(
    rt: &Runtime,
    adb: &Adb,
    stock: &Path,
    log: &dyn Fn(String),
) -> Result<(), String> {
    let l = lab_log();
    let fail = |e: &str| log_fill(&l.log_magisk_failed, "error", e);
    let ramdisk = std::fs::read(stock).map_err(|e| fail(&e.to_string()))?;
    let boot_path = crate::settings::data_dir().join("boot.img");
    std::fs::write(&boot_path, wrap_boot_image(&ramdisk))
        .map_err(|e| fail(&e.to_string()))?;
    let _ = adb.shell(
        &["sh", "-c", "mkdir -p /sdcard/Download && rm -f /sdcard/Download/magisk_patched-*.img"],
        Duration::from_secs(20),
    );
    for (local, remote) in [
        (boot_path.as_path(), "/sdcard/Download/boot.img"),
        (stock, "/sdcard/Download/ramdisk.img"),
    ] {
        adb.run(
            &["-s", &rt.serial(), "push", &local.to_string_lossy(), remote],
            Duration::from_secs(120),
        )
        .map_err(|e| fail(e.trim()))?;
    }
    log(l.log_magisk_pushed.clone());
    let _ = adb.shell(
        &["monkey", "-p", MAGISK_PKG, "-c", "android.intent.category.LAUNCHER", "1"],
        Duration::from_secs(20),
    );
    log(l.log_magisk_wait_tap.clone());
    let deadline = std::time::Instant::now() + Duration::from_secs(600);
    loop {
        if std::time::Instant::now() > deadline {
            return Err(fail("timeout"));
        }
        std::thread::sleep(Duration::from_secs(5));
        let out = adb
            .shell(
                &["sh", "-c", "ls /sdcard/Download/magisk_patched-*.img 2>/dev/null"],
                Duration::from_secs(20),
            )
            .unwrap_or_default();
        let found = out
            .lines()
            .map(|s| s.trim())
            .find(|s| s.ends_with(".img") && s.contains("magisk_patched-"));
        if let Some(remote) = found {
            let tmp = rt.root.join("magisk-patched-boot.img.part");
            adb.run(
                &["-s", &rt.serial(), "pull", remote, &tmp.to_string_lossy()],
                Duration::from_secs(180),
            )
            .map_err(|e| fail(e.trim()))?;
            let boot = std::fs::read(&tmp).map_err(|e| fail(&e.to_string()))?;
            let _ = std::fs::remove_file(&tmp);
            // Patched boot image -> ramdisk section. If the user
            // somehow produced a raw ramdisk instead, accept it
            // directly when its magic checks out.
            let bytes = extract_boot_ramdisk(&boot).unwrap_or(boot);
            save_patched_ramdisk(rt, &bytes).map_err(|e| fail(&e))?;
            log(l.log_magisk_ok.clone());
            return Ok(());
        }
    }
}

/// After a rooted boot, confirm su actually answers and log it.
pub fn verify_root(rt: &Runtime, log: &dyn Fn(String)) {
    let adb = Adb::new(rt);
    if let Ok(out) = adb.shell(
        &["sh", "-c", "magisk -v 2>/dev/null || su -v 2>/dev/null"],
        Duration::from_secs(20),
    ) {
        let v = out.trim();
        if !v.is_empty() && !v.contains("not found") {
            log(log_fill(&lab_log().log_magisk_root_verified, "version", v));
        }
    }
}

// ---------- Shared folder ----------

pub const SHARED_REMOTE: &str = "/sdcard/DroidNestShared";
const LEGACY_SHARED_REMOTE: &str = "/sdcard/DroidNestShared";
const MAX_SHARED_FILE: u64 = 512 * 1024 * 1024;
const MAX_SHARED_DEPTH: usize = 32;
const MAX_SHARED_FILES: usize = 100_000;

/// `~/DroidNestShared` on every OS.
pub fn shared_local_dir() -> PathBuf {
    crate::platform::shared_dir()
}

#[derive(Clone, Debug, PartialEq)]
pub struct SharedFile {
    pub rel: String,
    pub size: u64,
    pub mtime: i64,
}

/// A relative path that is safe to materialise on the host AND
/// to embed (quoted) in a device shell command. Remote names are
/// guest-controlled: a crafted name like `../../x`, `a\b`,
/// `C:evil` or one carrying control characters must never reach
/// the host filesystem (path traversal / Windows drive / ADS).
/// Hidden components are rejected too — sync temp files are
/// hidden, so they can never be picked up as real files.
pub fn valid_shared_rel(rel: &str) -> bool {
    if rel.is_empty() || rel.len() > 1024 {
        return false;
    }
    if rel.contains('\\') || rel.contains(':') || rel.chars().any(|c| c.is_control()) {
        return false;
    }
    // Windows-illegal characters would fail or alias on the host.
    if rel.contains(['<', '>', '"', '|', '?', '*']) {
        return false;
    }
    for comp in rel.split('/') {
        if comp.is_empty() || comp == "." || comp == ".." || comp.starts_with('.') {
            return false;
        }
        // Windows strips trailing dots/spaces and reserves device
        // names; either would silently alias another file.
        if comp.ends_with('.') || comp.ends_with(' ') {
            return false;
        }
        let stem = comp.split('.').next().unwrap_or("").to_ascii_uppercase();
        if matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
            || (stem.len() == 4
                && (stem.starts_with("COM") || stem.starts_with("LPT"))
                && stem[3..].chars().all(|c| c.is_ascii_digit() && c != '0'))
        {
            return false;
        }
    }
    true
}

fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

fn local_path_for(base: &Path, rel: &str) -> PathBuf {
    rel.split('/').fold(base.to_path_buf(), |p, c| p.join(c))
}

fn unique_suffix() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{}-{nanos}-{n}", std::process::id())
}

fn walk_local(dir: &Path, base: &Path, out: &mut Vec<SharedFile>, depth: usize) {
    if depth > MAX_SHARED_DEPTH || out.len() >= MAX_SHARED_FILES {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        if out.len() >= MAX_SHARED_FILES {
            return;
        }
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        // file_type() does not follow links: symlinks (to files
        // or dirs, possibly outside the shared folder) are
        // skipped entirely, never synced through.
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_symlink() {
            continue;
        }
        let path = e.path();
        if ft.is_dir() {
            walk_local(&path, base, out, depth + 1);
        } else if ft.is_file() {
            if let Ok(m) = e.metadata() {
                if m.len() <= MAX_SHARED_FILE {
                    let rel = path
                        .strip_prefix(base)
                        .map(|r| {
                            r.components()
                                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                                .collect::<Vec<_>>()
                                .join("/")
                        })
                        .unwrap_or(name);
                    if !valid_shared_rel(&rel) {
                        continue;
                    }
                    let mtime = m
                        .modified()
                        .ok()
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_secs() as i64)
                        .unwrap_or(0);
                    out.push(SharedFile { rel, size: m.len(), mtime });
                }
            }
        }
    }
}

/// Parse `find /sdcard/DroidNestShared -type f -exec stat -c '%s %Y %n' {} +`
/// output into relative files. Pure, unit-tested. Guest-controlled
/// names are validated here, before any host path is built.
pub fn parse_remote_stat(text: &str) -> Vec<SharedFile> {
    let mut out = Vec::new();
    for line in text.lines() {
        let mut parts = line.trim().splitn(3, ' ');
        let (Some(size), Some(mtime), Some(path)) =
            (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let (Ok(size), Ok(mtime)) = (size.parse::<u64>(), mtime.parse::<i64>())
        else {
            continue;
        };
        if size > MAX_SHARED_FILE || mtime < 0 {
            continue;
        }
        if let Some(rel) = path
            .trim()
            .strip_prefix(SHARED_REMOTE)
            .and_then(|r| r.strip_prefix('/'))
        {
            if valid_shared_rel(rel) {
                out.push(SharedFile {
                    rel: rel.to_string(),
                    size,
                    mtime,
                });
            }
        }
    }
    out
}

/// Sync state: rel -> (size, local_mtime, remote_mtime, dir).
/// Two mtimes are kept (Electron sharer lesson): recording only
/// one makes every round re-pull the same file forever.
type SyncState = std::collections::HashMap<String, (u64, i64, i64, String)>;

fn load_state() -> SyncState {
    let path = crate::settings::data_dir().join("shared-state-rust.json");
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn save_state(state: &SyncState) {
    let dir = crate::settings::data_dir();
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(text) = serde_json::to_string(state) {
        // Atomic temp+rename: a crash mid-write must not leave a
        // truncated state file (which would re-sync/conflict all).
        let _ = crate::settings::atomic_write(
            &dir.join("shared-state-rust.json"),
            text.as_bytes(),
        );
    }
}

/// Create dest's parent and prove, after resolving symlinks,
/// that it is still inside the shared folder. A symlinked
/// subdir pointing outside must not let a pull escape.
fn checked_parent(base_canon: &Path, dest: &Path) -> Result<PathBuf, String> {
    let parent = dest.parent().ok_or("no parent dir")?.to_path_buf();
    std::fs::create_dir_all(&parent).map_err(|e| e.to_string())?;
    let canon = std::fs::canonicalize(&parent).map_err(|e| e.to_string())?;
    if canon != base_canon && !canon.starts_with(base_canon) {
        return Err(format!("path escapes shared folder: {}", dest.display()));
    }
    Ok(parent)
}

/// Rename a pulled temp file over dest. A symlink at dest is
/// removed first so the rename replaces the link itself, never
/// writes through it to its target.
fn install_temp(temp: &Path, dest: &Path) -> Result<(), String> {
    if let Ok(m) = std::fs::symlink_metadata(dest) {
        if m.file_type().is_symlink() {
            std::fs::remove_file(dest).map_err(|e| e.to_string())?;
        } else if m.is_dir() {
            return Err(format!("destination is a directory: {}", dest.display()));
        }
    }
    std::fs::rename(temp, dest).map_err(|e| e.to_string())
}

/// Pull `rel` from the guest into a hidden temp file in dest's
/// (canonical-checked) parent directory; caller installs it with
/// `install_temp`. The real file is only replaced by the final
/// rename, so an interrupted pull never truncates it.
fn pull_to_temp(
    rt: &Runtime,
    adb: &Adb,
    local_dir: &Path,
    base_canon: &Path,
    rel: &str,
    dest_rel: &str,
    expected_size: u64,
) -> Result<(PathBuf, PathBuf), String> {
    if !valid_shared_rel(rel) || !valid_shared_rel(dest_rel) {
        return Err(format!("unsafe shared path: {rel}"));
    }
    let dest = local_path_for(local_dir, dest_rel);
    let parent = checked_parent(base_canon, &dest)?;
    let temp = parent.join(format!(".droidnest-part-{}", unique_suffix()));
    let _ = std::fs::remove_file(&temp);
    let result = adb.run(
        &[
            "-s",
            &rt.serial(),
            "pull",
            &format!("{SHARED_REMOTE}/{rel}"),
            &temp.to_string_lossy(),
        ],
        Duration::from_secs(600),
    );
    if let Err(e) = result {
        let _ = std::fs::remove_file(&temp);
        return Err(e);
    }
    let got = std::fs::metadata(&temp).map(|m| m.len()).unwrap_or(u64::MAX);
    if got != expected_size {
        let _ = std::fs::remove_file(&temp);
        return Err(format!(
            "pull size mismatch for {rel}: got {got}, want {expected_size}"
        ));
    }
    Ok((temp, dest))
}

fn pull_file(
    rt: &Runtime,
    adb: &Adb,
    local_dir: &Path,
    base_canon: &Path,
    rel: &str,
    dest_rel: &str,
    expected_size: u64,
) -> Result<i64, String> {
    let (temp, dest) = pull_to_temp(rt, adb, local_dir, base_canon, rel, dest_rel, expected_size)?;
    if let Err(e) = install_temp(&temp, &dest) {
        let _ = std::fs::remove_file(&temp);
        return Err(e);
    }
    // Record the pulled file's real local mtime so the next
    // round doesn't push it straight back.
    Ok(std::fs::metadata(&dest)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0))
}

/// Push one local file: adb push to a hidden temp name in the
/// same guest directory, then shell `mv` over the real name, so
/// an interrupted push never truncates the guest copy. Every
/// guest path in a shell command is single-quoted (adb joins
/// shell args unquoted, so a name with spaces/`;` would
/// otherwise split or inject). Returns the guest mtime after
/// the move (0 when the stat could not be read).
fn push_file(
    rt: &Runtime,
    adb: &Adb,
    local_dir: &Path,
    base_canon: &Path,
    f: &SharedFile,
) -> Result<i64, String> {
    if !valid_shared_rel(&f.rel) {
        return Err(format!("unsafe shared path: {}", f.rel));
    }
    let local = local_path_for(local_dir, &f.rel);
    // Source must be a real file inside the shared folder, not a
    // symlink planted after the walk.
    if std::fs::symlink_metadata(&local)
        .map(|m| m.file_type().is_symlink() || !m.is_file())
        .unwrap_or(true)
    {
        return Err(format!("not a regular file: {}", local.display()));
    }
    let canon = std::fs::canonicalize(&local).map_err(|e| e.to_string())?;
    if !canon.starts_with(base_canon) {
        return Err(format!("path escapes shared folder: {}", local.display()));
    }
    let remote = format!("{SHARED_REMOTE}/{}", f.rel);
    let parent = remote.rsplit_once('/').map(|(p, _)| p.to_string()).unwrap();
    let mkdir = format!("mkdir -p {} && echo WD_OK", shell_quote(&parent));
    let out = adb.shell(&[&mkdir], Duration::from_secs(20))?;
    if !out.contains("WD_OK") {
        return Err(format!("mkdir failed on device for {parent}"));
    }
    let temp_remote = format!("{parent}/.droidnest-part-{}", unique_suffix());
    let cleanup = |adb: &Adb| {
        let rm = format!("rm -f {}", shell_quote(&temp_remote));
        let _ = adb.shell(&[&rm], Duration::from_secs(20));
    };
    if let Err(e) = adb.run(
        &["-s", &rt.serial(), "push", &local.to_string_lossy(), &temp_remote],
        Duration::from_secs(600),
    ) {
        cleanup(adb);
        return Err(e);
    }
    // If the local file changed under us, don't install a torn
    // copy as if it were the recorded version; retry next round.
    let now = std::fs::metadata(&local).ok();
    let (size_now, mtime_now) = match &now {
        Some(m) => (
            m.len(),
            m.modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0),
        ),
        None => (u64::MAX, 0),
    };
    if size_now != f.size || (mtime_now - f.mtime).abs() > 2 {
        cleanup(adb);
        return Err(format!("local file changed during push: {}", f.rel));
    }
    let mv = format!(
        "mv -f {} {} && echo WD_OK",
        shell_quote(&temp_remote),
        shell_quote(&remote)
    );
    match adb.shell(&[&mv], Duration::from_secs(60)) {
        Ok(out) if out.contains("WD_OK") => {}
        Ok(out) => {
            cleanup(adb);
            return Err(format!("mv failed on device for {}: {}", f.rel, out.trim()));
        }
        Err(e) => {
            cleanup(adb);
            return Err(e);
        }
    }
    let stat = format!("stat -c '%s %Y' {}", shell_quote(&remote));
    let rmtime = adb
        .shell(&[&stat], Duration::from_secs(20))
        .ok()
        .and_then(|out| {
            let mut it = out.split_whitespace();
            let size: u64 = it.next()?.parse().ok()?;
            let mtime: i64 = it.next()?.parse().ok()?;
            (size == f.size).then_some(mtime)
        })
        .unwrap_or(0);
    Ok(rmtime)
}

/// `dir/name.ext` -> `dir/name.conflict-<mtime>-<size>.ext`,
/// deterministic so repeated conflict rounds don't pile up copies.
fn conflict_rel(rel: &str, remote_mtime: i64, size: u64) -> String {
    let (dir, name) = match rel.rsplit_once('/') {
        Some((d, n)) => (format!("{d}/"), n),
        None => (String::new(), rel),
    };
    match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => {
            format!("{dir}{stem}.conflict-{remote_mtime}-{size}.{ext}")
        }
        _ => format!("{dir}{name}.conflict-{remote_mtime}-{size}"),
    }
}

/// Rels (exact) that collide case-insensitively with a different
/// rel — including directory prefixes — on either side. On a
/// case-insensitive host FS these would overwrite each other,
/// so they are skipped this round instead of synced.
fn case_collisions<'a>(rels: impl Iterator<Item = &'a str>) -> std::collections::HashSet<String> {
    let mut by_lower: std::collections::HashMap<String, std::collections::HashSet<String>> =
        std::collections::HashMap::new();
    let all: Vec<&str> = rels.collect();
    for rel in &all {
        let mut prefix = String::new();
        for comp in rel.split('/') {
            if !prefix.is_empty() {
                prefix.push('/');
            }
            prefix.push_str(comp);
            by_lower
                .entry(prefix.to_lowercase())
                .or_default()
                .insert(prefix.clone());
        }
    }
    let colliding: std::collections::HashSet<String> = by_lower
        .into_iter()
        .filter(|(_, exact)| exact.len() > 1)
        .map(|(lower, _)| lower)
        .collect();
    let mut out = std::collections::HashSet::new();
    for rel in all {
        let mut prefix = String::new();
        for comp in rel.split('/') {
            if !prefix.is_empty() {
                prefix.push('/');
            }
            prefix.push_str(comp);
            if colliding.contains(&prefix.to_lowercase()) {
                out.insert(rel.to_string());
                break;
            }
        }
    }
    out
}

/// One two-way sync round. Returns (pushed, pulled).
/// Deletions are NOT propagated (a file deleted on one side is
/// copied back) — same safe semantics as the Electron sharer.
/// If both sides changed since the last synced state, neither
/// overwrites the other: the guest version is kept locally as a
/// `.conflict-<mtime>-<size>` copy and the local version is
/// pushed, so both survive (the conflict copy syncs up next
/// round). Identical content (hash-equal) is not a conflict.
pub fn shared_sync_once(rt: &Runtime) -> Result<(usize, usize), String> {
    let adb = Adb::new(rt);
    if adb.device_state() != "device" {
        return Err("Android not running".to_string());
    }
    let local_dir = shared_local_dir();
    std::fs::create_dir_all(&local_dir).map_err(|e| e.to_string())?;
    let base_canon = std::fs::canonicalize(&local_dir).map_err(|e| e.to_string())?;
    // Rename the pre-rename shared folder inside Android once,
    // so files only on the device side are not stranded.
    let mkdir = format!(
        "if [ -d {LEGACY_SHARED_REMOTE} ] && [ ! -d {SHARED_REMOTE} ]; then mv {LEGACY_SHARED_REMOTE} {SHARED_REMOTE}; fi; mkdir -p {SHARED_REMOTE} && echo WD_OK"
    );
    let out = adb.shell(&[&mkdir], Duration::from_secs(20))?;
    if !out.contains("WD_OK") {
        return Err("could not create shared folder on device".to_string());
    }
    // Guest listing first: deciding push vs pull vs conflict
    // needs both sides plus the last synced state. A failed
    // listing aborts the round rather than looking like "guest
    // empty" (which would push everything back over it).
    let find = format!(
        "find {SHARED_REMOTE} -type f -exec stat -c '%s %Y %n' {{}} + 2>/dev/null; echo WD_FIND_DONE"
    );
    let remote_text = adb.shell(&[&find], Duration::from_secs(60))?;
    if !remote_text.contains("WD_FIND_DONE") {
        return Err("could not list shared folder on device".to_string());
    }
    let mut locals = Vec::new();
    walk_local(&local_dir, &local_dir, &mut locals, 0);
    let remotes = parse_remote_stat(&remote_text);

    let local_map: std::collections::HashMap<&str, &SharedFile> =
        locals.iter().map(|f| (f.rel.as_str(), f)).collect();
    let remote_map: std::collections::HashMap<&str, &SharedFile> =
        remotes.iter().map(|f| (f.rel.as_str(), f)).collect();
    let skip = case_collisions(
        locals.iter().map(|f| f.rel.as_str()).chain(remotes.iter().map(|f| f.rel.as_str())),
    );

    let mut state = load_state();
    let (mut pushed, mut pulled) = (0usize, 0usize);
    let mut first_error: Option<String> = None;
    let mut note_err = |e: String| {
        if first_error.is_none() {
            first_error = Some(e);
        }
    };

    let mut rels: Vec<&str> = local_map.keys().chain(remote_map.keys()).copied().collect();
    rels.sort_unstable();
    rels.dedup();
    for rel in rels {
        if skip.contains(rel) || !valid_shared_rel(rel) {
            continue;
        }
        let local = local_map.get(rel).copied();
        let remote = remote_map.get(rel).copied();
        let prev = state.get(rel).cloned();
        // Changed since last sync? With no baseline, a file on
        // both sides that differs counts as changed on both.
        let (local_changed, remote_changed) = match (&prev, local, remote) {
            (Some((size, lmtime, rmtime, dir)), l, r) => (
                l.map(|f| f.size != *size || (f.mtime - lmtime).abs() > 2)
                    .unwrap_or(false),
                r.map(|f| {
                    f.size != *size
                        || (*rmtime != 0 && (f.mtime - rmtime).abs() > 2)
                        // Legacy state after a push recorded no
                        // guest mtime; same size = our own push.
                        && !(dir == "up" && *rmtime == 0 && f.size == *size)
                })
                .unwrap_or(false),
            ),
            (None, Some(l), Some(r)) => {
                let same = l.size == r.size && (l.mtime - r.mtime).abs() <= 2;
                (!same, !same)
            }
            (None, Some(_), None) => (true, false),
            (None, None, Some(_)) => (false, true),
            _ => (false, false),
        };

        match (local, remote) {
            (Some(l), Some(r)) if local_changed && remote_changed => {
                // Both changed: keep both. Pull the guest copy
                // to a temp first; hash-equal means no conflict.
                match pull_to_temp(rt, &adb, &local_dir, &base_canon, rel, rel, r.size) {
                    Ok((temp, dest)) => {
                        let identical = l.size == r.size
                            && match (
                                crate::download::sha256_file(&temp),
                                crate::download::sha256_file(&dest),
                            ) {
                                (Ok(a), Ok(b)) => a == b,
                                _ => false,
                            };
                        if identical {
                            let _ = std::fs::remove_file(&temp);
                            state.insert(
                                rel.to_string(),
                                (l.size, l.mtime, r.mtime, "down".to_string()),
                            );
                            continue;
                        }
                        // Pick a free conflict name (deterministic
                        // first choice; an existing same-size copy
                        // is the one we already preserved).
                        let mut crel = conflict_rel(rel, r.mtime, r.size);
                        let mut n = 2;
                        loop {
                            let cpath = local_path_for(&local_dir, &crel);
                            match std::fs::metadata(&cpath) {
                                Ok(m) if m.len() == r.size => break,
                                Ok(_) => {
                                    crel = format!("{}.{}", conflict_rel(rel, r.mtime, r.size), n);
                                    n += 1;
                                    if n > 100 {
                                        break;
                                    }
                                }
                                Err(_) => break,
                            }
                        }
                        let cpath = local_path_for(&local_dir, &crel);
                        let already = std::fs::metadata(&cpath)
                            .map(|m| m.len() == r.size)
                            .unwrap_or(false);
                        if already {
                            let _ = std::fs::remove_file(&temp);
                        } else if let Err(e) = install_temp(&temp, &cpath) {
                            let _ = std::fs::remove_file(&temp);
                            note_err(e);
                            continue;
                        } else {
                            pulled += 1;
                        }
                        // Local version takes the original name.
                        match push_file(rt, &adb, &local_dir, &base_canon, l) {
                            Ok(rmtime) => {
                                state.insert(
                                    rel.to_string(),
                                    (l.size, l.mtime, rmtime, "up".to_string()),
                                );
                                pushed += 1;
                            }
                            Err(e) => note_err(e),
                        }
                    }
                    Err(e) => note_err(e),
                }
            }
            (Some(l), _) if local_changed || remote.is_none() => {
                match push_file(rt, &adb, &local_dir, &base_canon, l) {
                    Ok(rmtime) => {
                        state.insert(
                            rel.to_string(),
                            (l.size, l.mtime, rmtime, "up".to_string()),
                        );
                        pushed += 1;
                    }
                    Err(e) => note_err(e),
                }
            }
            (_, Some(r)) if remote_changed || local.is_none() => {
                match pull_file(rt, &adb, &local_dir, &base_canon, rel, rel, r.size) {
                    Ok(lmtime) => {
                        state.insert(
                            rel.to_string(),
                            (r.size, lmtime, r.mtime, "down".to_string()),
                        );
                        pulled += 1;
                    }
                    Err(e) => note_err(e),
                }
            }
            (Some(l), Some(r)) => {
                // Unchanged: refresh recorded mtimes (fills in a
                // legacy 0 guest mtime so later edits are seen).
                state.insert(
                    rel.to_string(),
                    (l.size, l.mtime, r.mtime, "down".to_string()),
                );
            }
            _ => {}
        }
    }
    // Drop state for files gone from both sides; keep entries
    // for case-collision-skipped files so they resume cleanly.
    state.retain(|rel, _| local_map.contains_key(rel.as_str()) || remote_map.contains_key(rel.as_str()));
    save_state(&state);
    match first_error {
        Some(e) => Err(e),
        None => Ok((pushed, pulled)),
    }
}

// ---------- Render quality ----------

/// debug.hwui.renderer value per quality tier. High falls back
/// to skiagl when Vulkan is off (skiavk without Vulkan would
/// just fail over noisily).
pub fn hwui_renderer(quality: usize, vulkan: bool) -> &'static str {
    match quality {
        0 if vulkan => "skiavk",
        2 => "opengl",
        _ => "skiagl",
    }
}

pub fn apply_render_quality(rt: &Runtime, quality: usize, vulkan: bool) {
    let adb = Adb::new(rt);
    let _ = adb.shell(
        &["setprop", "debug.hwui.renderer", hwui_renderer(quality, vulkan)],
        Duration::from_secs(15),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boot_image_wrap_extract_roundtrip() {
        let ramdisk = vec![0x02, 0x21, 0x4c, 0x18, 1, 2, 3, 4, 5];
        let boot = wrap_boot_image(&ramdisk);
        assert_eq!(&boot[..8], b"ANDROID!");
        assert_eq!(extract_boot_ramdisk(&boot).unwrap(), ramdisk);
        assert!(extract_boot_ramdisk(&ramdisk).is_none());
        assert!(extract_boot_ramdisk(&[]).is_none());
        // Truncated boot image must not extract garbage.
        assert!(extract_boot_ramdisk(&boot[..4100]).is_none());
    }

    #[test]
    fn parse_magisk_asset() {
        let json = r#"{"assets":[
            {"name":"Magisk-v28.1.apk","size":123,"browser_download_url":"https://x/m.apk"},
            {"name":"stub.apk","size":1,"browser_download_url":"https://x/s"}
        ]}"#;
        assert_eq!(
            parse_magisk_apk(json),
            Some(("https://x/m.apk".to_string(), 123))
        );
        assert_eq!(parse_magisk_apk("{}"), None);
    }

    #[test]
    fn parse_remote_files() {
        let text = "100 1700000000 /sdcard/DroidNestShared/a.txt\n\
                    200 1700000001 /sdcard/DroidNestShared/sub/b c.png\n\
                    junk line\n\
                    999999999999 1 /sdcard/DroidNestShared/huge.bin\n";
        let files = parse_remote_stat(text);
        assert_eq!(files.len(), 2);
        assert_eq!(files[0].rel, "a.txt");
        assert_eq!(files[1].rel, "sub/b c.png");
        assert_eq!(files[1].size, 200);
    }

    #[test]
    fn remote_traversal_rejected() {
        let text = "1 1700000000 /sdcard/DroidNestShared/../../evil.txt\n\
                    1 1700000000 /sdcard/DroidNestShared/a\\b.txt\n\
                    1 1700000000 /sdcard/DroidNestShared/C:evil.txt\n\
                    1 1700000000 /sdcard/DroidNestShared/sub/../evil.txt\n\
                    1 1700000000 /sdcard/DroidNestShared/.hidden\n\
                    1 1700000000 /sdcard/DroidNestShared/ok.txt\n";
        let files = parse_remote_stat(text);
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].rel, "ok.txt");
        assert!(!valid_shared_rel("a\u{7}b.txt"));
        assert!(!valid_shared_rel("/abs.txt"));
        assert!(!valid_shared_rel("a//b.txt"));
        assert!(valid_shared_rel("sub/b c.png"));
    }

    #[test]
    fn case_collision_and_conflict_names() {
        let skip = case_collisions(["Foo.txt", "foo.txt", "bar.txt", "Dir/a.txt", "dir/b.txt"].into_iter());
        assert!(skip.contains("Foo.txt") && skip.contains("foo.txt"));
        assert!(skip.contains("Dir/a.txt") && skip.contains("dir/b.txt"));
        assert!(!skip.contains("bar.txt"));
        assert_eq!(conflict_rel("a.txt", 42, 7), "a.conflict-42-7.txt");
        assert_eq!(conflict_rel("sub/noext", 42, 7), "sub/noext.conflict-42-7");
    }

    #[cfg(unix)]
    #[test]
    fn walk_local_skips_symlinks() {
        let dir = std::env::temp_dir().join(format!("droidnest-walk-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("real.txt"), b"x").unwrap();
        std::fs::write(dir.join("sub/nested.txt"), b"y").unwrap();
        std::os::unix::fs::symlink("/etc", dir.join("linkdir")).unwrap();
        std::os::unix::fs::symlink("/etc/hosts", dir.join("link.txt")).unwrap();
        let mut out = Vec::new();
        walk_local(&dir, &dir, &mut out, 0);
        let mut rels: Vec<&str> = out.iter().map(|f| f.rel.as_str()).collect();
        rels.sort_unstable();
        assert_eq!(rels, ["real.txt", "sub/nested.txt"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn hwui_tiers() {
        assert_eq!(hwui_renderer(0, true), "skiavk");
        assert_eq!(hwui_renderer(0, false), "skiagl");
        assert_eq!(hwui_renderer(1, true), "skiagl");
        assert_eq!(hwui_renderer(2, true), "opengl");
    }

    #[test]
    fn sniff_magics() {
        let dir = std::env::temp_dir().join("droidnest-lab-test");
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("r.img");
        std::fs::write(&p, [0x1f, 0x8b, 8, 0, 0, 0]).unwrap();
        assert!(sniff_ramdisk(&p));
        std::fs::write(&p, b"070701rest").unwrap();
        assert!(sniff_ramdisk(&p));
        std::fs::write(&p, b"not a ramdisk").unwrap();
        assert!(!sniff_ramdisk(&p));
        // lz4 legacy: the emulator ramdisk format, stock and patched.
        std::fs::write(&p, [0x02, 0x21, 0x4c, 0x18, 0, 0]).unwrap();
        assert!(sniff_ramdisk(&p));
    }
}
