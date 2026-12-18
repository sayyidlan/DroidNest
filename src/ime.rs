//! Built-in Chinese input: Trime (同文， GPL-3.0) + the FULL
//! rime-ice （雾凇拼音， GPL-3.0) dictionary, no slimming.
//!
//! Bundled as `runtime/ime/trime.apk` + `runtime/ime/rime-ice.zip`
//! inside runtime.zip. Users on an older runtime without those
//! files get the same pinned builds downloaded from the official
//! GitHub repos, SHA-256 verified, into the data dir.
//!
//! First boot: install Trime, preset its storage mode to
//! app-specific (see `preset_trime_app_storage` — otherwise
//! Trime 3.3.13 blocks first use behind a setup wizard whose
//! default "Sync from external storage" choice can never
//! complete without picking a folder), deploy rime-ice into
//! Trime's user data dir
//! (/sdcard/Android/data/com.osfans.trime/files/rime,
//! app-specific external storage — no broad storage permission
//! needed on Android 14), then `ime enable` + `ime set` so it is
//! the default keyboard. Trime compiles the dictionary on first
//! keyboard open; the UI/log say so.
//!
//! Settings manual update: fetch the latest Trime x86_64 release
//! asset (digest from the GitHub API, fail-closed) and the
//! current rime-ice main archive, verify, reinstall + redeploy.
//! User data (user.yaml, *.userdb, custom phrases) is preserved:
//! redeploy overwrites scheme/dict files only and drops the
//! compiled `build/` so Trime recompiles.

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::adb::Adb;
use crate::download;
use crate::i18n::{ime_log, log_fill};
use crate::runtime::Runtime;

pub const TRIME_PKG: &str = "com.osfans.trime";
pub const TRIME_IME_ID: &str = "com.osfans.trime/.ime.core.TrimeInputMethodService";
const GUEST_RIME_DIR: &str = "/sdcard/Android/data/com.osfans.trime/files/rime";
/// Stock Google Pinyin: removed/disabled on setup so users
/// only see Trime (user request 2026-12-18).
const GOOGLE_PINYIN_PKG: &str = "com.android.inputmethod.pinyin";

/// Pinned bundled builds (also the download fallback).
const TRIME_VERSION: &str = "v3.3.13";
const TRIME_URL: &str = "https://github.com/osfans/trime/releases/download/v3.3.13/com.osfans.trime-v3.3.13-0-gb5cad1a4-x86_64-release.apk";
const TRIME_SHA256: &str = "d3bfbc84a99d77e150e9918ddb9d1a348a730bdbbbea5c0c1ee4375356a6f221";
const TRIME_SIZE: u64 = 9_332_292;
/// rime-ice main @ a324536f (2026-12-14), full archive.
const RIME_ICE_URL: &str =
    "https://github.com/iDvel/rime-ice/archive/a324536f15d62f0f46315c4ee93f58d01d294342.zip";
const RIME_ICE_SHA256: &str = "e633e0209b36caf537da75dcb17d77e684af623a4347b0066b65fe2327c74fe5";

fn ime_cache_dir() -> PathBuf {
    crate::settings::data_dir().join("ime")
}

/// Bundled payload locations, in order: inside the runtime,
/// next to the exe, then the download cache.
fn bundled_candidates(rt: &Runtime, name: &str) -> Vec<PathBuf> {
    let mut out = vec![rt.root.join("ime").join(name)];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            out.push(dir.join("ime").join(name));
        }
    }
    out.push(ime_cache_dir().join(name));
    out
}

fn find_bundled(rt: &Runtime, name: &str) -> Option<PathBuf> {
    bundled_candidates(rt, name).into_iter().find(|p| p.is_file())
}

/// Get a payload file: bundled copy if present (digest-checked
/// when pinned), otherwise download the pinned official build
/// into the cache with SHA-256 verification.
fn ensure_payload(
    rt: &Runtime,
    name: &str,
    url: &str,
    sha256: &str,
    size: Option<u64>,
) -> Result<PathBuf, String> {
    if let Some(p) = find_bundled(rt, name) {
        if download::sha256_file(&p).map(|h| h == sha256).unwrap_or(false) {
            return Ok(p);
        }
        // Bundled copy corrupt/stale: fall through to download.
    }
    let dest = ime_cache_dir().join(name);
    std::fs::create_dir_all(ime_cache_dir()).map_err(|e| e.to_string())?;
    download::download_resumable(url, &dest, size, Some(sha256), &|_| {})?;
    Ok(dest)
}

fn trime_installed(adb: &Adb) -> bool {
    adb.shell(&["pm", "path", TRIME_PKG], Duration::from_secs(20))
        .map(|t| t.contains("package:"))
        .unwrap_or(false)
}

fn default_ime(adb: &Adb) -> String {
    adb.shell(
        &["settings", "get", "secure", "default_input_method"],
        Duration::from_secs(15),
    )
    .map(|t| t.trim().to_string())
    .unwrap_or_default()
}

fn guest_file_exists(adb: &Adb, path: &str) -> bool {
    // NOTE: Adb::run ignores the child exit status, so a bare
    // `test -f` always looks Ok. Ask the guest shell to print
    // an explicit marker and check that instead.
    let cmd = format!("test -f {} && echo DN_OK || echo DN_NO", shell_quote(path));
    adb.shell(&[&cmd], Duration::from_secs(15))
        .map(|t| t.contains("DN_OK"))
        .unwrap_or(false)
}

/// Single-quote a guest path for `adb shell` (which re-joins
/// argv and lets the guest shell parse it).
fn shell_quote(path: &str) -> String {
    format!("'{}'", path.replace('\'', "'\\''"))
}

/// Parse the `DN_EXIT:<n>` marker appended to guest commands
/// (exit status does not survive Adb::run, see above).
fn parse_exit_marker(text: &str) -> Option<i32> {
    text.rsplit("DN_EXIT:")
        .next()?
        .trim()
        .lines()
        .next()?
        .trim()
        .parse()
        .ok()
}

/// Extract rime-ice.zip host-side (zip-slip safe), stripping the
/// single top folder (`rime-ice-<ref>/`). Returns the dir holding
/// default.yaml etc. Full archive, nothing dropped except VCS /
/// other-frontend extras under `others/` are kept too — the user
/// asked for the complete dictionary, and Trime ignores extras.
fn extract_rime_ice(zip_path: &Path, dest: &Path) -> Result<(PathBuf, usize), String> {
    let file = std::fs::File::open(zip_path).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    let out = dest.join("rime-ice");
    let _ = std::fs::remove_dir_all(&out);
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let mut file_count = 0usize;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
            continue; // zip-slip / absolute: skip
        };
        // Strip top folder.
        let mut comps = rel.components();
        let _ = comps.next();
        let rel: PathBuf = comps.collect();
        if rel.as_os_str().is_empty() {
            continue;
        }
        // Exclude dotfiles/dot-dirs (.github/, .gitignore, ...):
        // adb push into app-specific external storage fails with
        // secure_mkdirs "Operation not permitted" on dot-dirs
        // (real-device failure 2026-12-18, deploy aborted at
        // .github/ISSUE_TEMPLATE/bug_report.yaml), and Trime
        // never reads them. Applies to bundled staging and the
        // manual-update archive alike (both go through here).
        if rel.components().any(|c| {
            c.as_os_str().to_string_lossy().starts_with('.')
        }) {
            continue;
        }
        // Never overwrite the user's own custom phrases on
        // redeploy/update; rime-ice only ships a template.
        if rel.file_name().map(|n| n == "custom_phrase.txt").unwrap_or(false) {
            continue;
        }
        let target = out.join(&rel);
        if entry.is_dir() {
            std::fs::create_dir_all(&target).map_err(|e| e.to_string())?;
        } else {
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let mut f = std::fs::File::create(&target).map_err(|e| e.to_string())?;
            std::io::copy(&mut entry, &mut f).map_err(|e| e.to_string())?;
            file_count += 1;
        }
    }
    if !out.join("default.yaml").is_file() || !out.join("rime_ice.schema.yaml").is_file() {
        return Err("rime-ice archive missing default.yaml / rime_ice.schema.yaml".into());
    }
    Ok((out, file_count))
}

/// Push the extracted rime-ice tree into Trime's user data dir.
/// Preserves user files already in the guest (user.yaml, userdb,
/// custom_phrase.txt is only pushed when absent) and removes the
/// compiled build/ so Trime recompiles with the new dictionary.
/// One adb push with retries. Returns the push output.
fn adb_push_retry(adb: &Adb, rt: &Runtime, sources: &[String], dst: &str) -> Result<String, String> {
    let mut last_err = String::new();
    for attempt in 1..=3 {
        let serial = rt.serial();
        let mut args: Vec<&str> = vec!["-s", &serial, "push"];
        args.extend(sources.iter().map(|s| s.as_str()));
        args.push(dst);
        match adb.run(&args, Duration::from_secs(600)) {
            Ok(text) if !(text.contains("error") && !text.contains("files pushed")) => {
                return Ok(text);
            }
            Ok(text) => last_err = text.trim().to_string(),
            Err(e) => last_err = e,
        }
        if attempt < 3 {
            std::thread::sleep(Duration::from_secs(2 * attempt));
        }
    }
    Err(last_err)
}

