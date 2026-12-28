//! Built-in tools. Today one: Retro (macOS). The window calls `review`; only the package's script reads or
//! writes the review's files, and the hub job `retro` is the only owner of on and off.
#[cfg(target_os = "macos")]
mod claude_cli;
#[cfg(target_os = "macos")]
mod codex_cli;
#[cfg(target_os = "macos")]
mod plugin;
#[cfg(target_os = "macos")]
mod review;
#[cfg(target_os = "macos")]
mod takeover;

use serde::Deserialize;
use serde_json::Value;
use tauri::AppHandle;

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub enum Op {
    View,
    Models,
    Preview,
    Set { patch: Value },
    Note { id: String, words: String, by: String },
    Drop { id: String, by: String },
    Undo { id: String, by: String },
    Apply { id: String, by: String },
    Run { mode: String },
    Stop,
    Schedule { time: String },
    Enable { patch: Option<Value>, time: Option<String> },
    Disable,
    TakeOver,
}

#[cfg(target_os = "macos")]
pub(crate) use review::{CLAUDE_MODELS, TIME};

/// `review` without the publish, for `setup`.
#[cfg(target_os = "macos")]
pub(crate) async fn run(app: &AppHandle, op: Op) -> Result<Value, String> {
    review::run(&mac::context(app)?, &crate::hub_view::local_client, op).await
}

/// The models of the ChatGPT plan, None when unknown. A failed read is kept too: every view asks, and `codex` must
/// not start more than once a minute for it.
#[cfg(target_os = "macos")]
pub(crate) async fn codex_models(app: &AppHandle) -> Option<Vec<Value>> {
    static TRIED: claude_cli::Kept<Option<Vec<Value>>> = claude_cli::Kept::new();
    let codex = codex_cli::link(&mac::context(app).ok()?)?;
    if let Some(value) = TRIED.get(&codex) {
        return value;
    }
    let value = codex_cli::models(&codex).await;
    TRIED.put(&codex, value.clone());
    value
}

/// Whether `codex` is signed in, None when it is missing or does not say. Kept, as the models are.
#[cfg(target_os = "macos")]
pub(crate) async fn codex_signed_in(app: &AppHandle) -> Option<bool> {
    static TRIED: claude_cli::Kept<Option<bool>> = claude_cli::Kept::new();
    let codex = codex_cli::link(&mac::context(app).ok()?)?;
    if let Some(value) = TRIED.get(&codex) {
        return value;
    }
    let value = codex_cli::signed_in(&codex).await;
    TRIED.put(&codex, value);
    value
}

#[cfg(target_os = "macos")]
pub(crate) use codex_cli::sol as codex_sol;

#[tauri::command]
pub async fn review(app: AppHandle, op: Op) -> Result<Value, String> {
    #[cfg(target_os = "macos")]
    {
        let looked = matches!(op, Op::View);
        let out = run(&app, op).await?;
        if looked {
            let view = out.clone();
            tauri::async_runtime::spawn(async move { crate::setup::publish(&app, view).await });
        }
        Ok(out)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = app;
        match op {
            Op::View => Ok(serde_json::json!({ "state": "unsupported", "problem": null, "version": null, "time": null,
                "nextRunAt": null, "brands": { "claude": { "signedIn": null, "problem": null },
                "chatgpt": { "signedIn": null, "problem": null } }, "older": null, "data": null })),
            _ => Err("Retro works on macOS only.".into()),
        }
    }
}

/// Every folder and program the tool code touches, so nothing below asks the system on its own.
#[cfg(target_os = "macos")]
pub struct Ctx {
    /// `<app data>/tools`.
    pub tools: std::path::PathBuf,
    pub home: std::path::PathBuf,
    pub claude_config: std::path::PathBuf,
    /// The Claude desktop app's data folder.
    pub desktop: std::path::PathBuf,
    pub launchctl: std::path::PathBuf,
    /// Look for `claude` and `codex` outside the home folder too. Never in a development build.
    pub system_claude: bool,
    /// The real user's home, set in a development build only: nothing under it may be used.
    pub forbidden: Option<std::path::PathBuf>,
    pub log: Box<dyn Fn(&str) + Send + Sync>,
}

#[cfg(target_os = "macos")]
mod mac {
    use super::Ctx;
    use crate::state::AppState;
    use std::os::unix::fs::MetadataExt;
    use std::path::{Path, PathBuf};
    use tauri::{AppHandle, Manager};

    /// The home entry of the password database: `HOME` can be changed, this cannot.
    #[cfg(debug_assertions)]
    fn real_home() -> Option<PathBuf> {
        use std::os::unix::ffi::OsStrExt;
        // SAFETY: getpwuid returns null or a record that lives until the next call; it is copied at once.
        let dir = unsafe {
            let p = libc::getpwuid(libc::getuid());
            if p.is_null() || (*p).pw_dir.is_null() {
                return None;
            }
            std::ffi::OsStr::from_bytes(std::ffi::CStr::from_ptr((*p).pw_dir).to_bytes()).to_owned()
        };
        Some(dir.into())
    }

    /// True when `dir` is surely not `home` or inside it. Compares files, not names, so a link, another letter case
    /// or `/System/Volumes/Data` does not pass. A folder that cannot be resolved does not pass either.
    pub fn outside(dir: &Path, home: &Path) -> bool {
        let id = |p: &Path| std::fs::metadata(p).map(|m| (m.dev(), m.ino()));
        let (Ok(home), Ok(real)) = (id(home), std::fs::canonicalize(dir)) else { return false };
        dir.is_absolute() && real.ancestors().all(|a| id(a).is_ok_and(|a| a != home))
    }

    /// A development build works only when every folder it could change is a scratch folder.
    #[cfg(debug_assertions)]
    fn scratch() -> Result<(PathBuf, PathBuf), String> {
        let refuse = || "A development build needs scratch folders in HOME, CLAUDE_CONFIG_DIR, LYDRA_HOME and LYDRA_TOOLS_DIR.".to_string();
        let real = real_home().ok_or_else(refuse)?;
        let mut tools = PathBuf::new();
        for name in ["HOME", "CLAUDE_CONFIG_DIR", "LYDRA_HOME", "LYDRA_TOOLS_DIR"] {
            let dir = PathBuf::from(std::env::var_os(name).ok_or_else(refuse)?);
            if !outside(&dir, &real) {
                return Err(refuse());
            }
            tools = dir;
        }
        Ok((tools, real))
    }

    pub fn context(app: &AppHandle) -> Result<Ctx, String> {
        #[cfg(debug_assertions)]
        let (tools, launchctl, system_claude, forbidden) = {
            let (tools, real) = scratch()?;
            // The real launchd is never asked from a development build.
            (tools, std::env::var_os("RETRO_LAUNCHCTL").map_or_else(|| "/usr/bin/false".into(), PathBuf::from), false, Some(real))
        };
        #[cfg(not(debug_assertions))]
        let (tools, launchctl, system_claude, forbidden) = (
            app.path().app_data_dir().map_err(|_| "Lydra has no data folder.")?.join("tools"),
            PathBuf::from("/bin/launchctl"),
            true,
            None,
        );
        let home = app.path().home_dir().map_err(|_| "Lydra has no home folder.")?;
        let log = app.clone();
        Ok(Ctx {
            claude_config: crate::state::claude_config_dir(&home),
            desktop: app.path().data_dir().map_err(|_| "Lydra has no data folder.")?.join("Claude"),
            tools,
            home,
            launchctl,
            system_claude,
            forbidden,
            log: Box::new(move |m| log.state::<AppState>().log(m)),
        })
    }
}
