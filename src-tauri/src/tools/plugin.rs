//! The installed package and the Claude plugin made from it.
//! `<tools>/lydra-app` is Lydra's own local marketplace; the versions lie inside it, because a marketplace names no
//! folder outside itself. `<tools>/retro` is a link to them, so `<tools>/retro/current` holds.
use super::{claude_cli, Ctx};
use crate::claude::write_bytes_atomic;
use serde_json::{json, Value};
use std::path::{Component, Path};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tokio::process::Command;

pub const ID: &str = "retro@lydra-app";
const MARKET: &str = "lydra-app";
const NAME: &str = "retro";
const LIMIT: Duration = Duration::from_secs(120);

/// Replaces the link `at` in one step.
pub fn point(to: &Path, at: &Path) -> Result<(), String> {
    let tmp = at.with_extension("new-link");
    let _ = std::fs::remove_file(&tmp);
    std::os::unix::fs::symlink(to, &tmp)
        .and_then(|()| std::fs::rename(&tmp, at))
        .map_err(|e| format!("{:?}", e.kind()))
}

/// Copies a folder: files with their modes, links as links. A link that leaves the folder is refused.
pub fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let (source, target, kind) = (entry.path(), to.join(entry.file_name()), entry.file_type()?);
        if kind.is_dir() {
            copy_tree(&source, &target)?;
        } else if kind.is_symlink() {
            let link = std::fs::read_link(&source)?;
            if !link.components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir)) {
                return Err(std::io::Error::other("a link leaves its folder"));
            }
            std::os::unix::fs::symlink(link, &target)?;
        } else {
            std::fs::copy(&source, &target)?;
        }
    }
    Ok(())
}

/// The version `current` points at, when its folder is complete enough to start.
pub fn version(ctx: &Ctx) -> Option<String> {
    let current = ctx.tools.join(NAME).join("current");
    let target = std::fs::read_link(&current).ok()?;
    current.join("retro.sh").is_file().then(|| target.file_name()?.to_str().map(String::from))?
}

/// Makes `folder` the installed package as `version`: copy to a temporary name, rename, switch the link in one step.
/// An update changes no hub job: the job and the hook call `<tools>/retro.sh`.
// The signed download calls this; until it exists, nothing in the app does.
#[allow(dead_code)]
pub fn adopt(ctx: &Ctx, folder: &Path, version: &str) -> Result<(), String> {
    let good = !version.is_empty() && !version.starts_with('.') && version.chars().all(|c| c.is_ascii_alphanumeric() || ".-".contains(c));
    if !good || version == "current" {
        return Err("That is not a version number.".into());
    }
    let fail = |e: std::io::Error| format!("Lydra could not install Retro ({:?}).", e.kind());
    let versions = ctx.tools.join(MARKET).join(NAME);
    std::fs::create_dir_all(&versions).map_err(fail)?;
    let target = versions.join(version);
    // A version that is there stays as it is: a run can be using it.
    if !target.exists() {
        let tmp = versions.join(format!(".new-{version}"));
        if tmp.exists() {
            std::fs::remove_dir_all(&tmp).map_err(fail)?;
        }
        copy_tree(folder, &tmp).and_then(|()| std::fs::rename(&tmp, &target)).map_err(fail)?;
    }
    point(Path::new(version), &versions.join("current"))?;
    let alias = ctx.tools.join(NAME);
    if std::fs::symlink_metadata(&alias).is_err() {
        point(&Path::new(MARKET).join(NAME), &alias)?;
    }
    write_wrapper(ctx)?;
    write_marketplace(ctx, version)
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    write_bytes_atomic(text.as_bytes(), filetime::FileTime::now(), path).map_err(|e| format!("Lydra could not write a file ({:?}).", e.kind()))
}

/// The stable `<tools>/retro.sh` the hub job, the hook and the app call.
fn write_wrapper(ctx: &Ctx) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let tools = ctx.tools.to_str().ok_or("Lydra's folder has a name it can't use.")?.replace('\'', r"'\''");
    let path = ctx.tools.join("retro.sh");
    write(&path, &format!("#!/bin/sh\nLYDRA_TOOLS='{tools}'\nexport LYDRA_TOOLS\nexec \"$LYDRA_TOOLS/retro/current/retro.sh\" \"$@\"\n"))?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700)).map_err(|e| format!("{:?}", e.kind()))
}