/// Count regular files under the guest rime dir (0 on failure).
fn guest_rime_file_count(adb: &Adb) -> usize {
    adb.shell(
        &["find", GUEST_RIME_DIR, "-type", "f"],
        Duration::from_secs(60),
    )
    .map(|t| t.lines().filter(|l| !l.trim().is_empty()).count())
    .unwrap_or(0)
}

/// Verify a deploy actually landed: key files present and at
/// least `expected` files in the guest dir (user files/build
/// only add to the count, so >= is the right check).
fn verify_deploy(adb: &Adb, expected: usize) -> Result<(), String> {
    for name in ["default.yaml", "rime_ice.schema.yaml"] {
        if !guest_file_exists(adb, &format!("{GUEST_RIME_DIR}/{name}")) {
            return Err(format!("rime-ice deploy incomplete: {name} missing in guest"));
        }
    }
    let got = guest_rime_file_count(adb);
    if got < expected {
        return Err(format!(
            "rime-ice deploy incomplete: {got} files in guest, expected at least {expected}"
        ));
    }
    Ok(())
}

/// All regular files under `tree`, as sorted relative paths
/// with `/` separators (guest/zip form).
fn collect_rel_files(tree: &Path) -> Result<Vec<String>, String> {
    fn walk(dir: &Path, base: &Path, out: &mut Vec<String>) -> Result<(), String> {
        for e in std::fs::read_dir(dir).map_err(|e| e.to_string())? {
            let e = e.map_err(|e| e.to_string())?;
            let path = e.path();
            if path.is_dir() {
                walk(&path, base, out)?;
            } else if path.is_file() {
                let rel = path.strip_prefix(base).map_err(|e| e.to_string())?;
                out.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    walk(tree, tree, &mut out)?;
    out.sort();
    Ok(out)
}

/// Pack the extracted tree into ONE deploy zip (dotfiles were
/// already excluded by extract_rime_ice). A single archive is
/// the reliable transport: `adb push <tree>/. <dst>/` silently
/// dropped most nested files on a real device (2026-12-18:
/// 63 of 164 files landed, push still reported success), and
/// Adb::run ignores exit status so nothing noticed until the
/// post-deploy count check.
fn build_deploy_zip(tree: &Path, files: &[String], dest: &Path) -> Result<(), String> {
    use std::io::Write;
    let f = std::fs::File::create(dest).map_err(|e| e.to_string())?;
    let mut w = zip::ZipWriter::new(f);
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for rel in files {
        w.start_file(rel, opts).map_err(|e| e.to_string())?;
        let bytes = std::fs::read(tree.join(rel)).map_err(|e| e.to_string())?;
        w.write_all(&bytes).map_err(|e| e.to_string())?;
    }
    w.finish().map_err(|e| e.to_string())?;
    Ok(())
}

/// Relative paths of regular files currently in the guest dir.
fn guest_rel_files(adb: &Adb) -> std::collections::HashSet<String> {
    let prefix = format!("{GUEST_RIME_DIR}/");
    adb.shell(&["find", GUEST_RIME_DIR, "-type", "f"], Duration::from_secs(60))
        .map(|t| {
            t.lines()
                .map(|l| l.trim())
                .filter_map(|l| l.strip_prefix(&prefix).map(|r| r.to_string()))
                .collect()
        })
        .unwrap_or_default()
}

fn missing_files(
    expected: &[String],
    guest: &std::collections::HashSet<String>,
) -> Vec<String> {
    expected.iter().filter(|f| !guest.contains(*f)).cloned().collect()
}

/// Extract the deploy archive inside the guest. Probes toybox
/// unzip (present on AOSP images as /system/bin/unzip); returns
/// false when no extractor works so the caller falls back to
/// per-file push.
fn guest_extract_zip(adb: &Adb, archive: &str) -> bool {
    for prog in ["unzip", "toybox unzip"] {
        let cmd = format!(
            "{prog} -o -q {} -d {}; echo DN_EXIT:$?",
            shell_quote(archive),
            shell_quote(GUEST_RIME_DIR)
        );
        if let Ok(text) = adb.shell(&[&cmd], Duration::from_secs(300)) {
            if parse_exit_marker(&text) == Some(0) {
                return true;
            }
        }
    }
    false
}

/// Push exactly the missing files, one by one, creating guest
/// parent dirs first. Used when guest extraction is unavailable
/// or landed incomplete; retries only what is still missing.
fn push_missing_files(
    adb: &Adb,
    rt: &Runtime,
    tree: &Path,
    expected: &[String],
) -> Result<(), String> {
    for _round in 0..3 {
        let missing = missing_files(expected, &guest_rel_files(adb));
        if missing.is_empty() {
            return Ok(());
        }
        for rel in &missing {
            let guest_path = format!("{GUEST_RIME_DIR}/{rel}");
            if let Some(parent) = guest_path.rsplit_once('/').map(|(p, _)| p.to_string()) {
                let cmd = format!("mkdir -p {}", shell_quote(&parent));
                let _ = adb.shell(&[&cmd], Duration::from_secs(30));
            }
            let host = tree.join(rel);
            adb_push_retry(adb, rt, &[host.display().to_string()], &guest_path)
                .map_err(|e| format!("rime-ice push failed for {rel}: {e}"))?;
        }
    }
    let missing = missing_files(expected, &guest_rel_files(adb));
    if missing.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "rime-ice deploy incomplete: {} files still missing (e.g. {})",
            missing.len(),
            missing.first().cloned().unwrap_or_default()
        ))
    }
}

/// ROOT CAUSE of the 2026-12-18 exit(10) loop (final5 log
/// 16:41): exitProcess(10) is TrimeApplication's uncaught-
/// exception handler, not a storage code. The exception is
/// on a background thread ~0.2s after start, right after
/// vold/StorageManagerService "Failed to fixup app dir for
/// com.osfans.trime / Failed to set project id on
/// /data/media/0/Android/data/com.osfans.trime/". Our deploy
/// created that tree as shell (adb mkdir/push/unzip, and the
/// pm-clear recovery `mv`ed it back as shell), so it is
/// shell-owned; Trime (u0a194) then cannot write its own
/// externalFilesDir/rime (DataManager.sync copyFile,
/// build/, userdb) -> IOException -> exit(10) -> IME service
/// restart -> loop. Internal filesDir is NOT an alternative:
/// userDataDir is hardcoded externalFilesDir/rime in both
/// storage modes (UserDataManager.kt:107), filesDir only if
/// getExternalFilesDir returns null. Fix: after every
/// shell-side write into the tree, chown the REAL path
/// (/data/media/0/...; /sdcard is FUSE and chown there does
/// not stick) to app uid : ext_data_rw (1077), dirs 2770,
/// files 660, restorecon. No-root fallback: chmod a+rwX.
fn ownership_fix_cmd() -> String {
    format!(
        "uid=$(stat -c %u /data/data/{TRIME_PKG}) && [ -n \"$uid\" ] && \
         mkdir -p /data/media/0/Android/data/{TRIME_PKG}/files/rime && \
         chown -R $uid:1077 /data/media/0/Android/data/{TRIME_PKG} && \
         find /data/media/0/Android/data/{TRIME_PKG} -type d -exec chmod 2770 {{}} + && \
         find /data/media/0/Android/data/{TRIME_PKG} -type f -exec chmod 660 {{}} + && \
         (restorecon -R /data/media/0/Android/data/{TRIME_PKG} 2>/dev/null || true)"
    )
}

fn fix_trime_external_ownership(adb: &Adb) {
    if su_shell(adb, &ownership_fix_cmd()).is_some() {
        return;
    }
    // No root: best effort via FUSE view.
    let cmd = format!(
        "chmod -R a+rwX {} 2>/dev/null; true",
        shell_quote("/sdcard/Android/data/com.osfans.trime")
    );
    let _ = adb.shell(&[&cmd], Duration::from_secs(60));
}

