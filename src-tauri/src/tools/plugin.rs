//! Lydra's own local marketplace, `<tools>/lydra-app`, and the calls to `claude plugin`. A package lies in
//! `<tools>/lydra-app/<tool>/<version>`: a marketplace names no folder outside itself. `current` links to the newest.
use super::{claude_cli, fetch, Ctx, CHANGING};
use crate::claude::write_bytes_atomic;
use serde_json::{json, Value};
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};
use tokio::process::Command;

pub const BAND: &str = "lydra-band";
pub const RETRO: &str = "retro";
const MARKET: &str = "lydra-app";
const LIMIT: Duration = Duration::from_secs(120);
/// Longer than a review may run, so a version that is this long out of use has no run left.
const UNUSED: Duration = Duration::from_secs(3 * 24 * 3600);

pub fn name(tool: &str) -> &'static str {
    if tool == BAND { "Lydra Band" } else { "Retro" }
}

/// The id in Claude of the copy that Lydra installs.
pub fn id(tool: &str) -> String {
    format!("{tool}@{MARKET}")
}

pub fn kind(e: &std::io::Error) -> String {
    format!("{:?}", e.kind())
}

/// Replaces the link `at` in one step.
pub fn point(to: &Path, at: &Path) -> Result<(), String> {
    let tmp = at.with_extension("new-link");
    let _ = std::fs::remove_file(&tmp);
    std::os::unix::fs::symlink(to, &tmp).and_then(|()| std::fs::rename(&tmp, at)).map_err(|e| kind(&e))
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

fn versions(ctx: &Ctx, tool: &str) -> PathBuf {
    ctx.tools.join(MARKET).join(tool)
}

/// The version that `current` points at, when its package is there.
pub fn version(ctx: &Ctx, tool: &str) -> Option<String> {
    let current = versions(ctx, tool).join("current");
    let target = std::fs::read_link(&current).ok()?;
    current.join(".claude-plugin/plugin.json").is_file().then(|| target.to_str().map(String::from))?
}

/// Makes `folder` the current package: one move, then the link in one step. An update changes no hub job: the job
/// and the hook call `<tools>/retro.sh`.
fn adopt(ctx: &Ctx, tool: &str, folder: &Path, new: &str) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("Lydra could not install {} ({}).", name(tool), kind(&e));
    let all = versions(ctx, tool);
    std::fs::create_dir_all(&all).map_err(fail)?;
    let target = all.join(new);
    // A version that is there stays as it is: a run can be using it.
    if !target.exists() {
        std::fs::rename(folder, &target).map_err(fail)?;
    }
    let before = version(ctx, tool);
    point(Path::new(new), &all.join("current"))?;
    if tool == RETRO {
        write_wrapper(ctx)?;
    }
    write_marketplace(ctx)?;
    if let Some(before) = before.filter(|v| v != new) {
        prune(ctx, tool, &all, new, &before);
    }
    Ok(())
}