fn write_marketplace(ctx: &Ctx, version: &str) -> Result<(), String> {
    let dir = ctx.tools.join(MARKET).join(".claude-plugin");
    std::fs::create_dir_all(&dir).map_err(|e| format!("{:?}", e.kind()))?;
    let list = json!({ "name": MARKET, "owner": { "name": "Lydra" },
        "plugins": [{ "name": NAME, "source": format!("./{NAME}/{version}"), "version": version }] });
    write(&dir.join("marketplace.json"), &format!("{list:#}\n"))
}

async fn claude(claude: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let mut cmd = Command::new(claude);
    cmd.arg("plugin").args(args);
    match claude_cli::output(cmd, None, LIMIT).await {
        Ok((Some(0), out)) => Ok(out),
        _ => Err(format!("Claude could not {} the Retro plugin.", args[0].replace("marketplace", "add"))),
    }
}

pub struct Installed {
    pub enabled: bool,
    pub version: Option<String>,
}

/// Ours only: `retro` from another marketplace is a separate thing.
pub async fn installed(command: &Path) -> Result<Option<Installed>, String> {
    let out = claude(command, &["list", "--json"]).await?;
    let list: Vec<Value> = serde_json::from_slice(&out).map_err(|_| "Claude's plugin list could not be read.")?;
    Ok(list.iter().find(|p| p["id"] == ID).map(|p| Installed {
        enabled: p["enabled"].as_bool().unwrap_or(false),
        version: p["version"].as_str().map(String::from),
    }))
}

/// When the plugin was last seen on. The view asks every few seconds, and Claude's list takes over half a second.
static SEEN_ON: Mutex<Option<Instant>> = Mutex::new(None);
const SEEN_KEPT: Duration = Duration::from_secs(60);

/// True when the plugin is off or gone, at most a minute late. A list that cannot be read says nothing.
pub async fn is_off(command: &Path) -> bool {
    if SEEN_ON.lock().unwrap().is_some_and(|t| t.elapsed() < SEEN_KEPT) {
        return false;
    }
    let Ok(found) = installed(command).await else { return false };
    let on = found.is_some_and(|p| p.enabled);
    *SEEN_ON.lock().unwrap() = on.then(Instant::now);
    !on
}

/// Installed, on the current version and enabled.
pub async fn on(ctx: &Ctx, command: &Path, version: &str) -> Result<(), String> {
    write_marketplace(ctx, version)?;
    let folder = ctx.tools.join(MARKET);
    let folder = folder.to_str().ok_or("Lydra's folder has a name it can't use.")?;
    // `update` fails for a marketplace Claude does not know yet.
    if claude(command, &["marketplace", "update", MARKET]).await.is_err() {
        claude(command, &["marketplace", "add", folder]).await?;
    }
    match installed(command).await? {
        None => {
            claude(command, &["install", ID]).await?;
        }
        Some(p) => {
            if p.version.as_deref() != Some(version) {
                claude(command, &["update", ID]).await?;
            }
            if !p.enabled {
                claude(command, &["enable", ID]).await?;
            }
        }
    }
    write(&ctx.tools.join(ADDED), "")
}

/// Written once Claude has the plugin. Without it (turned on for ChatGPT before `claude` was installed) a missing
/// plugin says nothing about what the user wants.
const ADDED: &str = "plugin-added";

pub fn added(ctx: &Ctx) -> bool {
    ctx.tools.join(ADDED).exists()
}

/// Gives a `claude` that arrived after Retro was turned on its plugin. Tried once a minute at most.
pub async fn add_late(ctx: &Ctx, command: &Path, version: &str) {
    static TRIED: claude_cli::Kept<()> = claude_cli::Kept::new();
    if TRIED.get(command).is_none() {
        TRIED.put(command, ());
        if let Err(e) = on(ctx, command, version).await {
            (ctx.log)(&format!("review: {e}"));
        }
    }
}

/// Drops the marker: a plugin that Lydra removed, or that the user did, is added afresh next time.
pub fn forget(ctx: &Ctx) {
    let _ = std::fs::remove_file(ctx.tools.join(ADDED));
}

pub async fn off(ctx: &Ctx, command: &Path) -> Result<(), String> {
    forget(ctx);
    *SEEN_ON.lock().unwrap() = None;
    if installed(command).await?.is_some_and(|p| p.enabled) {
        claude(command, &["disable", ID]).await?;
    }
    Ok(())
}