fn deploy_rime_ice(adb: &Adb, rt: &Runtime, zip_path: &Path) -> Result<(), String> {
    let (tree, expected_count) = extract_rime_ice(zip_path, &ime_cache_dir())?;
    let files = collect_rel_files(&tree)?;
    debug_assert_eq!(files.len(), expected_count);
    adb.shell(&["mkdir", "-p", GUEST_RIME_DIR], Duration::from_secs(15))?;

    // Reliable transport: ONE archive push + guest-side extract.
    let archive_host = ime_cache_dir().join("rime-ice-deploy.zip");
    build_deploy_zip(&tree, &files, &archive_host)?;
    let archive_guest = "/sdcard/Download/droidnest-rime-ice-deploy.zip";
    let _ = adb.shell(&["mkdir", "-p", "/sdcard/Download"], Duration::from_secs(15));
    let host_size = std::fs::metadata(&archive_host).map(|m| m.len()).unwrap_or(0);
    let mut pushed = false;
    for _ in 0..3 {
        if adb_push_retry(
            adb,
            rt,
            &[archive_host.display().to_string()],
            archive_guest,
        )
        .is_ok()
        {
            let cmd = format!("stat -c %s {}", shell_quote(archive_guest));
            let guest_size: u64 = adb
                .shell(&[&cmd], Duration::from_secs(30))
                .ok()
                .and_then(|t| t.trim().lines().next().and_then(|l| l.trim().parse().ok()))
                .unwrap_or(0);
            if guest_size == host_size && host_size > 0 {
                pushed = true;
                break;
            }
        }
    }
    if pushed {
        // Extract; even if the extractor reports failure, the
        // missing-file loop below repairs whatever did not land.
        let _ = guest_extract_zip(adb, archive_guest);
        let cmd = format!("rm -f {}", shell_quote(archive_guest));
        let _ = adb.shell(&[&cmd], Duration::from_secs(15));
    }
    // Verify by name, repair only the missing, then final count.
    push_missing_files(adb, rt, &tree, &files)?;
    verify_deploy(adb, expected_count)?;
    // Force recompile on next keyboard open; keep user data.
    let _ = adb.shell(
        &["rm", "-rf", &format!("{GUEST_RIME_DIR}/build")],
        Duration::from_secs(30),
    );
    // Everything above landed as shell; hand the tree to Trime.
    fix_trime_external_ownership(adb);
    Ok(())
}

/// Remove Google Pinyin so it is not selectable: uninstall for
/// user 0 (system app: removal is per-user and survives reboot
/// in the emulator, userdata-persisted), falling back to
/// disable-user. Verified via pm path / pm list disabled.
/// Best-effort: failure is logged by caller path via Err only
/// when both methods fail AND the package is still enabled.
fn remove_google_pinyin(adb: &Adb) -> Result<(), String> {
    let present = adb
        .shell(&["pm", "path", GOOGLE_PINYIN_PKG], Duration::from_secs(20))
        .map(|t| t.contains("package:"))
        .unwrap_or(false);
    if !present {
        return Ok(()); // already removed for this user
    }
    let _ = adb.shell(
        &["pm", "uninstall", "--user", "0", GOOGLE_PINYIN_PKG],
        Duration::from_secs(60),
    );
    let still = adb
        .shell(&["pm", "path", GOOGLE_PINYIN_PKG], Duration::from_secs(20))
        .map(|t| t.contains("package:"))
        .unwrap_or(false);
    if !still {
        return Ok(());
    }
    // Fallback: disable for user 0 (also reboot-persistent).
    let _ = adb.shell(
        &["pm", "disable-user", "--user", "0", GOOGLE_PINYIN_PKG],
        Duration::from_secs(60),
    );
    let disabled = adb
        .shell(
            &["pm", "list", "packages", "-d"],
            Duration::from_secs(20),
        )
        .map(|t| t.contains(GOOGLE_PINYIN_PKG))
        .unwrap_or(false);
    if disabled {
        Ok(())
    } else {
        Err(format!("could not remove/disable {GOOGLE_PINYIN_PKG}"))
    }
}

/// Trime 3.3.13 first-run wizard (verified in upstream source,
/// tag v3.3.13): MainActivity redirects to SetupActivity while
/// any of Mode/Enable/Select is undone. Mode is done iff
/// `UserDataManager.isStorageChoiceDone()`: APP_STORAGE mode is
/// always done, but the DEFAULT mode is EXTERNAL_SYNC
/// (AppPrefs.Profile.DATA_STORAGE_MODE =
/// "profile_data_storage_mode", default EXTERNAL_SYNC), which
/// is only done once the user picks an external folder — so a
/// fresh install blocks on "Step 1 / Choose how Trime stores
/// Rime data" with NEXT greyed out, and Rime deploy is also
/// gated on `isStorageAvailable()` (false in that state).
/// Enable/Select are done by our `ime enable` + `ime set`.
/// The user data dir is externalFilesDir/rime in BOTH modes,
/// i.e. exactly GUEST_RIME_DIR, so presetting the mode to
/// APP_STORAGE makes the deployed dictionary just work and
/// the wizard never appears. The enum is stored as its name
/// string in the default SharedPreferences file
/// (PreferenceManager: `<pkg>_preferences.xml`, CE storage).
const TRIME_PREFS_GUEST: &str =
    "/data/data/com.osfans.trime/shared_prefs/com.osfans.trime_preferences.xml";
const TRIME_STORAGE_MODE_KEY: &str = "profile_data_storage_mode";
const TRIME_EXTERNAL_URI_KEY: &str = "profile_external_rime_tree_uri";

/// Extract a `<string name="key">value</string>` pref value.
fn pref_string_value(xml: &str, key: &str) -> Option<String> {
    let needle = format!("<string name=\"{key}\">");
    let start = xml.find(&needle)? + needle.len();
    let end = xml[start..].find("</string>")? + start;
    Some(xml[start..end].to_string())
}

/// True when the storage choice is already settled and must
/// not be overridden: app-specific mode, or external sync
/// with a folder the user actually picked.
fn storage_choice_done(xml: &str) -> bool {
    match pref_string_value(xml, TRIME_STORAGE_MODE_KEY).as_deref() {
        Some("APP_STORAGE") => true,
        Some("EXTERNAL_SYNC") => pref_string_value(xml, TRIME_EXTERNAL_URI_KEY)
            .map(|u| !u.trim().is_empty())
            .unwrap_or(false),
        // Missing key = upstream default EXTERNAL_SYNC, no
        // folder picked = wizard blocks. Unknown value: also
        // preset, Trime would fail to parse it anyway.
        _ => false,
    }
}


/// Strip our DN_EXIT marker (and anything after it) from guest
/// output. ROOT CAUSE of the 2026-12-18 Trime crash-on-open:
/// `su_shell` returned the raw output including the trailing
/// "DN_EXIT:0" line, `preset_via_prefs` merged into that text
/// and wrote it back, so the prefs XML ended with
/// "</map>\nDN_EXIT:0" — junk after the document element.
/// Trime then died on open parsing its own preferences, and
/// because the mode read back as APP_STORAGE the corrupt file
/// was treated as settled and never repaired.
fn strip_exit_marker(text: &str) -> String {
    match text.rfind("DN_EXIT:") {
        Some(pos) => text[..pos].trim_end().to_string(),
        None => text.to_string(),
    }
}

/// Minimal well-formedness check for a SharedPreferences XML
/// map: optional xml declaration, exactly one <map> root,
/// balanced entry tags, nothing after </map>. Host-side gate
/// before anything is installed into the guest, and the
/// repair trigger for files corrupted by older builds.
fn validate_prefs_xml(xml: &str) -> bool {
    let t = xml.trim();
    if t.is_empty() || t.contains("DN_EXIT:") {
        return false;
    }
    let body = if let Some(rest) = t.strip_prefix("<?xml") {
        match rest.find("?>") {
            Some(end) => rest[end + 2..].trim_start(),
            None => return false,
        }
    } else {
        t
    };
    if !body.starts_with("<map") || !body.ends_with("</map>") {
        return false;
    }
    if body.matches("<map").count() != 1 || body.matches("</map>").count() != 1 {
        return false;
    }
    // Balanced tags (values are entity-escaped by Android, so
    // a raw '<' always starts a tag).
    let mut stack: Vec<&str> = Vec::new();
    let mut rest = body;
    while let Some(lt) = rest.find('<') {
        let Some(gt) = rest[lt..].find('>') else { return false };
        let tag = &rest[lt + 1..lt + gt];
        rest = &rest[lt + gt + 1..];
        if let Some(name) = tag.strip_prefix('/') {
            if stack.pop() != Some(name.trim()) {
                return false;
            }
        } else if tag.ends_with('/') {
            // self-closing entry: <int ... /> etc.
        } else {
            let name = tag.split_whitespace().next().unwrap_or("");
            if name.is_empty() {
                return false;
            }
            stack.push(name);
        }
    }
    stack.is_empty()
}

/// Salvage a prefs file corrupted by older builds: drop the
/// exit marker and truncate anything after </map>. Returns
/// None when nothing trustworthy remains (caller rebuilds a
/// minimal map — losing other prefs beats crashing Trime).
fn sanitize_prefs_xml(xml: &str) -> Option<String> {
    let stripped = strip_exit_marker(xml);
    let end = stripped.rfind("</map>")? + "</map>".len();
    let candidate = format!("{}\n", stripped[..end].trim_end());
    if validate_prefs_xml(&candidate) {
        Some(candidate)
    } else {
        None
    }
}