/// Keeps the current version and the one before it. That one replaced the others when it came: only when that is
/// long ago can no run of theirs be going.
fn prune(ctx: &Ctx, tool: &str, all: &Path, new: &str, before: &str) {
    let came = std::fs::symlink_metadata(all.join(before)).and_then(|m| m.created().or_else(|_| m.modified()));
    if !came.is_ok_and(|t| SystemTime::now().duration_since(t).is_ok_and(|age| age > UNUSED)) {
        return;
    }
    for entry in std::fs::read_dir(all).into_iter().flatten().flatten() {
        if ![new, before, "current"].iter().any(|keep| entry.file_name() == *keep) {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
    if tool == RETRO {
        fetch::prune_python(ctx, &[all.join(new), all.join(before)]);
    }
}

/// One download at a time: they share a folder. Taken before `CHANGING`, never inside it, so turning a tool off
/// waits for no download.
static FETCHING: tauri::async_runtime::Mutex<()> = tauri::async_runtime::Mutex::const_new(());

/// Downloads the listed version and makes it the current one. A failure leaves the working version.
pub async fn download(ctx: &Ctx, tool: &'static str, entry: &fetch::Entry) -> Result<(), String> {
    let _one = FETCHING.lock().await;
    // Another pass may have brought it, or a newer one, while this one waited.
    let have = version(ctx, tool).and_then(|v| semver::Version::parse(&v).ok());
    if have.is_some_and(|have| have >= entry.version) {
        return Ok(());
    }
    fetch_and_adopt(ctx, tool, entry).await
}

async fn fetch_and_adopt(ctx: &Ctx, tool: &'static str, entry: &fetch::Entry) -> Result<(), String> {
    let folder = fetch::package(ctx, tool, name(tool), entry).await?;
    if tool == RETRO {
        fetch::python(ctx, &folder).await?;
    }
    let _change = CHANGING.lock().await;
    adopt(ctx, tool, &folder, &entry.version.to_string())
}

/// Downloads the tool when it is not here.
pub async fn ensure(ctx: &Ctx, tool: &'static str) -> Result<(), String> {
    // Lydra Band has no second part, so it waits for no download of Retro.
    if tool == BAND && version(ctx, tool).is_some() {
        return Ok(());
    }
    let _one = FETCHING.lock().await;
    if version(ctx, tool).is_some() {
        if tool == RETRO {
            // Moved to another kind of computer: the package is here, its Python is not.
            fetch::python(ctx, &versions(ctx, tool).join("current")).await?;
        }
        return Ok(());
    }
    let list = fetch::list(&ctx.source).await?;
    let entry = fetch::newer(&list, tool, None, &ctx.app).ok_or_else(|| format!("{} needs a newer Lydra. Update Lydra first.", name(tool)))?;
    fetch_and_adopt(ctx, tool, entry).await
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    write_bytes_atomic(text.as_bytes(), filetime::FileTime::now(), path).map_err(|e| format!("Lydra could not write a file ({}).", kind(&e)))
}

/// The stable `<tools>/retro.sh` the hub job, the hook and the app call.
fn write_wrapper(ctx: &Ctx) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let tools = ctx.tools.to_str().ok_or("Lydra's folder has a name it can't use.")?.replace('\'', r"'\''");
    let path = ctx.tools.join("retro.sh");
    write(&path, &format!("#!/bin/sh\nLYDRA_TOOLS='{tools}'\nexport LYDRA_TOOLS\nexec \"$LYDRA_TOOLS/{MARKET}/{RETRO}/current/retro.sh\" \"$@\"\n"))?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700)).map_err(|e| kind(&e))
}

/// Lists the current version of each tool that is here.
pub fn write_marketplace(ctx: &Ctx) -> Result<(), String> {
    let dir = ctx.tools.join(MARKET).join(".claude-plugin");
    std::fs::create_dir_all(&dir).map_err(|e| kind(&e))?;
    let plugins: Vec<Value> = [BAND, RETRO]
        .iter()
        .filter_map(|tool| version(ctx, tool).map(|v| json!({ "name": tool, "source": format!("./{tool}/{v}"), "version": v })))
        .collect();
    write(&dir.join("marketplace.json"), &format!("{:#}\n", json!({ "name": MARKET, "owner": { "name": "Lydra" }, "plugins": plugins })))
}

/// `what`: whose change failed, for the sentence the user reads.
async fn claude(claude: &Path, args: &[&str], what: &str) -> Result<Vec<u8>, String> {
    let mut cmd = Command::new(claude);
    cmd.arg("plugin").args(args);
    match claude_cli::output(cmd, None, LIMIT).await {
        Ok((Some(0), out)) => Ok(out),
        _ => Err(format!("Claude could not {} the {what} plugin.", args[0].replace("marketplace", "add"))),
    }
}

#[derive(Clone)]
pub struct Installed {
    pub id: String,
    pub enabled: bool,
    pub version: Option<String>,
}

/// The plugins in the user's own scope. A copy in one project's scope is that project's.
pub async fn all(command: &Path, what: &str) -> Result<Vec<Installed>, String> {
    let out = claude(command, &["list", "--json"], what).await?;
    let list: Vec<Value> = serde_json::from_slice(&out).map_err(|_| "Claude's plugin list could not be read.")?;
    Ok(list
        .iter()
        .filter(|p| p["scope"].as_str().is_none_or(|s| s == "user"))
        .filter_map(|p| {
            Some(Installed { id: p["id"].as_str()?.into(), enabled: p["enabled"].as_bool().unwrap_or(false), version: p["version"].as_str().map(String::from) })
        })
        .collect())
}

