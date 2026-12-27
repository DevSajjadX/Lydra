//! Runs `lydrad` in the background (macOS: SMAppService, Linux: systemd, Windows: a `Run` entry and this app) and restarts
//! it after an app update.
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const LABEL: &str = "io.github.esi-abolfazl.lydra.daemon";

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
// Each system has only some of these.
#[allow(dead_code)]
pub enum DaemonState {
    Enabled,
    /// The user switched it off (Login Items, `systemctl`, Task Manager). Lydra never turns it back on by itself.
    TurnedOff,
    NotRegistered,
    NotFound,
    /// `restart_if_stale` runs. It takes the login item out for up to a minute or two, and that is no missing hub.
    Starting,
    /// A build without an installed lydrad (`tauri dev`).
    Unsupported,
    /// The app runs from a quarantine path; nothing is registered until it is moved.
    Translocated,
    /// Linux without a systemd that runs services for this user.
    NoSystemd,
}

static STARTING: AtomicBool = AtomicBool::new(false);

/// Holds `STARTING` and clears it on every way out.
struct Starting;

impl Starting {
    fn begin() -> Starting {
        STARTING.store(true, Ordering::SeqCst);
        Starting
    }
}

impl Drop for Starting {
    fn drop(&mut self) {
        STARTING.store(false, Ordering::SeqCst);
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use super::*;
    use objc2_foundation::NSString;
    use objc2_service_management::{SMAppService, SMAppServiceStatus};

    const PLIST: &str = "io.github.esi-abolfazl.lydra.daemon.plist";

    fn service() -> objc2::rc::Retained<SMAppService> {
        // SAFETY: plain Objective-C constructor call with a valid NSString.
        unsafe { SMAppService::agentServiceWithPlistName(&NSString::from_str(PLIST)) }
    }

    pub fn status() -> DaemonState {
        // SAFETY: `status` has no preconditions.
        match unsafe { service().status() } {
            SMAppServiceStatus::Enabled => DaemonState::Enabled,
            SMAppServiceStatus::RequiresApproval => DaemonState::TurnedOff,
            SMAppServiceStatus::NotRegistered => DaemonState::NotRegistered,
            _ => DaemonState::NotFound,
        }
    }

    /// Registers the agent. Returns the NSError code on failure (never its text).
    pub fn register() -> Result<(), isize> {
        // SAFETY: `registerAndReturnError` has no preconditions.
        unsafe { service().registerAndReturnError() }.map_err(|e| e.code())
    }

    /// Unregisters the agent. Errors are ignored: the job may already be gone.
    pub fn unregister() {
        // SAFETY: `unregisterAndReturnError` has no preconditions.
        let _ = unsafe { service().unregisterAndReturnError() };
    }

    pub fn open_login_items() {
        // SAFETY: `openSystemSettingsLoginItems` has no preconditions.
        unsafe { SMAppService::openSystemSettingsLoginItems() }
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use std::path::PathBuf;
    use std::process::Command;

    const UNIT: &str = "lydrad.service";
    /// Where the `.deb` puts it.
    const BIN: &str = "/usr/bin/lydrad";
    /// In Lydra's unit only. A unit without it belongs to the user.
    const MARK: &str = "# Written by Lydra. Change it with `systemctl --user edit lydrad`.";

    fn systemctl(args: &[&str]) -> Result<String, String> {
        let out = Command::new("systemctl").arg("--user").args(args).output().map_err(|e| format!("systemctl: {:?}", e.kind()))?;
        if out.status.success() {
            Ok(String::from_utf8_lossy(&out.stdout).into_owned())
        } else {
            Err(format!("systemctl {}: exit {:?}", args[0], out.status.code()))
        }
    }

    fn unit_path() -> Result<PathBuf, String> {
        // From systemd itself: its `XDG_CONFIG_HOME` can differ from the one this app sees.
        let out = systemctl(&["show", "--property=UnitPath", "--value"])?;
        let dir = out.split_whitespace().find(|d| d.ends_with("/systemd/user")).ok_or("systemd names no unit folder")?;
        Ok(PathBuf::from(dir).join(UNIT))
    }

    /// `KillMode=mixed`: the default signals the jobs together with lydrad, which then reports them as failed (ADR 0002).
    /// The condition keeps a removed package from causing an error at each login.
    fn unit() -> String {
        // The window and the service must agree on the store's folders, and a service does not get the session's variables.
        let env: String = ["LYDRA_HOME", "LYDRA_CLIENTS", "XDG_CONFIG_HOME"].into_iter().filter_map(|k| {
            let v = std::env::var(k).ok().filter(|v| !v.is_empty())?;
            let v = v.replace('\\', "\\\\").replace('"', "\\\"").replace('%', "%%");
            Some(format!("Environment=\"{k}={v}\"\n"))
        }).collect();
        format!(
            "{MARK}\n[Unit]\nDescription=Lydra background hub\nConditionPathExists={BIN}\n\
             StartLimitIntervalSec=60\nStartLimitBurst=5\n\n\
             [Service]\nExecStart={BIN}\n{env}Restart=on-failure\nRestartSec=5\nKillMode=mixed\nTimeoutStopSec=30\n\n\
             [Install]\nWantedBy=default.target\n"
        )
    }

    pub fn status() -> DaemonState {
        if !std::path::Path::new(BIN).exists() {
            return DaemonState::Unsupported;
        }
        let Ok(out) = systemctl(&["show", UNIT, "--property=LoadState,UnitFileState,ActiveState,ConditionResult"]) else {
            return DaemonState::NoSystemd;
        };
        state(&out)
    }

    /// The state in the output of `systemctl show`.
    pub(super) fn state(show: &str) -> DaemonState {
        let get = |k: &str| show.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix('=')).unwrap_or_default();
        match (get("LoadState"), get("UnitFileState"), get("ActiveState")) {
            (_, _, "active" | "activating" | "reloading" | "deactivating") => DaemonState::Enabled,
            ("not-found", ..) => DaemonState::NotRegistered,
            // It crashed too often, or systemd never started it (the package was away at login). Nobody turned it off.
            (_, "enabled", "failed") => DaemonState::NotRegistered,
            (_, "enabled", _) if get("ConditionResult") == "no" => DaemonState::NotRegistered,
            _ => DaemonState::TurnedOff,
        }
    }

    /// Writes the unit when it is missing or an older one of Lydra's. True when it was missing.
    fn write_unit() -> Result<bool, String> {
        let (path, text) = (unit_path()?, unit());
        let io = |e: std::io::Error| format!("cannot write {}: {:?}", path.display(), e.kind());
        let missing = match std::fs::read_to_string(&path) {
            Ok(old) if old == text || !old.starts_with(MARK) => return Ok(false),
            Ok(_) => false,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => true,
            Err(e) => return Err(io(e)),
        };
        std::fs::create_dir_all(path.parent().ok_or("no folder")?).map_err(io)?;
        crate::claude::write_bytes_atomic(text.as_bytes(), filetime::FileTime::now(), &path).map_err(io)?;
        if let Err(e) = systemctl(&["daemon-reload"]) {
            if missing {
                remove_unit();
            }
            return Err(e);
        }
        Ok(missing)
    }

    /// Takes back a unit that could not be enabled. One that is there but off reads as the user's choice, and no later
    /// start would try again.
    fn remove_unit() {
        if let Ok(path) = unit_path() {
            let _ = std::fs::remove_file(path);
        }
        let _ = systemctl(&["daemon-reload"]);
    }

    pub fn register() -> Result<(), String> {
        write_unit().map(|_| ())
    }

    pub fn turn_on() -> Result<(), String> {
        let new = write_unit()?;
        if let Err(e) = systemctl(&["enable", UNIT]) {
            if new {
                remove_unit();
            }
            return Err(e);
        }
        // Clears the count of crashes, which can refuse the start.
        let _ = systemctl(&["reset-failed", UNIT]);
        systemctl(&["start", UNIT]).map(|_| ())
    }

    /// Leaves a stopped service stopped.
    pub fn restart() -> Result<(), String> {
        systemctl(&["try-restart", UNIT]).map(|_| ())
    }
}

#[cfg(windows)]
mod windows {
    use super::*;
    use std::path::PathBuf;
    use std::process::Command;
    use windows_registry::CURRENT_USER;

    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    /// Where Task Manager keeps its own on and off for the entries of `RUN`.
    const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
    /// The entry's name, which Task Manager shows. `windows/hooks.nsh` removes it.
    const NAME: &str = "Lydra background hub";