/// Merge `profile_data_storage_mode=APP_STORAGE` into existing
/// prefs XML, preserving every other entry. Empty/missing
/// input yields a minimal valid map.
fn merge_app_storage_pref(xml: &str) -> String {
    // Never merge into corrupt text: salvage what validates,
    // otherwise rebuild minimal (repairs DN_EXIT-corrupted
    // files from the previous build).
    let sanitized;
    let xml = match sanitize_prefs_xml(xml) {
        Some(clean) => {
            sanitized = clean;
            &sanitized
        }
        None => "",
    };
    let entry =
        format!("<string name=\"{TRIME_STORAGE_MODE_KEY}\">APP_STORAGE</string>");
    let needle = format!("<string name=\"{TRIME_STORAGE_MODE_KEY}\">");
    if let Some(start) = xml.find(&needle) {
        if let Some(rel_end) = xml[start..].find("</string>") {
            let end = start + rel_end + "</string>".len();
            return format!("{}{}{}", &xml[..start], entry, &xml[end..]);
        }
    }
    if let Some(pos) = xml.rfind("</map>") {
        return format!("{}    {}\n{}", &xml[..pos], entry, &xml[pos..]);
    }
    format!(
        "<?xml version='1.0' encoding='utf-8' standalone='yes' ?>\n<map>\n    {entry}\n</map>\n"
    )
}

/// Run a guest command as root (Magisk su), returning output
/// only when the exit marker says 0.
fn su_shell(adb: &Adb, cmd: &str) -> Option<String> {
    let wrapped = format!("su -c {}; echo DN_EXIT:$?", shell_quote(cmd));
    let text = adb.shell(&[&wrapped], Duration::from_secs(60)).ok()?;
    if parse_exit_marker(&text) == Some(0) {
        // Callers treat this as file content (prefs XML): the
        // marker must never leak into it (see strip_exit_marker).
        Some(strip_exit_marker(&text))
    } else {
        None
    }
}

fn root_available(adb: &Adb) -> bool {
    su_shell(adb, "id").map(|t| t.contains("uid=0")).unwrap_or(false)
}

/// Preset via root-written SharedPreferences. Returns
/// Ok(true) when the choice is settled afterwards (written by
/// us or already settled), Ok(false) when root is unavailable
/// and the caller should use the UI fallback.
fn preset_via_prefs(adb: &Adb, rt: &Runtime) -> Result<bool, String> {
    if !root_available(adb) {
        return Ok(false);
    }
    // Existing prefs (may not exist before first launch).
    let existing = su_shell(adb, &format!("cat {TRIME_PREFS_GUEST} 2>/dev/null"))
        .unwrap_or_default();
    if storage_choice_done(&existing) && validate_prefs_xml(&existing) {
        return Ok(true);
    }
    // Settled-but-corrupt (DN_EXIT junk from the previous
    // build) falls through and is rewritten sanitized below.
    // Stop the app so an in-memory copy cannot overwrite the
    // file on exit; it is relaunched below to clear the
    // stopped state and prove the wizard is gone.
    let _ = adb.shell(&["am", "force-stop", TRIME_PKG], Duration::from_secs(20));
    let merged = merge_app_storage_pref(&existing);
    let merged = if validate_prefs_xml(&merged) {
        merged
    } else {
        merge_app_storage_pref("")
    };
    debug_assert!(validate_prefs_xml(&merged));
    std::fs::create_dir_all(ime_cache_dir()).map_err(|e| e.to_string())?;
    let host = ime_cache_dir().join("trime-preferences.xml");
    std::fs::write(&host, &merged).map_err(|e| e.to_string())?;
    let guest_tmp = "/sdcard/Download/droidnest-trime-preferences.xml";
    let _ = adb.shell(&["mkdir", "-p", "/sdcard/Download"], Duration::from_secs(15));
    adb_push_retry(adb, rt, &[host.display().to_string()], guest_tmp)?;
    // Install with the app's own uid/gid (from its data dir)
    // and 660, like SharedPreferences itself creates it.
    // Atomic install: stage inside shared_prefs itself, fix
    // ownership/mode/SELinux on the staged file AND the dir
    // (a root-created dir would lock Trime out of writing its
    // own prefs), then rename over the old file. A crash
    // mid-write can never leave a half-written prefs file.
    // The stale .bak is dropped so Android cannot resurrect
    // a corrupt backup.
    let prefs_dir = format!("/data/data/{TRIME_PKG}/shared_prefs");
    let staged = format!("{prefs_dir}/.droidnest-prefs.tmp");
    let install = format!(
        "mkdir -p {prefs_dir} && \
         cp {guest_tmp} {staged} && \
         chown $(stat -c %u:%g /data/data/{TRIME_PKG}) {prefs_dir} {staged} && \
         chmod 770 {prefs_dir} && chmod 660 {staged} && \
         (restorecon {prefs_dir} {staged} 2>/dev/null || true) && \
         mv -f {staged} {TRIME_PREFS_GUEST} && \
         rm -f {TRIME_PREFS_GUEST}.bak {guest_tmp}"
    );
    if su_shell(adb, &install).is_none() {
        return Err("could not write Trime preferences as root".into());
    }
    // Read back and verify, never assume.
    let back = su_shell(adb, &format!("cat {TRIME_PREFS_GUEST}"))
        .ok_or("could not read back Trime preferences")?;
    if pref_string_value(&back, TRIME_STORAGE_MODE_KEY).as_deref() != Some("APP_STORAGE")
        || !validate_prefs_xml(&back)
    {
        return Err("Trime storage mode preset did not stick".into());
    }
    Ok(true)
}


/// Recent AndroidRuntime fatal-exception lines mentioning
/// Trime, for droidnest.log. Empty when no crash is in the
/// buffer. The 2026-12-18 crash left no trace in our log at
/// all — verify only checked the wizard radio, and a crashed
/// Trime shows no radio, so it passed.
fn extract_crash_excerpt(text: &str) -> String {
    // Trime-pid/package scoped ONLY. The old keyword filter
    // mixed unrelated crashes into the excerpt (2026-12-18
    // 16:41: googlequicksearchbox FATAL + vold lines naming
    // Trime -> verify false-failed -> pm clear recovery ->
    // shell-owned restore -> real exit(10) loop). Threadtime
    // format: "MM-DD HH:MM:SS.mmm pid tid level tag: msg";
    // Trime's own tag is truncated to "om.osfans.trime".
    let mut trime_pids: std::collections::HashSet<&str> = Default::default();
    for line in text.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() < 6 { continue; }
        let (pid, tag) = (f[2], f[5]);
        if tag.starts_with("om.osfans.trime") || tag.starts_with("com.osfans.trime") {
            trime_pids.insert(pid);
        }
        // "Start proc 3937:com.osfans.trime/..." / "Process
        // com.osfans.trime (pid 3937)" / "Process: ..., PID: n"
        if line.contains(TRIME_PKG) {
            for tok in line.split(|c: char| !c.is_ascii_digit()) {
                if tok.len() >= 3 && line.contains(&format!("proc {tok}:")) {
                    trime_pids.insert(tok);
                }
            }
            if let Some(pos) = line.find("(pid ") {
                let n: String = line[pos+5..].chars().take_while(|c| c.is_ascii_digit()).collect();
                if !n.is_empty() {
                    // leak-free: find the slice in the line
                    if let Some(slice) = line[pos+5..].split(|c: char| !c.is_ascii_digit()).next() {
                        trime_pids.insert(slice);
                    }
                }
            }
        }
    }
    let hits: Vec<&str> = text.lines().filter(|line| {
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() >= 6 && trime_pids.contains(f[2]) { return true; }
        // System lines naming the package (vold fixup,
        // ActivityManager died/restart) are Trime evidence;
        // other apps' FATAL/stack lines never are.
        line.contains(TRIME_PKG)
    }).collect();
    if hits.is_empty() {
        return "(no Trime crash lines)".into();
    }
    let start = hits.len().saturating_sub(80);
    hits[start..].join("\n")
}

fn trime_crash_logcat(adb: &Adb) -> String {
    // Full buffers, not `-s AndroidRuntime:E`: that filter misses
    // native librime SIGSEGV (DEBUG/libc tags, crash buffer) and
    // brief format may omit package name -> empty excerpt, which
    // is exactly what happened 16:25 final4.
    let mut all = String::new();
    for args in [&["logcat","-d","-v","threadtime"][..], &["logcat","-b","crash","-d","-v","threadtime"][..]] {
        if let Ok(t) = adb.shell(args, Duration::from_secs(25)) { all.push_str(&t); all.push('\n'); }
    }
    extract_crash_excerpt(&all)
}

