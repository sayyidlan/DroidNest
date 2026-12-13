//! Process helpers: spawn without flashing console windows, kill trees,
//! and the exit sweep that only ever kills *our own* VM processes
//! (mirrors the Electron build's exit-cleanup.js rules).

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};

/// A Command that never flashes a black console box on Windows.
pub fn hidden_command(program: &Path) -> Command {
    let mut cmd = Command::new(program); #[allow(unused_mut)]
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(unix)]
    {
        // Own process group (pgid == pid) for everything we spawn,
        // so kill_tree can signal the whole tree (emulator -> qemu)
        // by group without ever touching our own group.
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    cmd
}

pub fn run_capture(cmd: &mut Command) -> std::io::Result<Output> {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
}

pub fn output_text(out: &Output) -> String {
    let mut s = String::from_utf8_lossy(&out.stdout).into_owned();
    let err = String::from_utf8_lossy(&out.stderr);
    if !err.trim().is_empty() {
        if !s.trim().is_empty() {
            s.push('\n');
        }
        s.push_str(&err);
    }
    s.trim().to_string()
}

/// Kill a whole process tree, no leftovers.
/// Windows: taskkill /PID <pid> /T /F.
/// Unix: SIGKILL the process group when the pid leads one, else
/// SIGKILL the pid and its descendants (found via list_processes
/// parent links are not available everywhere, so group + pid is
/// the honest best; emulator/qemu are direct children we spawned
/// or adopted leftovers with no other children that matter).
/// Pids we may ever signal: never 0/1 (init / broadcast), never
/// ourselves, never anything that would wrap when cast to i32
/// (a wrapped negative pid means "process group" to kill(2)).
pub fn killable_pid(pid: u32) -> bool {
    pid > 1 && pid <= i32::MAX as u32 && pid != std::process::id()
}

pub fn kill_tree(pid: u32) {
    if !killable_pid(pid) {
        return;
    }
    #[cfg(windows)]
    {
        let mut cmd = hidden_command(Path::new("taskkill"));
        cmd.args(["/PID", &pid.to_string(), "/T", "/F"]);
        let _ = run_capture(&mut cmd);
    }
    #[cfg(unix)]
    {
        extern "C" {
            fn kill(pid: i32, sig: i32) -> i32;
            fn getpgid(pid: i32) -> i32;
        }
        const SIGKILL: i32 = 9;
        unsafe {
            // Negative pid = process group, only when this pid is
            // its own group leader (never kill our own group).
            let pgid = getpgid(pid as i32);
            if pgid > 1 && pgid == pid as i32 && pgid != getpgid(0) {
                kill(-(pid as i32), SIGKILL);
            }
            kill(pid as i32, SIGKILL);
        }
    }
}

#[derive(Debug, Clone)]
pub struct ProcInfo {
    pub pid: u32,
    pub name: String,
    pub path: String,
    pub cmd: String,
}

fn norm(p: &str) -> String {
    // Unify separators so the same matcher works on every OS.
    p.replace('\\', "/").to_lowercase()
}

/// Process image base name without directory or .exe suffix.
fn base_name(name: &str) -> String {
    let n = norm(name);
    let base = n.rsplit('/').next().unwrap_or("").to_string();
    base.strip_suffix(".exe").map(|s| s.to_string()).unwrap_or(base)
}

