//! Emulator process lifecycle: build args, spawn, wait for boot,
//! GPU fallback, graceful stop. Mirrors the Electron build's emulator.js
//! essentials (see comments for the traps already paid for there).

use crate::adb::Adb;
use crate::i18n::{log_fill, log_strings};
use crate::procutil;
use crate::runtime::{self, Runtime, ADB_SERVER_PORT, AVD_NAME, EMULATOR_PORT};
use crate::settings::{Settings, GPU_MODES};
use std::path::PathBuf;
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Where emulator stdout/stderr land, so an early exit has a diagnosable
/// reason instead of a bare exit status. Truncated on every spawn attempt,
/// so the file always shows the most recent try.
pub fn emulator_log_path() -> PathBuf {
    {
        let dir = crate::settings::data_dir();
        let new = dir.join("emulator.log");
        let old = dir.join("emulator.log");
        if !new.exists() && old.is_file() {
            let _ = std::fs::rename(&old, &new);
        }
        new
    }
}

/// Last few non-empty lines of the emulator log, for error messages.
pub fn emulator_log_tail(max_lines: usize) -> String {
    let Ok(text) = std::fs::read_to_string(emulator_log_path()) else {
        return String::new();
    };
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    let start = lines.len().saturating_sub(max_lines);
    lines[start..].join("\n")
}

/// Camera the last spawned emulator was actually launched with.
/// config.ini only records what we *want*; adopting a leftover
/// process based on it can resurrect the old camera. The marker
/// is written at spawn time, so adoption compares reality.
fn launched_camera_path() -> PathBuf {
    crate::settings::data_dir().join("camera-launched.txt")
}

fn record_launched_camera(back: &str, front: &str) {
    let _ = std::fs::create_dir_all(crate::settings::data_dir());
    let _ = std::fs::write(launched_camera_path(), format!("{back} {front}"));
}

fn launched_avd_path() -> PathBuf {
    crate::settings::data_dir().join("avd-launched.txt")
}

fn record_launched_avd() {
    let _ = std::fs::create_dir_all(crate::settings::data_dir());
    let _ = std::fs::write(launched_avd_path(), AVD_NAME);
}

fn launched_avd() -> String {
    std::fs::read_to_string(launched_avd_path())
        .unwrap_or_default()
        .trim()
        .to_string()
}

fn launched_camera() -> (String, String) {
    let text = std::fs::read_to_string(launched_camera_path()).unwrap_or_default();
    let mut it = text.split_whitespace();
    (
        it.next().unwrap_or_default().to_string(),
        it.next().unwrap_or_default().to_string(),
    )
}

pub struct RunningEmulator {
    pub child: Child,
    pub gpu: String,
    /// Verified emulator pid (spawned child, or adopted leftover).
    pub pid: Option<u32>,
    /// AVD this instance was verified to run.
    pub avd: String,
    /// Adopted leftover: `child` is a dummy handle, so stop must
    /// go through identity re-verification + pid polling, never
    /// blind kill_tree on the dummy.
    pub adopted: bool,
}

/// Who is occupying our emulator port / adb serial?
/// Ok(Some((pid, avd))) = verified ours (exact exe path + argv
/// `-avd <name> -port 5554`, and when adb can see the device the
/// emulator console `emu avd name` agrees). Ok(None) = free.
/// Err = something is there but identity does NOT verify: abort
/// the start, never adopt and never kill it — it may be the
/// user's own Android Studio emulator on the same port.
fn verified_occupant(
    rt: &Runtime,
    adb: &Adb,
) -> Result<Option<(u32, String)>, String> {
    let verified = procutil::verified_emulators(
        &rt.emulator_exe,
        &[AVD_NAME, crate::runtime::LEGACY_AVD_NAME],
        EMULATOR_PORT,
    );
    let state = adb.device_state();
    let emu_name = if state.is_empty() {
        None
    } else {
        adb.emu_avd_name()
    };
    if verified.is_empty() {
        let port_busy = std::net::TcpStream::connect_timeout(
            &std::net::SocketAddr::from(([127, 0, 0, 1], EMULATOR_PORT)),
            Duration::from_millis(300),
        )
        .is_ok();
        if !state.is_empty() || port_busy {
            return Err(format!(
                "port {EMULATOR_PORT} is occupied by an emulator that is not verified as DroidNest (adb state: {}, emu avd name: {}); aborting without killing it — close it yourself if it is yours to close",
                if state.is_empty() { "none" } else { &state },
                emu_name.as_deref().unwrap_or("unknown")
            ));
        }
        return Ok(None);
    }
    if let Some(name) = &emu_name {
        // Console answer must agree with a verified argv identity.
        if let Some((pid, avd)) = verified.iter().find(|(_, avd)| avd == name) {
            return Ok(Some((*pid, avd.clone())));
        }
        return Err(format!(
            "emulator on port {EMULATOR_PORT} reports AVD {name:?} but no verified DroidNest process matches; aborting without killing it"
        ));
    }
    if !state.is_empty() {
        // adb sees a device but the console won't confirm its
        // AVD name: not verified enough to adopt or kill.
        return Err(format!(
            "emulator on port {EMULATOR_PORT} (adb state: {state}) did not confirm its AVD name; aborting without killing it"
        ));
    }
    // Verified argv identity, adb not listing it yet (still
    // booting): caller waits for boot, then re-checks emu name
    // before adopting.
    Ok(verified.into_iter().next())
}