fn log_trime_crash(adb: &Adb, log: &dyn Fn(String)) {
    let crash = trime_crash_logcat(adb);
    if !crash.is_empty() {
        log(format!("Trime crash (logcat AndroidRuntime):\n{crash}"));
    }
}

/// After preset + `ime enable` + `ime set`, launch Trime once:
/// clears any force-stop state from the prefs write and proves
/// the setup wizard no longer appears (all three pages done).
/// A failed UI dump is not fatal — the prefs readback already
/// verified the preset; only a visible wizard radio fails.
fn verify_no_wizard(adb: &Adb) -> Result<(), String> {
    // NO visible launch (flashed Rime on boot). Clear logcat
    // first so stale crashes (ours or other apps') cannot
    // false-fail verify and trigger destructive recovery;
    // then wait long enough for an IME-service restart cycle
    // (1s/4s backoff) to exit(10) again if still broken.
    let _ = adb.shell(&["logcat", "-c"], Duration::from_secs(15));
    let _ = adb.shell(&["logcat", "-b", "crash", "-c"], Duration::from_secs(15));
    std::thread::sleep(Duration::from_secs(5));
    let dump = adb.shell(&["dumpsys","input_method"], Duration::from_secs(20)).unwrap_or_default();
    let crash = trime_crash_logcat(adb);
    let _ = adb.shell(&["input","keyevent","3"], Duration::from_secs(15));
    // Excerpt is Trime-pid/package scoped, so these markers
    // can only be Trime's own death now.
    if crash.contains("System.exit called, status: 10")
        || crash.contains("FATAL EXCEPTION")
        || crash.contains("Fatal signal")
    {
        return Err(format!("Trime crashed:\n{crash}"));
    }
    if !dump.contains(TRIME_PKG) && default_ime(adb) != TRIME_IME_ID {
        return Err(format!("Trime not bound as IME:\n{crash}"));
    }
    Ok(())
}

/// Center of a UI element by resource-id in a uiautomator
/// dump, plus its enabled flag. Attribute order in dumps is
/// stable enough that bounds/enabled follow resource-id.
fn ui_element_center(dump: &str, resource_id: &str) -> Option<((i32, i32), bool)> {
    let needle = format!("resource-id=\"{resource_id}\"");
    let start = dump.find(&needle)? + needle.len();
    let seg = &dump[start..dump[start..].find("/>").map(|e| start + e).unwrap_or(dump.len())];
    let enabled = !seg.contains("enabled=\"false\"");
    let b = seg.find("bounds=\"[")? + "bounds=\"[".len();
    let coords: Vec<i32> = seg[b..]
        .split(|c: char| !c.is_ascii_digit() && c != '-')
        .filter(|s| !s.is_empty())
        .take(4)
        .filter_map(|s| s.parse().ok())
        .collect();
    if coords.len() != 4 {
        return None;
    }
    Some((((coords[0] + coords[2]) / 2, (coords[1] + coords[3]) / 2), enabled))
}

fn ui_dump(adb: &Adb) -> String {
    let _ = adb.shell(
        &["uiautomator", "dump", "/sdcard/droidnest-ui.xml"],
        Duration::from_secs(30),
    );
    adb.shell(&["cat", "/sdcard/droidnest-ui.xml"], Duration::from_secs(30))
        .unwrap_or_default()
}

fn ui_tap(adb: &Adb, x: i32, y: i32) {
    let _ = adb.shell(
        &["input", "tap", &x.to_string(), &y.to_string()],
        Duration::from_secs(15),
    );
    std::thread::sleep(Duration::from_millis(800));
}

/// No-root fallback: drive the wizard itself by resource-id
/// (language-independent). Only touches it when it is in the
/// exact blocking state from the bug report — storage radio
/// visible AND NEXT disabled (no folder picked); a settled
/// external-sync choice has NEXT enabled and is left alone.
/// Caller must `ime enable` + `ime set` first so the Enable /
/// Select pages are already done and NEXT walks through.
fn preset_via_ui(adb: &Adb) -> Result<(), String> {
    let _ = adb.shell(
        &["am", "start", "-n", &format!("{TRIME_PKG}/.ui.main.MainActivity")],
        Duration::from_secs(20),
    );
    std::thread::sleep(Duration::from_secs(2));
    let dump = ui_dump(adb);
    let radio = ui_element_center(
        &dump,
        &format!("{TRIME_PKG}:id/app_specific_storage_option"),
    );
    let Some(((x, y), _)) = radio else {
        // No wizard radio: choice already settled (or main UI).
        let _ = adb.shell(&["input", "keyevent", "3"], Duration::from_secs(15));
        return Ok(());
    };
    let next = ui_element_center(&dump, &format!("{TRIME_PKG}:id/next_button"));
    if next.map(|(_, enabled)| enabled).unwrap_or(false) {
        // NEXT already enabled = a folder was picked; respect it.
        let _ = adb.shell(&["input", "keyevent", "3"], Duration::from_secs(15));
        return Ok(());
    }
    ui_tap(adb, x, y);
    // NEXT through Mode -> Enable -> Select -> Done. Pages
    // already done (ime enabled+selected) just advance.
    for _ in 0..4 {
        let dump = ui_dump(adb);
        match ui_element_center(&dump, &format!("{TRIME_PKG}:id/next_button")) {
            Some(((nx, ny), true)) => ui_tap(adb, nx, ny),
            _ => break,
        }
    }
    let dump = ui_dump(adb);
    let _ = adb.shell(&["input", "keyevent", "3"], Duration::from_secs(15));
    if dump.contains("app_specific_storage_option") {
        return Err("Trime setup wizard still showing after UI preset".into());
    }
    Ok(())
}

fn preset_clean_prefs(adb: &Adb, rt: &Runtime) -> Result<(), String> {
    // Force minimal valid prefs, discarding any other entries
    // (a corrupt non-storage entry can crash Trime even when
    // storage mode itself is settled/valid XML).
    if !root_available(adb) { return preset_trime_app_storage(adb, rt); }
    let _ = adb.shell(&["am","force-stop",TRIME_PKG], Duration::from_secs(20));
    std::fs::create_dir_all(ime_cache_dir()).map_err(|e| e.to_string())?;
    let host = ime_cache_dir().join("trime-preferences.xml");
    std::fs::write(&host, merge_app_storage_pref("")).map_err(|e| e.to_string())?;
    let guest_tmp = "/sdcard/Download/droidnest-trime-preferences.xml";
    adb_push_retry(adb, rt, &[host.display().to_string()], guest_tmp)?;
    let prefs_dir = format!("/data/data/{TRIME_PKG}/shared_prefs");
    let staged = format!("{prefs_dir}/.droidnest-prefs.tmp");
    let install = format!("mkdir -p {prefs_dir} && cp {guest_tmp} {staged} && chown $(stat -c %u:%g /data/data/{TRIME_PKG}) {prefs_dir} {staged} && chmod 770 {prefs_dir} && chmod 660 {staged} && (restorecon {prefs_dir} {staged} 2>/dev/null || true) && mv -f {staged} {TRIME_PREFS_GUEST} && rm -f {TRIME_PREFS_GUEST}.bak {guest_tmp}");
    if su_shell(adb, &install).is_none() { return Err("could not write clean Trime preferences".into()); }
    Ok(())
}

/// Verify; on crash/exit do one robust recovery and re-verify:
/// preserve external rime dir, pm clear internal data (stale
/// prefs/.bak/build/user state), restore rime, delete build/,
/// clean preset, ensure schema, set default.
fn verify_or_recover(adb: &Adb, rt: &Runtime, log: &dyn Fn(String)) -> Result<(), String> {
    match verify_no_wizard(adb) {
        Ok(()) => Ok(()),
        Err(first) => {
            // Step 1 (non-destructive): shell-owned external
            // tree is the known exit(10) cause. Fix ownership,
            // drop stale build, clean prefs, re-verify. The
            // old code jumped straight to pm clear and restored
            // the tree as shell, recreating the cause.
            log(format!("Trime verify failed, fixing ownership first:\n{first}"));
            fix_trime_external_ownership(adb);
            let _ = adb.shell(&["rm","-rf",&format!("{GUEST_RIME_DIR}/build")], Duration::from_secs(30));
            let _ = enable_trime(adb);
            preset_clean_prefs(adb, rt)?;
            ensure_default_schema(adb, rt)?;
            fix_trime_external_ownership(adb);
            set_default_ime(adb)?;
            if verify_no_wizard(adb).is_ok() {
                return Ok(());
            }
            // Step 2 (last resort): pm clear, preserving the
            // rime tree, then ownership-fix the restore.
            log("Trime still crashing, pm clear recovery".into());
            let backup = "/sdcard/Download/droidnest-rime-backup";
            let _ = adb.shell(&["rm","-rf",backup], Duration::from_secs(30));
            let _ = adb.shell(&["mv",GUEST_RIME_DIR,backup], Duration::from_secs(60));
            let _ = adb.shell(&["pm","clear",TRIME_PKG], Duration::from_secs(30));
            let parent = "/sdcard/Android/data/com.osfans.trime/files";
            let _ = adb.shell(&["mkdir","-p",parent], Duration::from_secs(15));
            let _ = adb.shell(&["mv",backup,GUEST_RIME_DIR], Duration::from_secs(60));
            let _ = adb.shell(&["rm","-rf",&format!("{GUEST_RIME_DIR}/build")], Duration::from_secs(30));
            if guest_rime_file_count(adb) < 100 {
                let zip = ensure_payload(rt, "rime-ice.zip", RIME_ICE_URL, RIME_ICE_SHA256, None)?;
                deploy_rime_ice(adb, rt, &zip)?;
            }
            fix_trime_external_ownership(adb);
            let _ = enable_trime(adb);
            preset_clean_prefs(adb, rt)?;
            ensure_default_schema(adb, rt)?;
            fix_trime_external_ownership(adb);
            set_default_ime(adb)?;
            verify_no_wizard(adb).map_err(|e| format!("Trime still crashing after pm clear recovery:\n{e}"))
        }
    }
}

