//! Linux: which account gets the sign-in link that the browser opens.
//! A `claude://` link starts whatever Claude's desktop entry names, which is the default account. While another account
//! waits for its sign-in, a copy of that entry in the user's folder names the account's data folder instead. The link
//! goes from the browser to Claude. Lydra never gets it, because it can carry sign-in data (no tokens, ever).
//! A copy with the same file name, not a `mimeapps.list` line: Claude writes that line itself at each start.
use crate::claude::write_bytes_atomic;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

const ENTRY: &str = "applications/com.anthropic.Claude.desktop";
/// In Lydra's copy only. An entry without it belongs to the user.
const MARK: &str = "X-Lydra-SignIn=true";
/// The Claude entry in the app menu opens the waiting account too, so the route is short. `SIGN_IN_NOTE` names it.
const LASTS: Duration = Duration::from_secs(10 * 60);

/// Sends sign-in links to `root`. `system` is the folders that can hold Claude's own entry, in search order.
fn point(user_data: &Path, system: &[PathBuf], root: &Path) -> io::Result<()> {
    let entry = user_data.join(ENTRY);
    if entry.is_symlink() {
        return Err(io::Error::other(format!("{} is your own link", entry.display())));
    }
    match std::fs::read_to_string(&entry) {
        Ok(t) if !ours(&t) => return Err(io::Error::other(format!("{} is your own file", entry.display()))),
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let own = system
        .iter()
        .find_map(|d| std::fs::read_to_string(d.join(ENTRY)).ok())
        .ok_or_else(|| io::Error::other("Claude's desktop entry is missing"))?;
    let arg = exec_arg(root).ok_or_else(|| io::Error::other("the account's folder name does not fit a desktop entry"))?;
    let exec = own.lines().find_map(|l| l.strip_prefix("Exec=")).unwrap_or_default();
    let (program, rest) = exec.split_once(' ').ok_or_else(|| io::Error::other("Claude's desktop entry has no usable Exec line"))?;
    // The first Exec is the one links use. The later ones are menu actions.
    let text = own.replacen(&format!("Exec={exec}"), &format!("{MARK}\nExec={program} {arg} {rest}"), 1);
    std::fs::create_dir_all(entry.parent().unwrap_or(user_data))?;
    write_bytes_atomic(text.as_bytes(), filetime::FileTime::now(), &entry)
}

/// Puts the system back: removes Lydra's copy, never the user's own entry.
fn clear(user_data: &Path) -> io::Result<()> {
    let entry = user_data.join(ENTRY);
    match std::fs::read_to_string(&entry) {
        Ok(t) if ours(&t) => std::fs::remove_file(&entry),
        Ok(_) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

fn ours(entry: &str) -> bool {
    entry.lines().any(|l| l == MARK)
}

/// `--user-data-dir=<root>` for an Exec line, quoted only when it must be.
// shortcut: on a desktop it does not know, `xdg-open` does not read quotes, so a folder with a space gets no route there.
// The folders Lydra makes have no space, unless the home folder has one.
fn exec_arg(root: &Path) -> Option<String> {
    let path = root.to_str().filter(|p| !p.contains(char::is_control))?;
    let arg = format!("--user-data-dir={path}").replace('%', "%%");
    if arg.chars().all(|c| c.is_alphanumeric() || "/._-=%+:@,".contains(c)) {
        return Some(arg);
    }
    let mut quoted = String::new();
    for c in arg.chars() {
        // Two rounds: a backslash for the quoting rule, and each backslash twice for the string rule.
        match c {
            '\\' => quoted.push_str(r"\\\\"),
            '"' | '`' | '$' => quoted.extend([r"\\", c.encode_utf8(&mut [0; 4])]),
            c => quoted.push(c),
        }
    }
    Some(format!("\"{quoted}\""))
}

/// The one route. The number counts its changes, so an old watcher does not end a newer route.
pub struct SignInRoute(std::sync::Mutex<u64>);

pub static ROUTE: SignInRoute = SignInRoute(std::sync::Mutex::new(0));

impl SignInRoute {
    /// Sends sign-in links to `root` until `done` is true, `LASTS` ends, or another call changes the route.
    pub fn start(
        &'static self,
        user_data: PathBuf,
        root: &Path,
        done: impl Fn() -> bool + Send + 'static,
        log: impl Fn(&str) + Send + 'static,
    ) -> io::Result<()> {
        let mut turn = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let system: Vec<PathBuf> = std::env::var_os("XDG_DATA_DIRS")
            .filter(|v| !v.is_empty())
            .map_or_else(|| ["/usr/local/share", "/usr/share"].map(PathBuf::from).into(), |v| std::env::split_paths(&v).collect());
        point(&user_data, &system, root)?;
        *turn += 1;
        let mine = *turn;
        drop(turn);
        std::thread::spawn(move || {
            let begin = std::time::SystemTime::now();
            while !done() && begin.elapsed().is_ok_and(|t| t < LASTS) {
                std::thread::sleep(Duration::from_secs(2));
            }
            let turn = self.0.lock().unwrap_or_else(|e| e.into_inner());
            if *turn == mine {
                if let Err(e) = clear(&user_data) {
                    log(&format!("sign-in route: {e}"));
                }
            }
        });
        Ok(())
    }

    /// Ends any route now. At start too, because a crash or a logout can leave one behind.
    // shortcut: that one stays until Lydra starts again, which is at login by default. Clear it on SIGTERM if that is
    // not enough.
    pub fn stop(&self, user_data: &Path) -> io::Result<()> {
        let mut turn = self.0.lock().unwrap_or_else(|e| e.into_inner());
        *turn += 1;
        clear(user_data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn the_route_goes_and_leaves_the_users_own_entry() {
        let t = crate::claude::testutil::tmp();
        let (user, sys) = (t.path().join("user"), t.path().join("sys"));
        fs::create_dir_all(sys.join("applications")).unwrap();
        fs::write(sys.join(ENTRY), "[Desktop Entry]\nExec=claude-desktop %U\n[Desktop Action New]\nExec=claude-desktop \"claude://x\"\n").unwrap();
        let read = || fs::read_to_string(user.join(ENTRY));

        for (root, arg) in [("/h/work", "--user-data-dir=/h/work"), ("/h/a $b/50%", r#""--user-data-dir=/h/a \\$b/50%%""#)] {
            point(&user, std::slice::from_ref(&sys), Path::new(root)).unwrap();
            assert_eq!(
                read().unwrap(),
                format!("[Desktop Entry]\n{MARK}\nExec=claude-desktop {arg} %U\n[Desktop Action New]\nExec=claude-desktop \"claude://x\"\n")
            );
        }
        clear(&user).unwrap();
        assert!(read().is_err());

        fs::write(user.join(ENTRY), "mine").unwrap();
        assert!(point(&user, &[sys], Path::new("/h/work")).is_err());
        clear(&user).unwrap();
        assert_eq!(read().unwrap(), "mine");
    }
}