/// Ours only: the same tool from another marketplace is a separate thing.
pub async fn installed(command: &Path, tool: &str) -> Result<Option<Installed>, String> {
    let ours = id(tool);
    Ok(all(command, name(tool)).await?.into_iter().find(|p| p.id == ours))
}

/// When the Retro plugin was last seen on. The view asks every few seconds, and Claude's list takes over half a second.
static SEEN_ON: Mutex<Option<Instant>> = Mutex::new(None);
const SEEN_KEPT: Duration = Duration::from_secs(60);

/// True when the Retro plugin is off or gone, at most a minute late. A list that cannot be read says nothing.
pub async fn is_off(command: &Path) -> bool {
    if SEEN_ON.lock().unwrap().is_some_and(|t| t.elapsed() < SEEN_KEPT) {
        return false;
    }
    let Ok(found) = installed(command, RETRO).await else { return false };
    let on = found.is_some_and(|p| p.enabled);
    *SEEN_ON.lock().unwrap() = on.then(Instant::now);
    !on
}

/// Brings the installed plugin `id` to its marketplace's version. It keeps its options and stays on or off.
pub async fn update(command: &Path, id: &str, what: &str) -> Result<(), String> {
    let market = id.rsplit_once('@').map_or(id, |(_, m)| m);
    claude(command, &["marketplace", "update", market], what).await?;
    claude(command, &["update", id], what).await.map(drop)
}

/// Turns a plugin that is there on or off.
pub async fn switch(command: &Path, id: &str, on: bool, what: &str) -> Result<(), String> {
    claude(command, &[if on { "enable" } else { "disable" }, id], what).await.map(drop)
}

/// Installed, on the current version and enabled.
pub async fn on(ctx: &Ctx, command: &Path, tool: &str) -> Result<(), String> {
    let (id, what) = (id(tool), name(tool));
    write_marketplace(ctx)?;
    let folder = ctx.tools.join(MARKET);
    let folder = folder.to_str().ok_or("Lydra's folder has a name it can't use.")?;
    // `update` fails for a marketplace Claude does not know yet.
    if claude(command, &["marketplace", "update", MARKET], what).await.is_err() {
        claude(command, &["marketplace", "add", folder], what).await?;
    }
    match installed(command, tool).await? {
        None => {
            claude(command, &["install", &id], what).await?;
        }
        Some(p) => {
            if p.version != version(ctx, tool) {
                claude(command, &["update", &id], what).await?;
            }
            if !p.enabled {
                switch(command, &id, true, what).await?;
            }
        }
    }
    if tool == RETRO {
        write(&ctx.tools.join(ADDED), "")?;
    }
    Ok(())
}

/// Written once Claude has the Retro plugin. Without it (turned on for ChatGPT before `claude` was installed) a
/// missing plugin says nothing about what the user wants.
const ADDED: &str = "plugin-added";

pub fn added(ctx: &Ctx) -> bool {
    ctx.tools.join(ADDED).exists()
}

/// Gives a `claude` that arrived after Retro was turned on its plugin. Tried once a minute at most.
pub async fn add_late(ctx: &Ctx, command: &Path) {
    static TRIED: claude_cli::Kept<()> = claude_cli::Kept::new();
    if TRIED.get(command).is_none() {
        TRIED.put(command, ());
        if let Err(e) = on(ctx, command, RETRO).await {
            (ctx.log)(&format!("review: {e}"));
        }
    }
}

/// Drops the marker: a plugin that Lydra removed, or that the user did, is added afresh next time.
pub fn forget(ctx: &Ctx) {
    let _ = std::fs::remove_file(ctx.tools.join(ADDED));
}

/// Turns the Retro plugin off.
pub async fn off(ctx: &Ctx, command: &Path) -> Result<(), String> {
    forget(ctx);
    *SEEN_ON.lock().unwrap() = None;
    if installed(command, RETRO).await?.is_some_and(|p| p.enabled) {
        switch(command, &id(RETRO), false, name(RETRO)).await?;
    }
    Ok(())
}