/// Make Trime usable without its first-run wizard: preset
/// app-specific storage (our deploy dir) before `ime set`.
/// Root prefs write preferred; UI automation fallback when
/// Magisk root is off.
fn preset_trime_app_storage(adb: &Adb, rt: &Runtime) -> Result<(), String> {
    if preset_via_prefs(adb, rt)? {
        return Ok(());
    }
    // UI fallback needs Enable/Select already done.
    set_default_ime(adb)?;
    preset_via_ui(adb)
}

/// Chinese （雾凇拼音） enabled + default out of the box, no
/// manual "add language" step. rime-ice's own default.yaml
/// already lists rime_ice first, BUT Trime's
/// ensureDefaultCustomConfig() writes default.custom.yaml on
/// first Rime start (when absent) patching schema_list to
/// luna_pinyin/luna_pinyin_simp only — that patch replaces
/// the list, so rime_ice is not even enabled and the user
/// must add Chinese manually (real report 2026-12-18).
/// Levers select_schemas persists enabled schemata in exactly
/// this file, so presetting it is the supported mechanism.
/// Returns None when rime_ice is already enabled.
fn merge_default_custom(existing: &str) -> Option<String> {
    if existing.contains("schema: rime_ice") {
        return None;
    }
    let ours = "patch:\n  schema_list:\n    - schema: rime_ice\n";
    let trimmed = existing.trim();
    if trimmed.is_empty() {
        return Some(ours.to_string());
    }
    // Trime's luna bootstrap (only patch/schema_list/luna
    // lines): replace wholesale so rime_ice is the default,
    // not an extra entry behind luna.
    let bootstrap_only = trimmed.lines().all(|l| {
        let l = l.trim();
        l.is_empty()
            || l == "patch:"
            || l == "schema_list:"
            || l.starts_with("- schema: luna_pinyin")
    });
    if bootstrap_only {
        return Some(ours.to_string());
    }
    // User-customized file: insert rime_ice as first enabled
    // schema, preserving everything else.
    let mut out = String::new();
    let mut inserted = false;
    for line in existing.lines() {
        out.push_str(line);
        out.push('\n');
        if !inserted && line.trim() == "schema_list:" {
            let indent = &line[..line.len() - line.trim_start().len()];
            out.push_str(&format!("{indent}  - schema: rime_ice\n"));
            inserted = true;
        }
    }
    if inserted {
        return Some(out);
    }
    if existing.lines().any(|l| l.trim() == "patch:") {
        let mut out = String::new();
        let mut done = false;
        for line in existing.lines() {
            out.push_str(line);
            out.push('\n');
            if !done && line.trim() == "patch:" {
                out.push_str("  schema_list:\n    - schema: rime_ice\n");
                done = true;
            }
        }
        return Some(out);
    }
    Some(format!("{}\n{ours}", existing.trim_end()))
}

fn ensure_default_schema(adb: &Adb, rt: &Runtime) -> Result<(), String> {
    let guest = format!("{GUEST_RIME_DIR}/default.custom.yaml");
    let existing = adb
        .shell(&["cat", &guest], Duration::from_secs(20))
        .unwrap_or_default();
    // adb cat of a missing file prints an error, not YAML.
    let existing = if existing.contains("No such file") {
        String::new()
    } else {
        existing
    };
    if let Some(merged) = merge_default_custom(&existing) {
        // Stop Trime so a running Rime cannot keep the luna
        // list in memory; verify_no_wizard relaunches it.
        let _ = adb.shell(&["am", "force-stop", TRIME_PKG], Duration::from_secs(20));
        std::fs::create_dir_all(ime_cache_dir()).map_err(|e| e.to_string())?;
        let host = ime_cache_dir().join("default.custom.yaml");
        std::fs::write(&host, &merged).map_err(|e| e.to_string())?;
        adb_push_retry(adb, rt, &[host.display().to_string()], &guest)?;
        // Force recompile so the new schema list takes effect.
        let _ = adb.shell(
            &["rm", "-rf", &format!("{GUEST_RIME_DIR}/build")],
            Duration::from_secs(30),
        );
    }
    // Belt and braces: when user.yaml does not exist yet,
    // record rime_ice as most-recently-used schema (librime
    // picks initial schema by schema_access_time, else first
    // in list — rime_ice is first either way). Existing
    // user.yaml is user data, never touched.
    let user_yaml = format!("{GUEST_RIME_DIR}/user.yaml");
    if !guest_file_exists(adb, &user_yaml) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let host = ime_cache_dir().join("user.yaml");
        let _ = std::fs::write(
            &host,
            format!("var:\n  schema_access_time:\n    rime_ice: {now}\n"),
        );
        let _ = adb_push_retry(adb, rt, &[host.display().to_string()], &user_yaml);
    }
    // Verify by readback: rime_ice must be enabled.
    // default.custom/user.yaml landed as shell; hand back.
    fix_trime_external_ownership(adb);
    let back = adb
        .shell(&["cat", &guest], Duration::from_secs(20))
        .unwrap_or_default();
    if back.contains("schema: rime_ice") {
        Ok(())
    } else {
        Err("rime_ice not enabled in default.custom.yaml after preset".into())
    }
}

fn enable_trime(adb: &Adb) -> Result<(), String> {
    adb.shell(&["ime", "enable", TRIME_IME_ID], Duration::from_secs(20))?;
    Ok(())
}

fn set_default_ime(adb: &Adb) -> Result<(), String> {
    adb.shell(&["ime", "enable", TRIME_IME_ID], Duration::from_secs(20))?;
    adb.shell(&["ime", "set", TRIME_IME_ID], Duration::from_secs(20))?;
    if default_ime(adb) == TRIME_IME_ID {
        Ok(())
    } else {
        Err(format!("default IME is {}", default_ime(adb)))
    }
}