/// Split a command line into exact tokens, honoring double quotes
/// (Windows CIM CommandLine quotes paths with spaces). Matching is
/// always whole-token: substring matching let `-avd droidnest2`,
/// a path merely containing our runtime dir, or an adb server on
/// another port count as "ours" and get killed.
pub fn cmd_tokens(cmd: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    for c in cmd.chars() {
        match c {
            '"' => quoted = !quoted,
            c if c.is_whitespace() && !quoted => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Exact `-flag value` (or `-flag=value`) pair in argv tokens.
pub fn arg_value<'a>(tokens: &'a [String], flag: &str) -> Option<&'a str> {
    for w in tokens.windows(2) {
        if w[0] == flag {
            return Some(&w[1]);
        }
    }
    let prefix = format!("{flag}=");
    tokens
        .iter()
        .find_map(|t| t.strip_prefix(&prefix))
}

/// Path equality: separators unified; case folded only on Windows.
fn path_eq(a: &str, b: &str) -> bool {
    let (a, b) = (a.replace('\\', "/"), b.replace('\\', "/"));
    let (a, b) = (a.trim_end_matches('/'), b.trim_end_matches('/'));
    if cfg!(windows) {
        a.eq_ignore_ascii_case(b)
    } else {
        a == b
    }
}

fn path_under(path: &str, dir: &str) -> bool {
    let p = path.replace('\\', "/");
    let d = dir.replace('\\', "/");
    let d = d.trim_end_matches('/');
    if d.is_empty() || p.is_empty() {
        return false;
    }
    if cfg!(windows) {
        let (p, d) = (p.to_lowercase(), d.to_lowercase());
        p == d || p.starts_with(&format!("{d}/"))
    } else {
        p == d || p.starts_with(&format!("{d}/"))
    }
}

/// Verified emulator identity: exe path is exactly our bundled
/// emulator (image path or argv[0]), argv carries exact
/// `-avd <one of avd_names>` and exact `-port <port>`. Returns
/// the AVD name it runs. Anything less is not ours to adopt/kill.
pub fn emulator_identity(
    proc: &ProcInfo,
    emulator_exe: &Path,
    avd_names: &[&str],
    port: u16,
) -> Option<String> {
    if base_name(&proc.name) != "emulator" || !killable_pid(proc.pid) {
        return None;
    }
    let tokens = cmd_tokens(&proc.cmd);
    let exe = emulator_exe.to_string_lossy();
    let exe_ok = path_eq(&proc.path, &exe)
        || tokens.first().map(|t| path_eq(t, &exe)).unwrap_or(false);
    if !exe_ok {
        return None;
    }
    let avd = arg_value(&tokens, "-avd")?;
    if !avd_names.iter().any(|a| *a == avd) {
        return None;
    }
    if arg_value(&tokens, "-port") != Some(port.to_string().as_str()) {
        return None;
    }
    Some(avd.to_string())
}

/// All currently running processes with verified emulator identity.
pub fn verified_emulators(
    emulator_exe: &Path,
    avd_names: &[&str],
    port: u16,
) -> Vec<(u32, String)> {
    list_processes()
        .iter()
        .filter_map(|p| {
            emulator_identity(p, emulator_exe, avd_names, port).map(|avd| (p.pid, avd))
        })
        .collect()
}

/// Re-verify one pid right before signalling it (pids get reused).
pub fn pid_verified_emulator(
    pid: u32,
    emulator_exe: &Path,
    avd_names: &[&str],
    port: u16,
) -> Option<String> {
    if !killable_pid(pid) {
        return None;
    }
    list_processes()
        .iter()
        .find(|p| p.pid == pid)
        .and_then(|p| emulator_identity(p, emulator_exe, avd_names, port))
}

pub fn pid_alive(pid: u32) -> bool {
    if !killable_pid(pid) {
        return false;
    }
    #[cfg(unix)]
    unsafe {
        extern "C" {
            fn kill(pid: i32, sig: i32) -> i32;
        }
        if kill(pid as i32, 0) == 0 {
            return true;
        }
        // EPERM: exists but not ours to signal.
        std::io::Error::last_os_error().raw_os_error() == Some(1)
    }
    #[cfg(windows)]
    unsafe {
        extern "system" {
            fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
            fn CloseHandle(handle: isize) -> i32;
        }
        const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h == 0 {
            false
        } else {
            CloseHandle(h);
            true
        }
    }
}

/// Is this process one of *our* VM processes, by exact tokens?
/// - adb: exe is exactly our bundled adb AND argv is the dedicated
///   fork-server on port 5044 (never a client, never another
///   tool's server that happens to share the binary).
/// - emulator: verified identity (exact exe + -avd + -port 5554).
/// - qemu: exe under our runtime's emulator/qemu dir AND an exact
///   `<avd>.avd` path component (or -name/-avd pair) in argv.
/// Anything we can't attribute exactly is left alone.
pub fn is_own_vm_process(
    proc: &ProcInfo,
    runtime_dir: &Path,
    avd_name: &str,
    adb_exe: &Path,
) -> bool {
    if !killable_pid(proc.pid) {
        return false;
    }
    let name = base_name(&proc.name);
    let tokens = cmd_tokens(&proc.cmd);
    let legacy = crate::runtime::LEGACY_AVD_NAME;
    if name == "adb" {
        let exe_ok = path_eq(&proc.path, &adb_exe.to_string_lossy())
            || tokens
                .first()
                .map(|t| path_eq(t, &adb_exe.to_string_lossy()))
                .unwrap_or(false);
        if !exe_ok {
            return false;
        }
        let fork_server = tokens.iter().any(|t| t == "fork-server");
        let port_5044 = tokens.iter().any(|t| t == "5044" || t == "tcp:5044")
            || arg_value(&tokens, "-P") == Some("5044");
        return fork_server && port_5044;
    }
    if name == "emulator" {
        return ["emulator.exe", "emulator"].iter().any(|name| {
            let exe = runtime_dir.join("emulator").join(name);
            emulator_identity(
                proc,
                &exe,
                &[avd_name, legacy],
                crate::runtime::EMULATOR_PORT,
            )
            .is_some()
        });
    }
    if name.starts_with("qemu-system") {
        let qemu_dir = runtime_dir.join("emulator").join("qemu");
        let exe_ok = path_under(&proc.path, &qemu_dir.to_string_lossy())
            || tokens
                .first()
                .map(|t| path_under(t, &qemu_dir.to_string_lossy()))
                .unwrap_or(false);
        if !exe_ok {
            return false;
        }
        let avd_component = |t: &String| {
            t.replace('\\', "/")
                .split('/')
                .any(|c| c == format!("{avd_name}.avd") || c == format!("{legacy}.avd"))
        };
        return tokens.iter().any(avd_component)
            || matches!(arg_value(&tokens, "-name"), Some(v) if v == avd_name || v == legacy)
            || matches!(arg_value(&tokens, "-avd"), Some(v) if v == avd_name || v == legacy);
    }
    false
}

/// List candidate VM processes (adb / emulator / qemu) with exe
/// paths and command lines.
/// Windows: PowerShell CIM. Linux: /proc. macOS: `ps`.
pub fn list_processes() -> Vec<ProcInfo> {
    #[cfg(unix)]
    {
        return list_processes_unix();
    }
    #[cfg(windows)]
    list_processes_windows()
}

#[cfg(windows)]
fn list_processes_windows() -> Vec<ProcInfo> {
    let script = "$ProgressPreference='SilentlyContinue'; Get-CimInstance Win32_Process | \
        Where-Object { $_.Name -match '^(qemu-system.*|emulator|adb)\\.exe$' } | \
        Select-Object ProcessId,Name,ExecutablePath,CommandLine | ConvertTo-Json -Compress";
    let mut cmd = hidden_command(Path::new("powershell"));
    cmd.args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", script]);
    let Ok(out) = run_capture(&mut cmd) else {
        return Vec::new();
    };
    parse_cim_processes(&String::from_utf8_lossy(&out.stdout))
}


#[cfg(unix)]
fn list_processes_unix() -> Vec<ProcInfo> {
    let mut out = Vec::new();
    #[cfg(target_os = "linux")]
    {
        // /proc/<pid>/exe symlink + cmdline (NUL-separated).
        if let Ok(entries) = std::fs::read_dir("/proc") {
            for e in entries.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                let Ok(pid) = name.parse::<u32>() else { continue };
                let base = e.path();
                let exe = std::fs::read_link(base.join("exe"))
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let proc_name = base_name(&exe);
                if !(proc_name == "adb"
                    || proc_name == "emulator"
                    || proc_name.starts_with("qemu-system"))
                {
                    continue;
                }
                let cmd = std::fs::read(base.join("cmdline"))
                    .map(|b| {
                        String::from_utf8_lossy(&b)
                            .replace('\0', " ")
                            .trim()
                            .to_string()
                    })
                    .unwrap_or_default();
                out.push(ProcInfo {
                    pid,
                    name: proc_name,
                    path: exe,
                    cmd,
                });
            }
        }
        return out;
    }
    #[cfg(not(target_os = "linux"))]
    {
        // macOS: ps gives pid + full command; exe path is the
        // first token when absolute (emulator/qemu/adb all are
        // when launched by path, which is how we launch them).
        let mut cmd = hidden_command(Path::new("ps"));
        cmd.args(["-axo", "pid=,command="]);
        if let Ok(o) = run_capture(&mut cmd) {
            for line in String::from_utf8_lossy(&o.stdout).lines() {
                let line = line.trim();
                let Some((pid_s, rest)) = line.split_once(char::is_whitespace) else {
                    continue;
                };
                let Ok(pid) = pid_s.trim().parse::<u32>() else { continue };
                let rest = rest.trim();
                let exe = rest.split_whitespace().next().unwrap_or("").to_string();
                let proc_name = base_name(&exe);
                if proc_name == "adb"
                    || proc_name == "emulator"
                    || proc_name.starts_with("qemu-system")
                {
                    out.push(ProcInfo {
                        pid,
                        name: proc_name,
                        path: exe,
                        cmd: rest.to_string(),
                    });
                }
            }
        }
        out
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
pub fn parse_cim_processes(text: &str) -> Vec<ProcInfo> {
    let text = text.trim();
    if text.is_empty() {
        return Vec::new();
    }
    let Ok(v) = serde_json::from_str::<serde_json::Value>(text) else {
        return Vec::new();
    };
    let arr: Vec<serde_json::Value> = match v {
        serde_json::Value::Array(a) => a,
        other => vec![other],
    };
    arr.iter()
        .filter_map(|p| {
            let pid = p.get("ProcessId")?.as_u64()? as u32;
            let name = p.get("Name")?.as_str()?.to_string();
            if pid == 0 || name.is_empty() {
                return None;
            }
            Some(ProcInfo {
                pid,
                name,
                path: p
                    .get("ExecutablePath")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string(),
                cmd: p
                    .get("CommandLine")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string(),
            })
        })
        .collect()
}

/// Final sweep on exit: kill any of our VM processes still standing.
pub fn sweep_own_processes(runtime_dir: &Path, avd_name: &str, adb_exe: &Path) -> Vec<u32> {
    let mut killed = Vec::new();
    for proc in list_processes() {
        if proc.pid == std::process::id() {
            continue;
        }
        if is_own_vm_process(&proc, runtime_dir, avd_name, adb_exe) {
            kill_tree(proc.pid);
            killed.push(proc.pid);
        }
    }
    killed
}

/// Single-instance guard: hold for the process lifetime.
/// Unix: flock(LOCK_EX|LOCK_NB) on a lock file (released by the
/// OS on exit/crash, so no stale-lock cleanup). Windows: named
/// mutex via kernel32 directly (no extra crate); the lock-file
/// path is unused there. None = another instance is running.
pub struct SingleInstanceLock {
    #[cfg(unix)]
    _file: std::fs::File,
    #[cfg(windows)]
    handle: isize,
}

#[cfg(windows)]
impl Drop for SingleInstanceLock {
    fn drop(&mut self) {
        if self.handle != 0 {
            unsafe {
                extern "system" {
                    fn CloseHandle(handle: isize) -> i32;
                }
                CloseHandle(self.handle);
            }
        }
    }
}

pub fn acquire_single_instance(lock_path: &Path) -> Option<SingleInstanceLock> {
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::io::AsRawFd;
        if let Some(parent) = lock_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .open(lock_path)
            .ok()?;
        extern "C" {
            fn flock(fd: i32, operation: i32) -> i32;
        }
        const LOCK_EX: i32 = 2;
        const LOCK_NB: i32 = 4;
        if unsafe { flock(file.as_raw_fd(), LOCK_EX | LOCK_NB) } != 0 {
            let errno = std::io::Error::last_os_error().raw_os_error();
            // EWOULDBLOCK (11 Linux / 35 macOS): another instance.
            if errno == Some(11) || errno == Some(35) {
                return None;
            }
            // Other flock errors: fail open rather than brick the
            // app on an exotic filesystem.
        }
        let _ = file.set_len(0);
        let _ = writeln!(file, "{}", std::process::id());
        Some(SingleInstanceLock { _file: file })
    }
    #[cfg(windows)]
    {
        let _ = lock_path;
        extern "system" {
            fn CreateMutexW(attrs: *const u8, owner: i32, name: *const u16) -> isize;
            fn GetLastError() -> u32;
            fn CloseHandle(handle: isize) -> i32;
        }
        let name: Vec<u16> = "Local\\DroidNest-single-instance"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
        if handle == 0 {
            // Mutex creation itself failed: fail open (see Unix).
            return Some(SingleInstanceLock { handle: 0 });
        }
        const ERROR_ALREADY_EXISTS: u32 = 183;
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            unsafe { CloseHandle(handle) };
            return None;
        }
        Some(SingleInstanceLock { handle })
    }
}