    fn bin() -> Result<PathBuf, String> {
        let exe = std::env::current_exe().map_err(|e| format!("{:?}", e.kind()))?;
        Ok(exe.with_file_name("lydrad.exe"))
    }

    fn store() -> Result<hub::store::Store, String> {
        hub::store::Store::new(hub::store::root(std::env::consts::OS, &|k| std::env::var(k).ok())?)
    }

    pub fn status() -> DaemonState {
        if !bin().is_ok_and(|b| b.exists()) {
            return DaemonState::Unsupported;
        }
        if store().is_ok_and(|s| hub::store::in_use(&s)) {
            return DaemonState::Enabled;
        }
        // An odd first byte is off.
        let off = CURRENT_USER.open(APPROVED).and_then(|k| k.get_value(NAME)).is_ok_and(|v| v.first().is_some_and(|b| b & 1 == 1));
        if off { DaemonState::TurnedOff } else { DaemonState::NotRegistered }
    }

    /// The `Run` entry names this build's lydrad.
    pub fn register() -> Result<(), String> {
        let value = format!("\"{}\"", bin()?.display());
        let key = CURRENT_USER.create(RUN).map_err(|e| format!("startup entry: {}", e.code()))?;
        if key.get_string(NAME).is_ok_and(|v| v == value) {
            return Ok(());
        }
        key.set_string(NAME, value).map_err(|e| format!("startup entry: {}", e.code()))
    }