/// First-boot setup. Idempotent: already installed + deployed +
/// default returns true immediately. Returns true when Trime is
/// the default keyboard afterwards.
pub fn prepare_ime(rt: &Runtime, log: &dyn Fn(String)) -> bool {
    let adb = Adb::new(rt);
    let schema = format!("{GUEST_RIME_DIR}/rime_ice.schema.yaml");
    // A partial deploy (e.g. aborted mid-push) may already
    // contain the schema; only treat as done when the guest
    // tree is plausibly complete (full rime-ice is ~200
    // files), otherwise fall through and redeploy. Failure
    // paths return false, so settings.ime_done stays unset
    // and the next boot retries.
    if trime_installed(&adb)
        && guest_file_exists(&adb, &schema)
        && guest_file_exists(&adb, &format!("{GUEST_RIME_DIR}/default.yaml"))
        && guest_rime_file_count(&adb) >= 100
    {
        // Deployed, but the storage-mode preset may still be
        // missing (builds before the wizard fix set ime_done
        // with Trime still blocking on Step 1). Preset is
        // idempotent and respects a settled external choice.
        // Installed+deployed but user switched away: only set
        // default on the very first setup (caller gates on
        // settings.ime_done / ime_storage_preset_done), so
        // reaching here means setup is still owed.
        let _ = enable_trime(&adb);
        let t = ime_log();
        let run = || -> Result<(), String> {
            // Heal shell-owned external tree from older builds
            // before Trime next writes to it (exit(10) cause).
            fix_trime_external_ownership(&adb);
            preset_trime_app_storage(&adb, rt)?;
            ensure_default_schema(&adb, rt)?;
            set_default_ime(&adb)?;
            verify_or_recover(&adb, rt, log)?;
            remove_google_pinyin(&adb)
        };
        return match run() {
            Ok(()) => {
                log(t.log_ready.clone());
                true
            }
            Err(e) => {
                // Never fail silently: the 2026-12-18 crash
                // produced no ready/fail line at all.
                log(log_fill(&t.log_failed, "error", &e));
                log_trime_crash(&adb, log);
                false
            }
        };
    }
    let t = ime_log();
    let run = || -> Result<(), String> {
        if !trime_installed(&adb) {
            log(t.log_installing.clone());
            let apk = ensure_payload(rt, "trime.apk", TRIME_URL, TRIME_SHA256, Some(TRIME_SIZE))?;
            adb.install_apk(&apk)?;
        }
        // Remove Google Pinyin EARLY and independently: as
        // soon as Trime is installed+enabled (so there is no
        // no-IME gap), before dictionary deploy. Real test
        // 2026-12-18: deploy failed, removal after it was
        // never reached, user still saw Google Pinyin.
        // Failure here does not block deploy; the post-deploy
        // call below retries and surfaces the error.
        let _ = enable_trime(&adb);
        let _ = remove_google_pinyin(&adb);
        // Preset app-specific storage BEFORE ime set, so the
        // first keyboard open is not blocked by Trime's
        // Step 1 wizard (default external-sync, no folder).
        preset_trime_app_storage(&adb, rt)?;
        log(t.log_deploying.clone());
        let zip = ensure_payload(rt, "rime-ice.zip", RIME_ICE_URL, RIME_ICE_SHA256, None)?;
        deploy_rime_ice(&adb, rt, &zip)?;
        ensure_default_schema(&adb, rt)?;
        set_default_ime(&adb)?;
        verify_or_recover(&adb, rt, log)?;
        remove_google_pinyin(&adb)
    };
    match run() {
        Ok(()) => {
            log(t.log_ready.clone());
            true
        }
        Err(e) => {
            log(log_fill(&t.log_failed, "error", &e));
            log_trime_crash(&adb, log);
            false
        }
    }
}

/// Parse the latest Trime release JSON: (version, x86_64 asset
/// url, size, sha256). Fail-closed on missing digest, matching
/// the runtime download policy.
fn parse_trime_release(json: &str) -> Result<(String, String, u64, String), String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let tag = v
        .get("tag_name")
        .and_then(|t| t.as_str())
        .ok_or("no tag_name")?
        .to_string();
    let assets = v.get("assets").and_then(|a| a.as_array()).ok_or("no assets")?;
    for a in assets {
        let name = a.get("name").and_then(|n| n.as_str()).unwrap_or("");
        if name.contains("x86_64") && name.ends_with(".apk") {
            let url = a
                .get("browser_download_url")
                .and_then(|u| u.as_str())
                .ok_or("no url")?
                .to_string();
            let size = a.get("size").and_then(|s| s.as_u64()).unwrap_or(0);
            let sha = a
                .get("digest")
                .and_then(|d| d.as_str())
                .and_then(|d| d.strip_prefix("sha256:"))
                .filter(|d| d.len() == 64 && d.chars().all(|c| c.is_ascii_hexdigit()))
                .ok_or("trime asset missing sha256 digest")?
                .to_string();
            return Ok((tag, url, size, sha));
        }
    }
    Err("no x86_64 trime asset".into())
}

fn fetch_text(url: &str) -> Result<String, String> {
    // Same transport style as support.rs update check.
    let agent = download::agent();
    let mut resp = agent
        .get(url)
        .header("User-Agent", concat!("DroidNest/", env!("CARGO_PKG_VERSION")))
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| e.to_string())?;
    if resp.status().as_u16() != 200 {
        return Err(format!("HTTP {}", resp.status().as_u16()));
    }
    resp.body_mut()
        .with_config()
        .limit(4 * 1024 * 1024)
        .read_to_string()
        .map_err(|e| e.to_string())
}