/// Wait for an adopted-but-still-booting verified emulator.
/// Aborts (without killing) if it dies, changes identity, or
/// the user cancels.
fn wait_adopt_boot(
    rt: &Runtime,
    adb: &Adb,
    pid: u32,
    avd: &str,
    cancel: &AtomicBool,
    log: &dyn Fn(String),
) -> Result<(), String> {
    let start = Instant::now();
    let mut last_identity = Instant::now() - Duration::from_secs(60);
    loop {
        if cancel.load(Ordering::SeqCst) {
            return Err(log_strings().start_cancelled);
        }
        if !procutil::pid_alive(pid) {
            return Err("adopted emulator exited while booting".to_string());
        }
        if last_identity.elapsed() >= Duration::from_secs(15) {
            last_identity = Instant::now();
            match procutil::pid_verified_emulator(pid, &rt.emulator_exe, &[avd], EMULATOR_PORT) {
                Some(_) => {}
                None if procutil::pid_alive(pid) => {
                    return Err(format!(
                        "emulator pid {pid} no longer verifies as AVD {avd}; aborting without killing it"
                    ));
                }
                None => return Err("adopted emulator exited while booting".to_string()),
            }
        }
        if adb.device_state() == "device" && adb.boot_completed() {
            return Ok(());
        }
        if start.elapsed() >= Duration::from_secs(240) {
            log("adopted emulator boot timeout".to_string());
            return Err(log_strings().boot_timeout.replace("{state}", "adopted").replace("{path}", &emulator_log_path().display().to_string()));
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}

/// Stop a verified occupant: emu kill, grace-poll the pid, then
/// kill_tree only if the pid still re-verifies as the same AVD.
fn stop_verified(rt: &Runtime, adb: &Adb, pid: u32, avd: &str) {
    if adb.emu_avd_name().as_deref() == Some(avd) {
        adb.emu_kill();
    }
    let deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < deadline && procutil::pid_alive(pid) {
        std::thread::sleep(Duration::from_millis(500));
    }
    if procutil::pid_alive(pid)
        && procutil::pid_verified_emulator(pid, &rt.emulator_exe, &[avd], EMULATOR_PORT).is_some()
    {
        procutil::kill_tree(pid);
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline && procutil::pid_alive(pid) {
            std::thread::sleep(Duration::from_millis(250));
        }
    }
    procutil::sweep_own_processes(&rt.root, AVD_NAME, &rt.adb_exe);
    adb.kill_server();
}

/// Emulator command-line args. Windowed on purpose: without per-app window
/// embedding (TODO), the emulator's own window IS the Android screen.
pub fn build_args(
    s: &Settings,
    gpu: &str,
    wipe: bool,
    has_snapshot: bool,
    rt: Option<&Runtime>,
) -> Vec<String> {
    let (w, h, _dpi) = s.screen();
    let mut args: Vec<String> = vec![
        "-avd".into(),
        AVD_NAME.into(),
        "-port".into(),
        EMULATOR_PORT.to_string(),
        "-no-boot-anim".into(),
        "-no-metrics".into(),
        // A leftover crash report makes the emulator show a consent modal
        // and never boot; disable crash reporting outright.
        "-crash-report-mode".into(),
        "disabled".into(),
        "-gpu".into(),
        gpu.into(),
        "-memory".into(),
        s.memory_mb.to_string(),
        "-cores".into(),
        s.cores.to_string(),
        // QEMU user-mode NAT, no virtual NIC on the Windows side.
        "-netdelay".into(),
        "none".into(),
        "-netspeed".into(),
        "full".into(),
        // -prop persist.sys.locale is ignored by the emulator; this is the
        // official switch that actually changes the system language.
        "-change-locale".into(),
        "zh-CN".into(),
        "-dns-server".into(),
        "223.5.5.5,119.29.29.29".into(),
        "-skin".into(),
        format!("{w}x{h}"),
    ];
    // NOTE: no window-position flag here. Emulator 37.4.2.0 has
    // no such option ("unknown option: -window-position", exit 1,
    // verified on real Windows 2026-12-18; official command-line
    // docs list no window position option either). The window is
    // moved to the saved/clamped spot by the winfix sweep as soon
    // as it appears instead.
    // Snapshot rules (Electron build, learned the hard way):
    // - Only pass -snapshot when one really exists, else qemu waits forever
    //   for memory state that isn't there.
    // - Use -no-snapshot-load (not -no-snapshot) for cold boots: it still
    //   SAVES a snapshot on exit, so the next boot is fast. -no-snapshot
    //   disables saving too and pops "Snapshots have been disabled".
    // Lab: Vulkan driver switch. -feature -Vulkan is the
    // documented kill switch for host Vulkan driver crashes.
    if !s.vulkan {
        args.push("-feature".into());
        args.push("-Vulkan".into());
    }
    // Gamepad passthrough (config.ini hw.gamepad mirrors this).
    if s.gamepad {
        args.push("-feature".into());
        args.push("Gamepad".into());
    }
    // Lab: both audio directions off = no audio device at all.
    if !s.mic_input && !s.audio_output {
        args.push("-no-audio".into());
    }
    // Lab: camera source, explicit so a stale config/snapshot
    // can't resurrect the wrong camera.
    if let Some(rt) = rt {
        let (back, front) = crate::runtime::camera_modes(rt, s);
        args.push("-camera-back".into());
        args.push(back.into());
        args.push("-camera-front".into());
        args.push(front.into());
    }
    // Lab: Magisk root boots the patched ramdisk when ready;
    // switch on but not patched yet boots stock (logged in start).
    if let Some(rt) = rt {
        args.extend(crate::lab::magisk_launch_args(rt, s.magisk));
    }
    if wipe {
        args.push("-no-snapshot-load".into());
        args.push("-wipe-data".into());
    } else if has_snapshot {
        args.push("-snapshot".into());
        args.push(AVD_NAME.into());
    } else {
        args.push("-no-snapshot-load".into());
    }
    args
}

fn emulator_env(rt: &Runtime) -> Vec<(String, String)> {
    let mut env = vec![
        (
            "ANDROID_SDK_ROOT".to_string(),
            rt.root.to_string_lossy().into_owned(),
        ),
        (
            "ANDROID_HOME".to_string(),
            rt.root.to_string_lossy().into_owned(),
        ),
        (
            "ANDROID_AVD_HOME".to_string(),
            rt.avd_home.to_string_lossy().into_owned(),
        ),
        (
            "ANDROID_EMULATOR_HOME".to_string(),
            rt.avd_home.to_string_lossy().into_owned(),
        ),
        (
            "ANDROID_ADB_SERVER_PORT".to_string(),
            ADB_SERVER_PORT.to_string(),
        ),
        ("ANDROID_EMULATOR_USE_SYSTEM_LIBS".to_string(), String::new()),
    ];
    // Auth: the emulator only looks for the host public key under
    // ANDROID_SDK_HOME/.android or ADB_VENDOR_KEYS. Without these the key
    // is never baked into the guest and adb stays unauthorized forever.
    if let Some(key_dir) = runtime::host_key_dir() {
        if key_dir.is_dir() {
            env.push((
                "ADB_VENDOR_KEYS".to_string(),
                key_dir.to_string_lossy().into_owned(),
            ));
        }
        if let Some(home) = key_dir.parent() {
            env.push((
                "ANDROID_SDK_HOME".to_string(),
                home.to_string_lossy().into_owned(),
            ));
        }
    }
    env
}

fn spawn_emulator(
    rt: &Runtime,
    s: &Settings,
    gpu: &str,
    wipe: bool,
    has_snapshot: bool,
) -> Result<Child, String> {
    let args = build_args(s, gpu, wipe, has_snapshot, Some(rt));
    {
        let (back, front) = crate::runtime::camera_modes(rt, s);
        record_launched_camera(back, front);
        record_launched_avd();
        crate::applog::append(&format!(
            "spawn emulator: camera_mode={} -camera-back {back} -camera-front {front} args: {}",
            s.camera_mode,
            args.join(" ")
        ));
    }
    let mut cmd = procutil::hidden_command(&rt.emulator_exe);
    cmd.args(&args)
        .current_dir(
            rt.emulator_exe
                .parent()
                .map(|p| p.to_path_buf())
                .unwrap_or_else(|| PathBuf::from(".")),
        )
        .stdin(Stdio::null());
    // Capture output to the log file; fall back to null if it can't open.
    let log_file = std::fs::create_dir_all(crate::settings::data_dir())
        .ok()
        .and_then(|_| {
            std::fs::OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(true)
                .open(emulator_log_path())
                .ok()
        });
    match log_file {
        Some(f) => {
            if let Ok(f2) = f.try_clone() {
                cmd.stdout(Stdio::from(f)).stderr(Stdio::from(f2));
            } else {
                cmd.stdout(Stdio::from(f)).stderr(Stdio::null());
            }
        }
        None => {
            cmd.stdout(Stdio::null()).stderr(Stdio::null());
        }
    }
    for (k, v) in emulator_env(rt) {
        cmd.env(k, v);
    }
    cmd.spawn()
        .map_err(|e| log_fill(&log_fill(&log_strings().err_failed, "what", "emulator"), "error", &e.to_string()))
}

/// GPU fallback chain: the user's choice first, then the standard order.
pub fn gpu_chain(preferred: &str) -> Vec<String> {
    let mut chain = vec![preferred.to_string()];
    for g in GPU_MODES {
        if g != preferred {
            chain.push(g.to_string());
        }
    }
    chain
}

/// After every boot: keep the soft keyboard available with a
/// physical keyboard attached (show_ime_with_hard_keyboard=1),
/// and undo the removed built-in Trime/Rime IME on installs
/// that had it — restore Google Pinyin (or Gboard/Latin) as
/// default and uninstall Trime. Best-effort background work;
/// fresh installs without Trime only get the keyboard setting.
fn apply_physical_keyboard_setting(rt: &Runtime) {
    let rt = rt.clone();
    std::thread::spawn(move || {
        let adb = Adb::new(&rt);
        let _ = adb.shell(
            &["settings", "put", "secure", "show_ime_with_hard_keyboard", "1"],
            Duration::from_secs(10),
        );
        restore_default_ime(&adb);
    });
}

fn restore_default_ime(adb: &Adb) {
    let shell = |args: &[&str]| adb.shell(args, Duration::from_secs(20)).unwrap_or_default();
    let pkgs = shell(&["pm", "list", "packages"]);
    if !pkgs.lines().any(|l| l.trim() == "package:com.osfans.trime") {
        return;
    }
    // Google Pinyin may have been uninstalled for user 0 or
    // disabled by the old built-in IME setup; bring it back.
    for pkg in [
        "com.android.inputmethod.pinyin",
        "com.google.android.inputmethod.latin",
        "com.android.inputmethod.latin",
    ] {
        let _ = shell(&["pm", "install-existing", pkg]);
        let _ = shell(&["pm", "enable", pkg]);
    }
    let imes = shell(&["ime", "list", "-a", "-s"]);
    let pick = [
        "com.android.inputmethod.pinyin/.PinyinIME",
        "com.google.android.inputmethod.latin/com.android.inputmethod.latin.LatinIME",
        "com.android.inputmethod.latin/.LatinIME",
    ]
    .into_iter()
    .find(|id| imes.lines().any(|l| l.trim() == *id));
    if let Some(id) = pick {
        let _ = shell(&["ime", "enable", id]);
        let _ = shell(&["ime", "set", id]);
    }
    let _ = shell(&["pm", "uninstall", "com.osfans.trime"]);
    crate::applog::append("removed built-in Trime IME, restored default keyboard");
}

/// Start the runtime and wait until Android has booted.
/// `log` receives human-readable progress lines for the UI.
pub fn start(
    rt: &Runtime,
    s: &Settings,
    log: &dyn Fn(String),
    cancel: &AtomicBool,
) -> Result<RunningEmulator, String> {
    if s.magisk && !crate::lab::patched_ramdisk_ready(rt) {
        log(crate::i18n::lab_log().log_magisk_no_ramdisk);
    }
    if !s.play_store && rt.image.play {
        log(crate::i18n::lab_log().log_google_fallback);
    }
    crate::applog::append(&format!("accel: {}", runtime::accel_check(rt)));
    runtime::ensure_host_adb_key(&rt.adb_exe)?;
    let adb = Adb::new(rt);
    // Restart the adb server so it loads the CURRENT host key and
    // key-home env. A server left running from an earlier session
    // (or another tool) keeps presenting whatever key it loaded at
    // its own start; env vars on later client calls are ignored.
    // That mismatch is exactly what pops the manual "Allow USB
    // debugging" dialog in the guest. Killing the server is safe:
    // the next adb call starts a fresh one with our env, and a
    // running emulator reconnects on its own.
    adb.kill_server();

    // Log the effective camera every boot: mode setting, what it
    // resolved to (webcam probe / asset fallback included), so a
    // green-blocks report can be diagnosed from the log alone.
    {
        let (back, front) = runtime::camera_modes(rt, s);
        let note = if s.camera_mode == 1 && back != "webcam0" {
            " (no host webcam found, emulated fallback)"
        } else if s.camera_mode == 0 && back != "virtualscene" {
            " (virtual scene assets missing, emulated fallback)"
        } else {
            ""
        };
        crate::applog::append(&format!(
            "boot camera: camera_mode={} -camera-back {back} -camera-front {front}{note}",
            s.camera_mode
        ));
        log(log_fill(
            &crate::i18n::lab_log().log_lab_applied,
            "what",
            &format!("camera_mode={} -camera-back {back} -camera-front {front}{note}", s.camera_mode),
        ));
    }

    // Already running (e.g. left over from the Electron build)?
    // Adopt ONLY a verified occupant: exact exe + argv -avd/-port
    // identity and a matching `emu avd name` console answer. An
    // unverified occupant aborts the start untouched (it may be
    // the user's own emulator). A verified one is adopted only
    // if it was launched with the camera we want now; adopting a
    // leftover after a Lab camera switch silently kept the old
    // camera — that was Sayyid's bug. On camera/legacy mismatch
    // the verified process is stopped and we respawn fresh.
    if let Some((occ_pid, occ_avd)) = verified_occupant(rt, &adb)? {
        if !(adb.device_state() == "device" && adb.boot_completed()) {
            wait_adopt_boot(rt, &adb, occ_pid, &occ_avd, cancel, log)?;
        }
        // Console must confirm identity before adopt OR kill.
        if adb.emu_avd_name().as_deref() != Some(occ_avd.as_str()) {
            return Err(format!(
                "emulator on port {EMULATOR_PORT} did not confirm AVD {occ_avd:?}; aborting without killing it"
            ));
        }
        let (want_back, want_front) = runtime::camera_modes(rt, s);
        let cfg = std::fs::read_to_string(rt.avd_dir().join("config.ini"))
            .unwrap_or_default();
        let cfg_val = |key: &str| {
            cfg.lines()
                .filter_map(|l| l.split_once('='))
                .find(|(k, _)| k.trim() == key)
                .map(|(_, v)| v.trim().to_string())
                .unwrap_or_default()
        };
        let (launched_back, launched_front) = launched_camera();
        // A leftover emulator from before the rename still runs
        // the windroid AVD. Never adopt it: stop the verified
        // process, migrate userdata, respawn as droidnest.
        let _ = launched_avd();
        if occ_avd != AVD_NAME {
            log(log_fill(
                &crate::i18n::lab_log().log_lab_applied,
                "what",
                "AVD renamed windroid -> droidnest, restarting Android (data preserved)",
            ));
            stop_verified(rt, &adb, occ_pid, &occ_avd);
        } else if !runtime::keyboard_config_ok(&cfg) {
            // Adopting never rewrites config.ini, so a leftover
            // launched without the host keyboard (older build /
            // by hand) would keep laptop typing dead all
            // session. Restart once; ensure_avd writes the
            // pinned keyboard lines before the fresh spawn.
            log(log_fill(
                &crate::i18n::lab_log().log_lab_applied,
                "what",
                "physical keyboard off in the running emulator's config, restarting Android (data preserved)",
            ));
            stop_verified(rt, &adb, occ_pid, &occ_avd);
        } else if cfg_val("hw.camera.back") != want_back
            || cfg_val("hw.camera.front") != want_front
            || launched_back != want_back
            || launched_front != want_front
        {
            log(log_fill(
                &crate::i18n::lab_log().log_lab_applied,
                "what",
                &format!(
                    "camera changed ({} -> {want_back}), restarting Android",
                    cfg_val("hw.camera.back")
                ),
            ));
            stop_verified(rt, &adb, occ_pid, &occ_avd);
        } else {
            log(log_strings().emulator_already);
            if let Some(r) = adb.renderer_info() {
                log(log_fill(&log_strings().actual_render, "render", &r));
            }
            // No child of ours to track; stop() goes through the
            // verified pid. A dummy instantly-exiting child is
            // purely a handle.
            let dummy = crate::platform::dummy_child().map_err(|e| e.to_string())?;
            apply_physical_keyboard_setting(rt);
            return Ok(RunningEmulator {
                child: dummy,
                gpu: s.gpu.clone(),
                pid: Some(occ_pid),
                avd: occ_avd,
                adopted: true,
            });
        }
    }

    let chain = gpu_chain(&s.gpu);
    let chain_len = chain.len();
    let mut last_err = String::new();
    let mut attempt = 0usize;
    let mut auth_retried = false;
    while attempt < chain_len {
        let gpu = chain[attempt].clone();
        if cancel.load(Ordering::SeqCst) {
            return Err(log_strings().start_cancelled);
        }
        let prepared = runtime::ensure_avd(rt, s, &gpu)?;
        let wipe = prepared.wipe_pending;
        {
            let l = log_strings();
            let wipe = if wipe { l.wipe_suffix.as_str() } else { "" };
            log(log_fill(
                &log_fill(&l.starting_emulator, "gpu", &gpu),
                "wipe",
                wipe,
            ));
        }
        log(format!(
            "emulator args: {}",
            build_args(s, &gpu, wipe, prepared.has_snapshot, Some(rt)).join(" ")
        ));
        let mut child = spawn_emulator(rt, s, &gpu, wipe, prepared.has_snapshot)?;
        match wait_boot(rt, &adb, &mut child, Duration::from_secs(240), log, cancel) {
            Ok(()) => {
                // -gpu host can silently fall back to SwiftShader/
                // lavapipe (host Vulkan/GL probing failure, snapshot
                // saved under software rendering, ...). The process
                // boots fine, so exit-code-based fallback never fires
                // and the user just feels lag. Check the actual
                // renderer and, if a hardware mode landed on software,
                // move down the chain instead of accepting it.
                if let Some(line) = emulator_log_tail(60)
                    .lines()
                    .find(|l| l.contains("emuglConfig_init"))
                {
                    log(line.trim().to_string());
                }
                let renderer = adb.renderer_info();
                match &renderer {
                    Some(r) => log(log_fill(&log_strings().actual_render, "render", &r)),
                    None => log(log_strings().render_unknown),
                }
                let software_fallback = crate::adb::is_hardware_gpu_mode(&gpu)
                    && renderer.as_deref().map(crate::adb::classify_renderer)
                        == Some(crate::adb::RendererKind::Software);
                if software_fallback
                    && attempt + 1 < chain_len
                    && !cancel.load(Ordering::SeqCst)
                {
                    log(log_fill(&log_strings().software_retry, "gpu", &gpu));
                    procutil::kill_tree(child.id());
                    let _ = procutil::wait_child(&mut child, Duration::from_secs(10));
                    adb.kill_server();
                    attempt += 1;
                    continue;
                }
                if software_fallback {
                    log(log_strings().software_warning);
                }
                log(log_fill(&log_strings().android_ready, "gpu", &gpu));
                apply_physical_keyboard_setting(rt);
                let pid = child.id();
                return Ok(RunningEmulator {
                    child,
                    gpu,
                    pid: Some(pid),
                    avd: AVD_NAME.to_string(),
                    adopted: false,
                });
            }
            Err(e) => {
                // Capture the auth state before killing anything:
                // unauthorized/offline after a snapshot restore is
                // the poisoned-snapshot disease — the snapshot
                // restored adbd's old unauthorized state and the
                // host key was never re-baked (baking only happens
                // on cold boot). Self-heal once: invalidate the
                // snapshot and cold-boot the same GPU mode, which
                // bakes the current key. No data wipe, no manual
                // tap. A cold boot that still ends unauthorized
                // surfaces the error (dialog visible as last resort).
                let state = adb.device_state();
                let auth_blocked = state == "unauthorized" || state == "offline";
                last_err = e;
                log(log_fill(&log_fill(&log_strings().gpu_failed, "gpu", &gpu), "error", &last_err));
                // Make sure this attempt is fully dead before the next one,
                // or the AVD lock blocks the retry.
                procutil::kill_tree(child.id());
                let _ = procutil::wait_child(&mut child, Duration::from_secs(10));
                adb.kill_server();
                if cancel.load(Ordering::SeqCst) {
                    // User closed the window mid-boot; don't burn minutes
                    // retrying other GPU backends.
                    break;
                }
                if auth_blocked && prepared.has_snapshot && !auth_retried {
                    auth_retried = true;
                    log(log_strings().adb_unauthorized);
                    let snap = rt.avd_dir().join("snapshots");
                    let _ = std::fs::remove_dir_all(&snap);
                    continue; // same attempt index, now cold boot
                }
                if auth_blocked {
                    // Auth disease is not a GPU problem; retrying other
                    // backends just burns minutes. Surface it directly.
                    break;
                }
                attempt += 1;
            }
        }
    }
    Err(log_fill(&log_strings().emulator_failed, "error", &last_err))
}

fn wait_boot(
    rt: &Runtime,
    adb: &Adb,
    child: &mut Child,
    timeout: Duration,
    log: &dyn Fn(String),
    cancel: &AtomicBool,
) -> Result<(), String> {
    let start = Instant::now();
    let mut last_state = String::new();
    let mut unauthorized_since: Option<Instant> = None;
    let mut last_identity = Instant::now() - Duration::from_secs(60);
    loop {
        if cancel.load(Ordering::SeqCst) {
            return Err(log_strings().start_cancelled);
        }
        if let Ok(Some(status)) = child.try_wait() {
            let tail = emulator_log_tail(6);
            let l = log_strings();
            let mut msg = log_fill(&l.emulator_exited, "status", &status.to_string());
            if !tail.is_empty() {
                msg.push_str(&log_fill(&l.log_tail, "tail", &tail));
            }
            return Err(msg);
        }
        let state = adb.device_state();
        if state != last_state && !state.is_empty() {
            log(log_fill(&log_strings().adb_state, "state", &state));
            last_state = state.clone();
        }
        // Identity, not just "a device booted": the console must
        // report our AVD, and our child must still be alive (the
        // try_wait above) with no argv-identity conflict. A
        // foreign emulator that grabbed the port while our child
        // died must never be presented as DroidNest ready.
        if last_identity.elapsed() >= Duration::from_secs(10) {
            last_identity = Instant::now();
            if let Some(proc) = procutil::list_processes()
                .iter()
                .find(|p| p.pid == child.id())
            {
                let name = proc.name.rsplit(['/', '\\']).next().unwrap_or("");
                if name.starts_with("emulator")
                    && procutil::emulator_identity(
                        proc,
                        &rt.emulator_exe,
                        &[AVD_NAME],
                        EMULATOR_PORT,
                    )
                    .is_none()
                {
                    return Err(format!(
                        "spawned emulator pid {} failed identity verification (exe/argv mismatch)",
                        child.id()
                    ));
                }
            }
        }
        if state == "device" && adb.boot_completed() {
            match adb.emu_avd_name().as_deref() {
                Some(AVD_NAME) => {
                    // Final liveness check before declaring ready.
                    if let Ok(Some(status)) = child.try_wait() {
                        return Err(format!(
                            "emulator exited ({status}) as boot completed"
                        ));
                    }
                    return Ok(());
                }
                Some(other) => {
                    return Err(format!(
                        "port {EMULATOR_PORT} answered as AVD {other:?}, not {AVD_NAME:?}; refusing to adopt it"
                    ));
                }
                None => {} // console lagging; keep waiting
            }
        }
        // Persistent unauthorized = the guest is waiting on a
        // manual "Allow USB debugging" tap that must never be
        // needed. Don't burn the full timeout: bail after 30s so
        // the caller can self-heal (invalidate snapshot, cold
        // boot, key re-baked) instead.
        if state == "unauthorized" {
            let since = *unauthorized_since.get_or_insert_with(Instant::now);
            if since.elapsed() >= Duration::from_secs(30) {
                return Err(log_strings().adb_unauthorized);
            }
        } else {
            unauthorized_since = None;
        }
        if start.elapsed() >= timeout {
            let l = log_strings();
            return Err(match state.as_str() {
                "unauthorized" => l.adb_unauthorized,
                "offline" => l.adb_offline,
                _ => log_fill(
                    &log_fill(
                        &l.boot_timeout,
                        "state",
                        if state.is_empty() { &l.no_device } else { &state },
                    ),
                    "path",
                    &emulator_log_path().display().to_string(),
                ),
            });
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}

/// Graceful stop: only ever emu-kill / kill a verified emulator.
/// Spawned child: direct child of ours, but emu kill still needs
/// the console to confirm our AVD (a foreign emulator may have
/// taken the serial after our child died). Adopted: re-verify
/// pid identity, grace-poll the pid, kill_tree only if it still
/// re-verifies. Unverified occupant: left completely alone
/// (the exact-token sweep still only touches verified own
/// qemu / adb fork-server-on-5044 processes).
pub fn stop(rt: &Runtime, running: &mut RunningEmulator) {
    let adb = Adb::new(rt);
    let avd = running.avd.clone();
    let emu_name = adb.emu_avd_name();
    let emu_confirms = emu_name.as_deref() == Some(avd.as_str());
    let child_alive = matches!(running.child.try_wait(), Ok(None));
    let verified_pid = running.pid.filter(|pid| {
        procutil::pid_verified_emulator(*pid, &rt.emulator_exe, &[&avd], EMULATOR_PORT)
            .is_some()
    });
    let may_emu_kill = emu_confirms
        && (verified_pid.is_some()
            || (!running.adopted && child_alive)
            || running.pid.map(procutil::pid_alive).unwrap_or(false));
    if may_emu_kill {
        adb.emu_kill();
    }
    if !running.adopted {
        // Our own spawned child: grace, then kill its tree.
        if !procutil::wait_child(&mut running.child, Duration::from_secs(12)) {
            procutil::kill_tree(running.child.id());
            let _ = procutil::wait_child(&mut running.child, Duration::from_secs(5));
        }
    } else if let Some(pid) = verified_pid {
        let deadline = Instant::now() + Duration::from_secs(12);
        while Instant::now() < deadline && procutil::pid_alive(pid) {
            std::thread::sleep(Duration::from_millis(250));
        }
        if procutil::pid_alive(pid)
            && procutil::pid_verified_emulator(pid, &rt.emulator_exe, &[&avd], EMULATOR_PORT)
                .is_some()
        {
            procutil::kill_tree(pid);
            let deadline = Instant::now() + Duration::from_secs(5);
            while Instant::now() < deadline && procutil::pid_alive(pid) {
                std::thread::sleep(Duration::from_millis(250));
            }
        }
    }
    // Sweep anything verified-ours still standing (qemu child,
    // adb fork-server on 5044). Exact-token matching only.
    procutil::sweep_own_processes(&rt.root, AVD_NAME, &rt.adb_exe);
    if may_emu_kill || !running.adopted {
        adb.kill_server();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn args_snapshot_rules() {
        let s = Settings::default();
        let cold = build_args(&s, "host", false, false, None);
        assert!(cold.contains(&"-no-snapshot-load".to_string()));
        assert!(!cold.contains(&"-snapshot".to_string()));
        assert!(!cold.contains(&"-no-snapshot".to_string()));

        let warm = build_args(&s, "host", false, true, None);
        assert!(warm.contains(&"-snapshot".to_string()));

        let wipe = build_args(&s, "software", true, true, None);
        assert!(wipe.contains(&"-wipe-data".to_string()));
        assert!(wipe.contains(&"-no-snapshot-load".to_string()));
    }

    #[test]
    fn args_essentials() {
        let s = Settings::default();
        let args = build_args(&s, "host", false, false, None);
        for needle in ["-avd", "droidnest", "-no-boot-anim", "-gpu", "host", "-skin", "1080x1920"] {
            assert!(args.iter().any(|a| a == needle), "missing {needle}");
        }
    }

    #[test]
    fn args_have_no_unsupported_window_flag() {
        // Regression: emulator 37.4.2.0 rejects -window-position
        // (and has no -window-pos) with exit 1, killing every GPU
        // fallback. Window placement is the winfix sweep's job.
        let mut s = Settings::default();
        s.emu_window_x = Some(100);
        s.emu_window_y = Some(100);
        for gpu in ["host", "angle_indirect", "swangle", "software"] {
            let args = build_args(&s, gpu, false, false, None);
            assert!(
                !args.iter().any(|a| a.starts_with("-window")),
                "unsupported window flag in args for {gpu}: {args:?}"
            );
        }
    }

    #[test]
    fn args_lab_switches() {
        let mut s = Settings::default();
        let on = build_args(&s, "host", false, false, None);
        assert!(!on.contains(&"-Vulkan".to_string()));
        assert!(!on.contains(&"-no-audio".to_string()));
        s.vulkan = false;
        s.mic_input = false;
        s.audio_output = false;
        let off = build_args(&s, "host", false, false, None);
        assert!(off.windows(2).any(|w| w == ["-feature", "-Vulkan"]));
        assert!(off.contains(&"-no-audio".to_string()));
    }

    #[test]
    fn gpu_chain_starts_with_preferred() {
        assert_eq!(gpu_chain("swangle")[0], "swangle");
        assert_eq!(gpu_chain("host"), vec!["host", "angle_indirect", "swangle", "software"]);
    }
}
