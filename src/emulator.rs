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

    // Already running (e.g. left over from the Electron build)? Adopt it
    // ONLY if it was launched with the camera we want now. Adopting a
    // leftover emulator after a Lab camera switch silently kept the
    // old camera (virtual scene green blocks) no matter what the
    // settings said — that was Sayyid's bug. config.ini records the
    // camera the running instance was prepared with; on mismatch,
    // kill it and fall through to a fresh spawn (ensure_avd then
    // invalidates the snapshot via the camera fingerprint).
    if adb.device_state() == "device" && adb.boot_completed() {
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
        // the windroid AVD (window title says so). Never adopt
        // it: kill, migrate userdata, respawn as droidnest.
        let legacy_running = launched_avd() != AVD_NAME
            || runtime::legacy_avd_pending(&rt.avd_home);
        if legacy_running {
            log(log_fill(
                &crate::i18n::lab_log().log_lab_applied,
                "what",
                "AVD renamed windroid -> droidnest, restarting Android (data preserved)",
            ));
            adb.emu_kill();
            let deadline = Instant::now() + Duration::from_secs(20);
            while Instant::now() < deadline && adb.device_state() == "device" {
                std::thread::sleep(Duration::from_millis(500));
            }
            procutil::sweep_own_processes(&rt.root, AVD_NAME, &rt.adb_exe);
            adb.kill_server();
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
            adb.emu_kill();
            let deadline = Instant::now() + Duration::from_secs(20);
            while Instant::now() < deadline && adb.device_state() == "device" {
                std::thread::sleep(Duration::from_millis(500));
            }
            procutil::sweep_own_processes(&rt.root, AVD_NAME, &rt.adb_exe);
            adb.kill_server();
        } else {
        log(log_strings().emulator_already);
        if let Some(r) = adb.renderer_info() {
            log(log_fill(&log_strings().actual_render, "render", &r));
        }
        // No child of ours to track; represent adoption with the
        // adb server kill path on stop. A dummy instantly-exiting
        // child is purely a handle.
        let dummy = crate::platform::dummy_child().map_err(|e| e.to_string())?;
        return Ok(RunningEmulator {
            child: dummy,
            gpu: s.gpu.clone(),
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
        match wait_boot(&adb, &mut child, Duration::from_secs(240), log, cancel) {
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
                return Ok(RunningEmulator { child, gpu });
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
    adb: &Adb,
    child: &mut Child,
    timeout: Duration,
    log: &dyn Fn(String),
    cancel: &AtomicBool,
) -> Result<(), String> {
    let start = Instant::now();
    let mut last_state = String::new();
    let mut unauthorized_since: Option<Instant> = None;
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
        if state == "device" && adb.boot_completed() {
            return Ok(());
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

/// Graceful stop: adb emu kill (saves snapshot), wait, then force-kill tree.
pub fn stop(rt: &Runtime, running: &mut RunningEmulator) {
    let adb = Adb::new(rt);
    adb.emu_kill();
    if !procutil::wait_child(&mut running.child, Duration::from_secs(12)) {
        procutil::kill_tree(running.child.id());
        let _ = procutil::wait_child(&mut running.child, Duration::from_secs(5));
    }
    // Sweep anything of ours still standing (qemu child, adb server).
    procutil::sweep_own_processes(&rt.root, AVD_NAME, &rt.adb_exe);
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