/// Manual update from Settings: latest Trime + current rime-ice
/// main, both from official GitHub, digest-verified, redeployed.
/// Android must be running (caller checks).
pub fn update_ime(rt: &Runtime, log: &dyn Fn(String)) -> Result<(), String> {
    let t = ime_log();
    log(t.log_updating.clone());
    let adb = Adb::new(rt);
    std::fs::create_dir_all(ime_cache_dir()).map_err(|e| e.to_string())?;

    // Trime: latest release, x86_64 (guest arch).
    let json = fetch_text("https://api.github.com/repos/osfans/trime/releases/latest")?;
    let (tag, url, size, sha) = parse_trime_release(&json)?;
    let apk = ime_cache_dir().join("trime.apk");
    download::download_resumable(&url, &apk, Some(size), Some(&sha), &|_| {})?;
    adb.install_apk(&apk)?;
    log(format!("Trime {tag}"));
    // Same early-removal ordering as first setup.
    let _ = enable_trime(&adb);
    let _ = remove_google_pinyin(&adb);
    // Reinstall keeps data, but a never-preset install still
    // has the wizard; settle the storage mode here too.
    preset_trime_app_storage(&adb, rt)?;

    // rime-ice: current main archive. GitHub archive zips carry
    // no published digest; integrity = https to github.com +
    // archive structure validation in extract_rime_ice.
    let zip = ime_cache_dir().join("rime-ice.zip");
    let _ = std::fs::remove_file(&zip);
    download::download_to(
        "https://github.com/iDvel/rime-ice/archive/refs/heads/main.zip",
        &zip,
        &|_| {},
    )?;
    log(t.log_deploying.clone());
    deploy_rime_ice(&adb, rt, &zip)?;
    ensure_default_schema(&adb, rt)?;
    set_default_ime(&adb)?;
    if let Err(e) = verify_or_recover(&adb, rt, log) {
        log_trime_crash(&adb, log);
        return Err(e);
    }
    remove_google_pinyin(&adb)?;
    log(t.log_updated.clone());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_release_picks_x86_64_with_digest() {
        let json = r#"{"tag_name":"v9.9.9","assets":[
          {"name":"com.osfans.trime-arm64-v8a-release.apk","size":1,
           "browser_download_url":"https://github.com/x/arm.apk",
           "digest":"sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"},
          {"name":"com.osfans.trime-x86_64-release.apk","size":9332292,
           "browser_download_url":"https://github.com/x/x64.apk",
           "digest":"sha256:d3bfbc84a99d77e150e9918ddb9d1a348a730bdbbbea5c0c1ee4375356a6f221"}]}"#;
        let (tag, url, size, sha) = parse_trime_release(json).unwrap();
        assert_eq!(tag, "v9.9.9");
        assert!(url.ends_with("x64.apk"));
        assert_eq!(size, 9332292);
        assert_eq!(sha, TRIME_SHA256);
    }

    #[test]
    fn parse_release_fails_closed_without_digest() {
        let json = r#"{"tag_name":"v1","assets":[
          {"name":"t-x86_64.apk","size":1,
           "browser_download_url":"https://github.com/x.apk"}]}"#;
        assert!(parse_trime_release(json).is_err());
    }

    #[test]
    fn extract_strips_top_folder_and_blocks_slip() {
        let dir = std::env::temp_dir().join("droidnest-ime-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let zip_path = dir.join("in.zip");
        {
            let f = std::fs::File::create(&zip_path).unwrap();
            let mut w = zip::ZipWriter::new(f);
            let opts = zip::write::SimpleFileOptions::default();
            use std::io::Write;
            w.start_file("rime-ice-main/default.yaml", opts).unwrap();
            w.write_all(b"schema_list: []").unwrap();
            w.start_file("rime-ice-main/rime_ice.schema.yaml", opts).unwrap();
            w.write_all(b"schema: {}").unwrap();
            w.start_file("../evil.txt", opts).unwrap();
            w.write_all(b"evil").unwrap();
            w.start_file("rime-ice-main/.github/ISSUE_TEMPLATE/bug_report.yaml", opts)
                .unwrap();
            w.write_all(b"name: bug").unwrap();
            w.start_file("rime-ice-main/.gitignore", opts).unwrap();
            w.write_all(b"build/").unwrap();
            w.start_file("rime-ice-main/cn_dicts/base.dict.yaml", opts).unwrap();
            w.write_all(b"dict").unwrap();
            w.finish().unwrap();
        }
        let (out, count) = extract_rime_ice(&zip_path, &dir).unwrap();
        assert!(out.join("default.yaml").is_file());
        assert!(!dir.join("evil.txt").exists());
        // Dotfiles/dot-dirs excluded: adb push into app storage
        // dies on .github/ (secure_mkdirs EPERM).
        assert!(!out.join(".github").exists());
        assert!(!out.join(".gitignore").exists());
        assert_eq!(count, 3);
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn deploy_zip_and_missing_logic() {
        let dir = std::env::temp_dir().join("droidnest-ime-deploy-test");
        let _ = std::fs::remove_dir_all(&dir);
        let tree = dir.join("tree");
        std::fs::create_dir_all(tree.join("cn_dicts")).unwrap();
        std::fs::create_dir_all(tree.join("others/deep/deeper")).unwrap();
        std::fs::write(tree.join("default.yaml"), b"a").unwrap();
        std::fs::write(tree.join("cn_dicts/base.dict.yaml"), b"b").unwrap();
        std::fs::write(tree.join("others/deep/deeper/x.yaml"), b"c").unwrap();
        let files = collect_rel_files(&tree).unwrap();
        assert_eq!(
            files,
            vec![
                "cn_dicts/base.dict.yaml".to_string(),
                "default.yaml".to_string(),
                "others/deep/deeper/x.yaml".to_string(),
            ]
        );
        let zip_path = dir.join("deploy.zip");
        build_deploy_zip(&tree, &files, &zip_path).unwrap();
        let z = zip::ZipArchive::new(std::fs::File::open(&zip_path).unwrap()).unwrap();
        assert_eq!(z.len(), 3);
        assert!(z.file_names().any(|n| matches!(n, Ok(name) if name == "others/deep/deeper/x.yaml")));
        // Missing = expected minus guest, by exact relative name.
        let guest: std::collections::HashSet<String> =
            ["default.yaml".to_string()].into_iter().collect();
        assert_eq!(
            missing_files(&files, &guest),
            vec![
                "cn_dicts/base.dict.yaml".to_string(),
                "others/deep/deeper/x.yaml".to_string(),
            ]
        );
        assert!(missing_files(&files, &files.iter().cloned().collect()).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn crash_excerpt_trime_scoped_only() {
        // Real 16:41 mix: unrelated FATAL must not pollute,
        // Trime exit(10) + vold fixup lines must be kept.
        let t = "12-18 16:41:11.318  1467  1467 E AndroidRuntime: FATAL EXCEPTION: main\n\
                 12-18 16:41:11.318  1467  1467 E AndroidRuntime: Process: com.google.android.googlequicksearchbox:search, PID: 1467\n\
                 12-18 16:41:12.953   169   193 E vold    : Failed to set project id on /data/media/0/Android/data/com.osfans.trime/\n\
                 12-18 16:41:14.066   545   574 I ActivityManager: Start proc 3937:com.osfans.trime/u0a194 for service\n\
                 12-18 16:41:14.332  3937  4004 I om.osfans.trime: System.exit called, status: 10\n\
                 12-18 16:41:14.349   545  2136 I ActivityManager: Process com.osfans.trime (pid 3937) has died";
        let out = extract_crash_excerpt(t);
        assert!(out.contains("System.exit called, status: 10"), "{out}");
        assert!(out.contains("vold"), "{out}");
        assert!(!out.contains("googlequicksearchbox"), "{out}");
        assert!(!out.contains("FATAL EXCEPTION"), "{out}");
        assert_eq!(extract_crash_excerpt("only\nlines"), "(no Trime crash lines)");
        // Ownership fix targets the real path + ext_data_rw.
        let cmd = ownership_fix_cmd();
        assert!(cmd.contains("chown -R $uid:1077 /data/media/0/Android/data/com.osfans.trime"));
        assert!(cmd.contains("chmod 2770") && cmd.contains("chmod 660"));
    }
    #[test]
    fn trime_prefs_preset_merge_and_choice() {
        // Fresh install: no prefs file / no key = wizard blocks.
        assert!(!storage_choice_done(""));
        assert!(!storage_choice_done(
            "<map><string name=\"general__pid\">123</string></map>"
        ));
        let merged = merge_app_storage_pref("");
        assert_eq!(
            pref_string_value(&merged, TRIME_STORAGE_MODE_KEY).as_deref(),
            Some("APP_STORAGE")
        );
        assert!(storage_choice_done(&merged));
        // Existing entries preserved, mode replaced in place.
        let existing = "<?xml version='1.0' encoding='utf-8' standalone='yes' ?>\n<map>\n    <int name=\"general__pid\" value=\"42\" />\n    <string name=\"profile_data_storage_mode\">EXTERNAL_SYNC</string>\n</map>\n";
        assert!(!storage_choice_done(existing));
        let merged = merge_app_storage_pref(existing);
        assert!(merged.contains("general__pid"));
        assert_eq!(
            pref_string_value(&merged, TRIME_STORAGE_MODE_KEY).as_deref(),
            Some("APP_STORAGE")
        );
        // Settled choices are respected.
        assert!(storage_choice_done(&merged));
        let external = "<map><string name=\"profile_data_storage_mode\">EXTERNAL_SYNC</string><string name=\"profile_external_rime_tree_uri\">content://tree/primary%3Arime</string></map>";
        assert!(storage_choice_done(external));
    }


    #[test]
    fn prefs_dn_exit_corruption_repaired() {
        // Exact 2026-12-18 corruption: exit marker after </map>.
        let corrupt = "<?xml version='1.0' encoding='utf-8' standalone='yes' ?>\n<map>\n    <int name=\"general__pid\" value=\"42\" />\n    <string name=\"profile_data_storage_mode\">APP_STORAGE</string>\n</map>\nDN_EXIT:0\n";
        assert!(!validate_prefs_xml(corrupt));
        // Settled value but corrupt file must NOT be treated done.
        assert!(storage_choice_done(corrupt));
        let repaired = merge_app_storage_pref(corrupt);
        assert!(validate_prefs_xml(&repaired), "{repaired}");
        assert!(!repaired.contains("DN_EXIT"));
        assert!(repaired.contains("general__pid"));
        assert_eq!(
            pref_string_value(&repaired, TRIME_STORAGE_MODE_KEY).as_deref(),
            Some("APP_STORAGE")
        );
        // Marker stripping for su output generally.
        assert_eq!(strip_exit_marker("a\nb\nDN_EXIT:0\n"), "a\nb");
        assert_eq!(strip_exit_marker("plain"), "plain");
        // Unsalvageable input rebuilds a valid minimal map.
        let rebuilt = merge_app_storage_pref("garbage DN_EXIT:0");
        assert!(validate_prefs_xml(&rebuilt));
        // Valid file passes; unbalanced / trailing junk fails.
        assert!(validate_prefs_xml(&rebuilt));
        assert!(!validate_prefs_xml("<map><string name=\"x\">y</map>"));
        assert!(!validate_prefs_xml("<map></map>junk"));
        assert!(!validate_prefs_xml(""));
    }

    #[test]
    fn default_custom_enables_rime_ice() {
        // Absent file: preset rime_ice only.
        let out = merge_default_custom("").unwrap();
        assert!(out.contains("- schema: rime_ice"));
        // Trime luna bootstrap: replaced, rime_ice is default.
        let luna = "patch:\n  schema_list:\n    - schema: luna_pinyin\n    - schema: luna_pinyin_simp";
        let out = merge_default_custom(luna).unwrap();
        assert!(out.contains("- schema: rime_ice"));
        assert!(!out.contains("luna_pinyin"));
        // Already enabled: no change.
        assert!(merge_default_custom(&out).is_none());
        // User-customized: rime_ice inserted first, rest kept.
        let custom = "patch:\n  schema_list:\n    - schema: double_pinyin_flypy\n  menu/page_size: 9\n";
        let out = merge_default_custom(custom).unwrap();
        assert!(out.find("rime_ice").unwrap() < out.find("double_pinyin_flypy").unwrap());
        assert!(out.contains("menu/page_size: 9"));
    }

    #[test]
    fn ui_dump_element_center_and_enabled() {
        let dump = r#"<node index="0" text="Use app-specific storage" resource-id="com.osfans.trime:id/app_specific_storage_option" class="android.widget.RadioButton" package="com.osfans.trime" checkable="true" checked="false" clickable="true" enabled="true" bounds="[42,1260][1038,1330]" /><node index="1" text="NEXT" resource-id="com.osfans.trime:id/next_button" class="android.widget.Button" enabled="false" bounds="[900,1850][1060,1920]" />"#;
        let ((x, y), enabled) =
            ui_element_center(dump, "com.osfans.trime:id/app_specific_storage_option").unwrap();
        assert_eq!((x, y), (540, 1295));
        assert!(enabled);
        let (_, next_enabled) =
            ui_element_center(dump, "com.osfans.trime:id/next_button").unwrap();
        assert!(!next_enabled);
        assert!(ui_element_center(dump, "com.osfans.trime:id/missing").is_none());
    }

    #[test]
    fn exit_marker_and_shell_quote() {
        assert_eq!(parse_exit_marker("junk\nDN_EXIT:0\n"), Some(0));
        assert_eq!(parse_exit_marker("DN_EXIT:127"), Some(127));
        assert_eq!(parse_exit_marker("no marker"), None);
        assert_eq!(shell_quote("/sdcard/a b"), "'/sdcard/a b'");
        assert_eq!(shell_quote("a'b"), "'a'\\''b'");
    }
}
