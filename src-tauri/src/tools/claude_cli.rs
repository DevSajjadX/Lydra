//! Finds Claude Code's `claude` command and calls it. Also what `codex_cli` shares: the one place that starts a
//! process with a time limit, the search for a command and its link, and the answers kept for a minute.
use super::Ctx;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

pub const AUTH_LIMIT: Duration = Duration::from_secs(15);
const KEPT_FOR: Duration = Duration::from_secs(60);

/// What a command said, one answer per command path, for a minute.
pub struct Kept<T>(Mutex<Vec<(Instant, PathBuf, T)>>);

impl<T: Clone> Kept<T> {
    pub const fn new() -> Self {
        Self(Mutex::new(Vec::new()))
    }

    pub fn get(&self, path: &Path) -> Option<T> {
        self.0.lock().unwrap().iter().find(|(at, p, _)| p == path && at.elapsed() < KEPT_FOR).map(|k| k.2.clone())
    }

    pub fn put(&self, path: &Path, value: T) {
        let mut all = self.0.lock().unwrap();
        all.retain(|(_, p, _)| p != path);
        all.push((Instant::now(), path.into(), value));
    }

    pub fn clear(&self) {
        self.0.lock().unwrap().clear();
    }
}

/// The exit code and stdout. stderr is dropped unread: it can quote a session. At the limit the whole process
/// group dies, so a child of the program does not stay behind.
pub async fn output(mut cmd: Command, input: Option<Vec<u8>>, limit: Duration) -> Result<(Option<i32>, Vec<u8>), &'static str> {
    cmd.stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .process_group(0)
        .kill_on_drop(true);
    let mut child = cmd.spawn().map_err(|_| "did not start")?;
    let group = child.id();
    let stdin = child.stdin.take();
    let run = async {
        let write = async {
            if let (Some(mut pipe), Some(bytes)) = (stdin, input) {
                // A program that ends without reading is judged by its answer.
                let _ = pipe.write_all(&bytes).await;
            }
        };
        tokio::join!(write, child.wait_with_output()).1
    };
    match tokio::time::timeout(limit, run).await {
        Ok(Ok(out)) => Ok((out.status.code(), out.stdout)),
        Ok(Err(_)) => Err("failed"),
        Err(_) => {
            if let Some(pid) = group {
                // SAFETY: `killpg` has no memory effects; the group is the one made above.
                unsafe { libc::killpg(pid as i32, libc::SIGKILL) };
            }
            Err("timed out")
        }
    }
}

/// Newest first by the numbers in the name, so 2.1.100 beats 2.1.99.
fn newest(dir: &Path) -> Vec<PathBuf> {
    let numbers = |p: &PathBuf| -> Vec<u64> {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        name.split('.').map_while(|n| n.parse().ok()).collect()
    };
    let mut all: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect();
    all.sort_by_key(|p| std::cmp::Reverse(numbers(p)));
    all
}

/// The command `name` in a usual install folder: under the home folder first.
pub fn usual(ctx: &Ctx, name: &str, under_home: &[&str]) -> Option<PathBuf> {
    let mut all: Vec<PathBuf> = under_home.iter().map(|dir| ctx.home.join(dir).join(name)).collect();
    if ctx.system_claude {
        all.extend(["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"].map(|dir| Path::new(dir).join(name)));
        // On Linux the desktop session often has the user's own PATH.
        all.extend(std::env::var_os("PATH").iter().flat_map(std::env::split_paths).filter(|dir| dir.is_absolute()).map(|dir| dir.join(name)));
    }
    all.into_iter().find(|p| p.is_file())
}

/// The usual install folders, then the newest copy inside the Claude desktop app.
pub fn find(ctx: &Ctx) -> Option<PathBuf> {
    if let Some(found) = usual(ctx, "claude", &[".local/bin", ".claude/local"]) {
        return Some(found);
    }
    const APP: &str = if cfg!(target_os = "macos") { "claude.app/Contents/MacOS/claude" } else { "claude" };
    newest(&ctx.desktop.join("claude-code")).into_iter().find_map(|version| {
        // The app sits in the version folder or one folder below it.
        std::iter::once(version.clone()).chain(newest(&version)).map(|d| d.join(APP)).find(|p| p.is_file())
    })
}

/// Finds `claude` and keeps `<tools>/claude` on it. Claude deletes old versions, so only the link is ever stored.
pub fn link(ctx: &Ctx) -> Option<PathBuf> {
    find(ctx).map(|found| keep(ctx, "claude", found))
}

/// Points `<tools>/name` at `found`.
pub fn keep(ctx: &Ctx, name: &str, found: PathBuf) -> PathBuf {
    let link = ctx.tools.join(name);
    if std::fs::read_link(&link).ok().as_ref() != Some(&found) {
        if let Err(e) = super::plugin::point(&found, &link) {
            (ctx.log)(&format!("review: cannot link {name}: {e}"));
        }
    }
    found
}

/// `loggedIn` of `claude auth status --json`, and no other field. The output is never logged.
pub async fn signed_in(claude: &Path) -> Option<bool> {
    static KEPT: Kept<Option<bool>> = Kept::new();
    if let Some(value) = KEPT.get(claude) {
        return value;
    }
    let mut cmd = Command::new(claude);
    cmd.args(["auth", "status", "--json"]);
    let value = output(cmd, None, AUTH_LIMIT).await.ok().and_then(|(_, out)| {
        serde_json::from_slice::<serde_json::Value>(&out).ok()?.get("loggedIn")?.as_bool()
    });
    KEPT.put(claude, value);
    value
}