    pub fn turn_on() -> Result<(), String> {
        register()?;
        if let Ok(k) = CURRENT_USER.options().write().open(APPROVED) {
            let _ = k.remove_value(NAME);
        }
        start()
    }

    fn start() -> Result<(), String> {
        let store = store()?;
        // Not this app's folder: a program's working folder cannot be removed or renamed while it runs.
        let home = hub::store::home(std::env::consts::OS, &|k| std::env::var(k).ok())?;
        let nul = std::process::Stdio::null;
        Command::new(bin()?).current_dir(home).stdin(nul()).stdout(nul()).stderr(nul()).spawn().map_err(|e| format!("start: {:?}", e.kind()))?;
        for _ in 0..50 {
            if hub::store::in_use(&store) {
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        Err("it ended right after its start".into())
    }

    /// Leaves a stopped lydrad stopped.
    pub fn restart() -> Result<(), String> {
        if !hub::store::in_use(&store()?) {
            return Ok(());
        }
        let done = Command::new(bin()?).arg("--stop").status().map_err(|e| format!("stop: {:?}", e.kind()))?;
        if !done.success() {
            return Err("the old one did not stop".into());
        }
        start()
    }
}

#[cfg(target_os = "linux")]
use linux as service;
#[cfg(windows)]
use windows as service;

pub fn open_login_items() {
    #[cfg(target_os = "macos")]
    mac::open_login_items();
}

pub fn status() -> DaemonState {
    if cfg!(debug_assertions) {
        return DaemonState::Unsupported;
    }
    #[cfg(target_os = "macos")]
    {
        let exe = std::env::current_exe().unwrap_or_default();
        if exe.to_string_lossy().contains("/AppTranslocation/") {
            return DaemonState::Translocated;
        }
        if STARTING.load(Ordering::SeqCst) {
            return DaemonState::Starting;
        }
        mac::status()
    }
    #[cfg(not(target_os = "macos"))]
    {
        if STARTING.load(Ordering::SeqCst) {
            return DaemonState::Starting;
        }
        service::status()
    }
}

/// Registers the daemon when it is not registered. It leaves a running `restart_if_stale` alone: a register in the
/// middle of that renews the old pin. A turned-off daemon stays off: the user's choice wins.
pub fn ensure(log: &dyn Fn(&str)) -> DaemonState {
    if cfg!(debug_assertions) {
        return DaemonState::Unsupported;
    }
    #[cfg(target_os = "macos")]
    {
        let st = status();
        if matches!(st, DaemonState::NotRegistered | DaemonState::NotFound) {
            if let Err(code) = mac::register() {
                log(&format!("lydrad: register failed (NSError code {code})"));
            }
            return mac::status();
        }
        st
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _starting = Starting::begin();
        let st = service::status();
        if st == DaemonState::NotRegistered {
            return turn_on(log);
        }
        if st == DaemonState::Enabled {
            if let Err(e) = service::register() {
                log(&format!("lydrad: {e}"));
            }
        }
        st
    }
}

/// Windows starts lydrad at login only, so this app starts one that ended. Every other system does that by itself.
#[cfg(windows)]
pub fn revive(log: &dyn Fn(&str)) {
    if status() == DaemonState::NotRegistered {
        log("lydrad: not running; starting it");
        ensure(log);
    }
}

/// The user asked for the hub. Linux and Windows: also turns on one that they turned off. macOS allows that only in Login Items.
pub fn turn_on(log: &dyn Fn(&str)) -> DaemonState {
    #[cfg(not(target_os = "macos"))]
    {
        if cfg!(debug_assertions) {
            return DaemonState::Unsupported;
        }
        let st = service::status();
        if matches!(st, DaemonState::NotRegistered | DaemonState::TurnedOff) {
            if let Err(e) = service::turn_on() {
                log(&format!("lydrad: {e}"));
            }
            return service::status();
        }
        st
    }
    #[cfg(target_os = "macos")]
    ensure(log)
}

async fn running_version(store: &hub::store::Store) -> Result<String, String> {
    let c = hub::client::Client::local(store, &hub::client::Who::Owner).map_err(|e| e.to_string())?;
    let v = c.status().await.map_err(|e| e.to_string())?;
    Ok(v.get("version").and_then(|v| v.as_str()).unwrap_or("").to_string())
}

/// The version of the running lydrad. One that is starting answers within a few seconds.
async fn first_answer(store: &hub::store::Store) -> Result<String, String> {
    let mut running = running_version(store).await;
    for _ in 0..10 {
        if running.is_ok() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        running = running_version(store).await;
    }
    running
}

/// True when `running` is older than the bundled version. The log says why it restarts, or why it cannot tell.
fn stale(running: &str, log: &impl Fn(&str)) -> bool {
    // `x.y.z` as numbers.
    fn parse(v: &str) -> Option<(u64, u64, u64)> {
        let mut p = v.split('.').map(|n| n.parse::<u64>().ok());
        Some((p.next()??, p.next()??, p.next()??)).filter(|_| p.next().is_none())
    }
    let (Some(r), Some(b)) = (parse(running), parse(hub::VERSION)) else {
        log(&format!("lydrad: cannot compare versions {running} and {}; not restarting", hub::VERSION));
        return false;
    };
    if r < b {
        log(&format!("lydrad: running {running}, bundled {}; restarting", hub::VERSION));
    }
    r < b
}

async fn wait_bundled(store: &hub::store::Store, secs: u32) -> bool {
    for _ in 0..secs {
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        if running_version(store).await.is_ok_and(|v| v == hub::VERSION) {
            return true;
        }
    }
    false
}

/// After an app update the running lydrad is the old version. Restart it, and leave a stopped one stopped.
#[cfg(not(target_os = "macos"))]
pub async fn restart_if_stale(log: impl Fn(&str)) {
    let Ok(store) = hub::store::root(std::env::consts::OS, &|k| std::env::var(k).ok()).and_then(hub::store::Store::new) else { return };
    let starting = Starting::begin();
    let running = match first_answer(&store).await {
        Ok(v) => v,
        Err(e) => return log(&format!("lydrad: not answering ({e})")),
    };
    if !stale(&running, &log) {
        return;
    }
    // It waits until the old one has stopped, which can take 30 s.
    let done = tauri::async_runtime::spawn_blocking(service::restart).await.map_err(|e| e.to_string()).and_then(|r| r);
    let up = wait_bundled(&store, 15).await;
    drop(starting);
    match done {
        Ok(()) if up => log(&format!("lydrad: restarted on {}", hub::VERSION)),
        Ok(()) => log("lydrad: still not on the bundled version"),
        Err(e) => log(&format!("lydrad: restart failed: {e}")),
    }
}

/// After an app update the running lydrad is the old version. Restart it through launchd and wait
/// for the new version (its shutdown can take 15 s). A lydrad that stays down, or never comes back
/// on the bundled version, gets its login item registered again (see `remove_job`). So does a
/// replaced bundle: the old lydrad can still answer while the login item already points at nothing.
#[cfg(target_os = "macos")]
pub async fn restart_if_stale(log: impl Fn(&str)) {
    let _starting = Starting::begin();
    let Ok(root) = hub::store::root(std::env::consts::OS, &|k| std::env::var(k).ok()) else { return };
    // Records which bundled lydrad the login item was last registered for.
    let marker = root.parent().map(|p| p.join("lydrad-registered"));
    let Ok(store) = hub::store::Store::new(root) else { return };
    let ident = bundled_ident();
    let reregister = || async {
        log("lydrad: registering the login item again");
        // shortcut: Lydra is ad-hoc signed, so launchd pins the job to lydrad's cdhash ("needs
        // LWCR update", every spawn exits with EX_CONFIG) and each update breaks the pin until the
        // app runs this. Registering again renews the pin only once launchd and Background Task
        // Management have both dropped the old job, and neither says when that is done, so this
        // waits on the state it can read plus a settle pause, and retries once with a longer one.
        // Developer ID signing retires this: the pin then names the team, which survives updates.
        for settle in [6u64, 12] {
            if let Err(e) = remove_job(settle).await {
                log(&format!("lydrad: {e}"));
            }
            if let Err(code) = mac::register() {
                return log(&format!("lydrad: register failed (NSError code {code})"));
            }
            if let (Some(m), Some(id)) = (&marker, &ident) {
                let _ = std::fs::write(m, id);
            }
            if wait_bundled(&store, if settle == 6 { 15 } else { 30 }).await {
                return log(&format!("lydrad: running {} after registering again", hub::VERSION));
            }
            log(&format!("lydrad: still down after registering again (settle {settle} s)"));
        }
    };
    let registered = marker.as_ref().and_then(|m| std::fs::read_to_string(m).ok());
    if ident.is_some() && registered != ident {
        log("lydrad: the app bundle changed since the last registration");
        return reregister().await;
    }
    let running = match first_answer(&store).await {
        Ok(v) => v,
        Err(e) => {
            log(&format!("lydrad: not answering ({e})"));
            return reregister().await;
        }
    };
    if !stale(&running, &log) {
        return;
    }
    if let Err(e) = kickstart().await {
        log(&format!("lydrad: restart failed: {e}"));
        return reregister().await;
    }
    if wait_bundled(&store, 30).await {
        return log(&format!("lydrad: restarted on {}", hub::VERSION));
    }
    log("lydrad: still not on the bundled version after 30 s");
    reregister().await;
}

/// Identity of the bundled lydrad file: inode, size and change time. A replaced bundle has a new one.
#[cfg(target_os = "macos")]
fn bundled_ident() -> Option<String> {
    use std::os::unix::fs::MetadataExt;
    let m = std::fs::metadata(std::env::current_exe().ok()?.with_file_name("lydrad")).ok()?;
    Some(format!("{} {} {}", m.ino(), m.size(), m.ctime()))
}

/// Removes the job: boots it out, waits until launchd no longer has it and its process has
/// exited, unregisters it, waits until SMAppService reports it gone, then pauses `settle` seconds.
#[cfg(target_os = "macos")]
async fn remove_job(settle: u64) -> Result<(), String> {
    use std::time::Duration;
    let tick = Duration::from_millis(250);
    // launchd starts lydrad with a relative argv[0], so the pid comes from launchd, not pgrep.
    let pid = launchctl_out(&["print", &target()])
        .await
        .ok()
        .and_then(|o| o.lines().find_map(|l| l.trim().strip_prefix("pid = ").and_then(|p| p.trim().parse::<i32>().ok())));
    let _ = launchctl(&["bootout", &target()]).await;
    let mut gone = false;
    for _ in 0..80 {
        // SAFETY: signal 0 only checks that the pid exists.
        let alive = pid.is_some_and(|p| unsafe { libc::kill(p, 0) } == 0);
        if !alive && launchctl(&["print", &target()]).await.is_err() {
            gone = true;
            break;
        }
        tokio::time::sleep(tick).await;
    }
    mac::unregister();
    for _ in 0..40 {
        if matches!(mac::status(), DaemonState::NotRegistered | DaemonState::NotFound) {
            break;
        }
        tokio::time::sleep(tick).await;
    }
    tokio::time::sleep(Duration::from_secs(settle)).await;
    if gone { Ok(()) } else { Err("the old login item job was still loaded after 20 s".into()) }
}

#[cfg(target_os = "macos")]
async fn launchctl_out(args: &[&str]) -> Result<String, String> {
    let bin = std::env::var("LYDRA_LAUNCHCTL").unwrap_or_else(|_| "/bin/launchctl".into());
    let out = tokio::process::Command::new(bin).args(args).output().await.map_err(|e| format!("{:?}", e.kind()))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(format!("launchctl exit {:?}", out.status.code()))
    }
}

#[cfg(target_os = "macos")]
fn target() -> String {
    // SAFETY: getuid cannot fail.
    format!("gui/{}/{LABEL}", unsafe { libc::getuid() })
}

#[cfg(target_os = "macos")]
async fn launchctl(args: &[&str]) -> Result<(), String> {
    launchctl_out(args).await.map(|_| ())
}

/// `launchctl kickstart -k gui/<uid>/<label>`. `LYDRA_LAUNCHCTL` replaces the binary (tests, odd setups).
#[cfg(target_os = "macos")]
async fn kickstart() -> Result<(), String> {
    launchctl(&["kickstart", "-k", &target()]).await
}

