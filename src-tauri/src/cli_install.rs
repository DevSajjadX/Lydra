//! "Install command line tool": links `~/.local/bin/lydra` to the installed `lydra-cli`. Windows gets a copy instead: an
//! agent that runs the installed file would block an update of Lydra.
use std::path::{Path, PathBuf};

/// Where the `.deb` puts it.
#[cfg(not(windows))]
const LINUX_CLI: &str = "/usr/bin/lydra-cli";

/// Installs the `lydra` command and returns its path. macOS and Linux: links `home/.local/bin/lydra` to the bundle's `Contents/MacOS/lydra-cli`, or the package's on Linux. Replaces only a link that already points at one of these.
pub fn install_cli(home: &Path, exe: &Path) -> Result<PathBuf, String> {
    if cfg!(debug_assertions) {
        return Err("install the command line tool from a release build".into());
    }
    #[cfg(windows)]
    {
        let to = hub::setup::cli_path(home);
        copy(&exe.with_file_name("lydra-cli.exe"), &to)?;
        add_to_path(to.parent().ok_or("no folder")?)?;
        return Ok(to);
    }
    #[cfg(not(windows))]
    install_link(home, exe)
}

#[cfg(windows)]
fn copy(from: &Path, to: &Path) -> Result<(), String> {
    let io = |e: std::io::Error| format!("cannot write {}: {:?}", to.display(), e.kind());
    let new = std::fs::read(from).map_err(|_| "this build has no command line tool")?;
    if std::fs::read(to).is_ok_and(|old| old == new) {
        return Ok(());
    }
    let dir = to.parent().ok_or("no folder")?;
    std::fs::create_dir_all(dir).map_err(io)?;
    let old = |n: u32| dir.join(format!("lydra.old{n}.exe"));
    // Ones that still run stay until the next time.
    (0..9).for_each(|n| drop(std::fs::remove_file(old(n))));
    // The new file is complete before the old one goes. Windows renames a program that runs, but does not replace it.
    let tmp = dir.join("lydra.new.exe");
    std::fs::write(&tmp, new).map_err(io)?;
    let free = (0..9).map(old).find(|p| !p.exists()).ok_or("close the programs that use the lydra command, then try again")?;
    let had = to.exists();
    if had {
        std::fs::rename(to, &free).map_err(io)?;
    }
    std::fs::rename(&tmp, to).map_err(|e| {
        if had {
            let _ = std::fs::rename(&free, to);
        }
        io(e)
    })
}

/// Brings an installed copy to this build's version. The folder in `Path` marks one: an uninstall deletes the copy, and an
/// upgrade by hand uninstalls first.
#[cfg(windows)]
pub fn refresh(home: &Path) -> Result<(), String> {
    let to = hub::setup::cli_path(home);
    let dir = to.parent().ok_or("no folder")?.display().to_string();
    let listed = windows_registry::CURRENT_USER.open("Environment").and_then(|k| k.get_string("Path")).is_ok_and(|p| lists(&p, &dir));
    if cfg!(debug_assertions) || !(listed || to.exists()) {
        return Ok(());
    }
    let exe = std::env::current_exe().map_err(|_| "cannot find the app")?;
    copy(&exe.with_file_name("lydra-cli.exe"), &to)
}

#[cfg(windows)]
fn lists(path: &str, dir: &str) -> bool {
    path.split(';').any(|p| p.trim_end_matches('\\').eq_ignore_ascii_case(dir))
}

/// Adds `dir` to the user's own `Path`. Everything already there stays, with its type and its `%VARIABLES%`.
#[cfg(windows)]
fn add_to_path(dir: &Path) -> Result<(), String> {
    use windows_registry::{Type, Value, CURRENT_USER};
    use windows_sys::Win32::Foundation::ERROR_FILE_NOT_FOUND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE};
    let fail = |code: i32| format!("The command is installed, but its folder could not be added to PATH (0x{code:08X}).");
    let dir = dir.display().to_string();
    let key = CURRENT_USER.create("Environment").map_err(|e| fail(e.code().0))?;
    let (old, ty) = match key.get_value("Path") {
        Ok(v) => {
            let ty = v.ty();
            (String::try_from(v).map_err(|e| fail(e.code().0))?, ty)
        }
        Err(e) if e.code().0 == (0x8007_0000 | ERROR_FILE_NOT_FOUND) as i32 => (String::new(), Type::ExpandString),
        // Anything else can be a list that this write would wipe.
        Err(e) => return Err(fail(e.code().0)),
    };
    if lists(&old, &dir) {
        return Ok(());
    }
    let sep = if old.is_empty() || old.ends_with(';') { "" } else { ";" };
    let mut new = Value::from(format!("{old}{sep}{dir}").as_str());
    new.set_ty(ty);
    key.set_value("Path", &new).map_err(|e| fail(e.code().0))?;
    // Terminals opened from now on see it.
    let name: Vec<u16> = "Environment\0".encode_utf16().collect();
    // SAFETY: `name` ends with a zero and outlives the call, which waits at most 1 s for each window.
    unsafe { SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, 0, name.as_ptr() as isize, SMTO_ABORTIFHUNG, 1000, std::ptr::null_mut()) };
    Ok(())
}

#[cfg(not(windows))]
fn install_link(home: &Path, exe: &Path) -> Result<PathBuf, String> {
    let s = exe.to_string_lossy();
    if cfg!(target_os = "linux") {
        if !Path::new(LINUX_CLI).exists() {
            return Err("The lydra command is not installed. Install Lydra from its .deb file.".into());
        }
        return link(&hub::setup::cli_path(home), Path::new(LINUX_CLI));
    }
    if s.contains("/AppTranslocation/") {
        return Err("Move Lydra to Applications first.".into());
    }
    if !s.contains(".app/Contents/MacOS/") {
        return Err("Lydra is not running from an app bundle".into());
    }
    let target = exe.parent().ok_or("no app folder")?.join("lydra-cli");
    if !target.exists() {
        return Err("this build has no command line tool".into());
    }
    link(&hub::setup::cli_path(home), &target)
}

#[cfg(unix)]
fn link(link: &Path, target: &Path) -> Result<PathBuf, String> {
    let io = |e: std::io::Error| format!("cannot link {}: {:?}", link.display(), e.kind());
    std::fs::create_dir_all(link.parent().ok_or("no folder")?).map_err(io)?;
    match std::fs::symlink_metadata(link) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(io(e)),
        Ok(m) if m.file_type().is_symlink() => {
            let old = std::fs::read_link(link).map_err(io)?;
            let old = old.to_string_lossy();
            if !old.ends_with(".app/Contents/MacOS/lydra-cli") && old != LINUX_CLI {
                return Err("Another file is at ~/.local/bin/lydra. Remove it, then try again.".into());
            }
            std::fs::remove_file(link).map_err(io)?;
        }
        Ok(_) => return Err("Another file is at ~/.local/bin/lydra. Remove it, then try again.".into()),
    }
    std::os::unix::fs::symlink(target, link).map_err(io)?;
    Ok(link.to_path_buf())
}