/// Wait for a child to exit, up to `timeout`; returns true if it exited.
pub fn wait_child(child: &mut Child, timeout: std::time::Duration) -> bool {
    let start = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => return true,
            Ok(None) => {
                if start.elapsed() >= timeout {
                    return false;
                }
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
            Err(_) => return true,
        }
    }
}

pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proc(name: &str, path: &str, cmd: &str) -> ProcInfo {
        ProcInfo {
            pid: 1234,
            name: name.into(),
            path: path.into(),
            cmd: cmd.into(),
        }
    }

    #[test]
    fn own_adb_only_exact_path() {
        let rt = Path::new(r"D:\DroidNest\resources\runtime");
        let adb = Path::new(r"D:\DroidNest\resources\runtime\platform-tools\adb.exe");
        assert!(is_own_vm_process(
            &proc("adb.exe", r"D:\DroidNest\resources\runtime\platform-tools\adb.exe", r"adb.exe -L tcp:5044 fork-server server"),
            rt,
            "droidnest",
            adb
        ));
        // Same binary but a client / another port: never swept.
        assert!(!is_own_vm_process(
            &proc("adb.exe", r"D:\DroidNest\resources\runtime\platform-tools\adb.exe", "adb.exe devices"),
            rt, "droidnest", adb
        ));
        assert!(!is_own_vm_process(
            &proc("adb.exe", r"D:\DroidNest\resources\runtime\platform-tools\adb.exe", "adb.exe -L tcp:5037 fork-server server"),
            rt, "droidnest", adb
        ));
        assert!(!is_own_vm_process(
            &proc("adb.exe", r"D:\DroidNest\resources\runtime\platform-tools\adb.exe", "adb.exe -L tcp:50440 fork-server server"),
            rt, "droidnest", adb
        ));
        // Someone else's adb (Android Studio) must never be killed.
        assert!(!is_own_vm_process(
            &proc("adb.exe", r"C:\Android\sdk\platform-tools\adb.exe", "adb.exe -L tcp:5044 fork-server server"),
            rt,
            "droidnest",
            adb
        ));
    }

    #[test]
    fn own_qemu_by_runtime_or_avd() {
        let rt = Path::new(r"D:\DroidNest\resources\runtime");
        let adb = Path::new(r"D:\DroidNest\resources\runtime\platform-tools\adb.exe");
        assert!(is_own_vm_process(
            &proc(
                "qemu-system-x86_64.exe",
                r"D:\DroidNest\resources\runtime\emulator\qemu\windows-x86_64\qemu-system-x86_64.exe",
                r"qemu-system-x86_64.exe -drive file=D:\data\droidnest.avd\userdata-qemu.img"
            ),
            rt,
            "droidnest",
            adb
        ));
        assert!(is_own_vm_process(
            &proc("emulator.exe", r"D:\DroidNest\resources\runtime\emulator\emulator.exe", r"emulator.exe -avd windroid -port 5554"),
            rt,
            "droidnest",
            adb
        ));
        // Prefix / wrong-port / foreign-exe lookalikes: not ours.
        assert!(!is_own_vm_process(
            &proc("emulator.exe", r"D:\DroidNest\resources\runtime\emulator\emulator.exe", r"emulator.exe -avd droidnest2 -port 5554"),
            rt, "droidnest", adb
        ));
        assert!(!is_own_vm_process(
            &proc("emulator.exe", r"D:\DroidNest\resources\runtime\emulator\emulator.exe", r"emulator.exe -avd droidnest -port 5556"),
            rt, "droidnest", adb
        ));
        assert!(!is_own_vm_process(
            &proc("emulator.exe", r"C:\Android\sdk\emulator\emulator.exe", r"emulator.exe -avd droidnest -port 5554"),
            rt, "droidnest", adb
        ));
        assert!(!is_own_vm_process(
            &proc("emulator.exe", r"C:\Android\sdk\emulator\emulator.exe", "-avd Pixel_8"),
            rt,
            "droidnest",
            adb
        ));
        assert!(!is_own_vm_process(
            &proc("chrome.exe", "", "-avd windroid"),
            rt,
            "droidnest",
            adb
        ));
    }

    #[test]
    fn own_vm_unix_names() {
        let rt = Path::new("/home/u/WinDroid/runtime");
        let adb = Path::new("/home/u/WinDroid/runtime/platform-tools/adb");
        assert!(is_own_vm_process(
            &proc("adb", "/home/u/WinDroid/runtime/platform-tools/adb", "adb -L tcp:5044 fork-server server"),
            rt, "droidnest", adb
        ));
        assert!(!is_own_vm_process(
            &proc("adb", "/opt/android/platform-tools/adb", ""),
            rt, "droidnest", adb
        ));
        assert!(is_own_vm_process(
            &proc("qemu-system-x86_64", "/home/u/WinDroid/runtime/emulator/qemu/linux-x86_64/qemu-system-x86_64", "qemu -name droidnest"),
            rt, "droidnest", adb
        ));
        assert!(is_own_vm_process(
            &proc("emulator", "/home/u/WinDroid/runtime/emulator/emulator", "emulator -avd windroid -port 5554"),
            rt, "droidnest", adb
        ));
        assert!(!is_own_vm_process(
            &proc("emulator", "/opt/sdk/emulator/emulator", "-avd Pixel_8"),
            rt, "droidnest", adb
        ));
    }

    #[test]
    fn parse_cim_single_and_array() {
        let one = r#"{"ProcessId":42,"Name":"adb.exe","ExecutablePath":"C:\\a\\adb.exe","CommandLine":"adb"}"#;
        assert_eq!(parse_cim_processes(one).len(), 1);
        let many = r#"[{"ProcessId":1,"Name":"adb.exe"},{"ProcessId":2,"Name":"emulator.exe"}]"#;
        assert_eq!(parse_cim_processes(many).len(), 2);
        assert!(parse_cim_processes("").is_empty());
        assert!(parse_cim_processes("not json").is_empty());
    }

    #[test]
    fn killable_pid_guards() {
        assert!(!killable_pid(0));
        assert!(!killable_pid(1));
        assert!(!killable_pid(std::process::id()));
        assert!(!killable_pid(u32::MAX));
        assert!(!killable_pid(i32::MAX as u32 + 1));
        assert!(killable_pid(4242));
        assert!(!pid_alive(0));
        assert!(!pid_alive(u32::MAX));
    }

    #[test]
    fn tokens_exact_pairs() {
        let t = cmd_tokens(r#""C:\Program Files\emu\emulator.exe" -avd droidnest -port 5554"#);
        assert_eq!(t[0], r"C:\Program Files\emu\emulator.exe");
        assert_eq!(arg_value(&t, "-avd"), Some("droidnest"));
        assert_eq!(arg_value(&t, "-port"), Some("5554"));
        assert_eq!(arg_value(&cmd_tokens("emu -avd=droidnest"), "-avd"), Some("droidnest"));
    }

    #[cfg(unix)]
    #[test]
    fn single_instance_flock() {
        let path = std::env::temp_dir().join(format!("droidnest-lock-test-{}", std::process::id()));
        let first = acquire_single_instance(&path);
        assert!(first.is_some());
        assert!(acquire_single_instance(&path).is_none());
        drop(first);
        assert!(acquire_single_instance(&path).is_some());
        let _ = std::fs::remove_file(&path);
    }
}
