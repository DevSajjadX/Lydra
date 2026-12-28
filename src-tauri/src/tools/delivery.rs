//! Installs the built-in tools and keeps them up to date, each on its own version. On and off are read from Claude
//! and the hub, never from Lydra's settings: `tools_wanted` only lists installs the user asked for that are not done.
//! A pass turns nothing on that the user did not ask for.
use super::plugin::{self, Installed, BAND, RETRO};
use super::review::{self, Hub};
use super::{claude_cli, fetch, Ctx, CHANGING};
use crate::settings::{self, Settings};
use crate::state::AppState;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Manager};

const NO_CLAUDE: &str = "Lydra Band needs Claude Code.";
const EVERY: Duration = Duration::from_secs(6 * 3600);
/// How often an install that waits (no internet, no `claude`, no hub) is tried again.
const RETRY: Duration = Duration::from_secs(600);
const TICK: Duration = Duration::from_secs(20);

/// The list as last read.
static LIST: Mutex<Option<fetch::List>> = Mutex::new(None);
/// Why the last try for a tool failed.
static PROBLEMS: Mutex<BTreeMap<&'static str, String>> = Mutex::new(BTreeMap::new());
/// The tools an install or update runs for. One can stand twice: an install and an update overlap.
static WORKING: Mutex<Vec<&'static str>> = Mutex::new(vec![]);
/// Retro's install failed because lydrad did not answer: it goes on once lydrad does.
static NO_HUB: AtomicBool = AtomicBool::new(false);
static BAND_SEEN: claude_cli::Kept<Result<Option<Installed>, String>> = claude_cli::Kept::new();

/// `Err` for a name that is no built-in tool.
pub fn known(tool: &str) -> Result<&'static str, String> {
    [BAND, RETRO].into_iter().find(|t| *t == tool).ok_or_else(|| "That is not a built-in tool.".into())
}

/// Every copy of Lydra Band, wherever the user has it from, also under its old name. The one to keep comes first:
/// one that is on, then Lydra's own, then the new name.
async fn bands(command: &Path) -> Result<Vec<Installed>, String> {
    let mut all = plugin::all(command, plugin::name(BAND)).await?;
    all.retain(|p| p.id.starts_with("lydra-band@") || p.id.starts_with("usage-band@"));
    all.sort_by_key(|p| std::cmp::Reverse((p.enabled, p.id == plugin::id(BAND), p.id.starts_with("lydra-band@"))));
    Ok(all)
}

async fn band_seen(command: &Path) -> Result<Option<Installed>, String> {
    if let Some(seen) = BAND_SEEN.get(command) {
        return seen;
    }
    let now = bands(command).await.map(|all| all.into_iter().next());
    BAND_SEEN.put(command, now.clone());
    now
}

async fn bands_off(command: &Path, all: &[Installed]) -> Result<(), String> {
    for p in all.iter().filter(|p| p.enabled) {
        plugin::switch(command, &p.id, false, plugin::name(BAND)).await?;
    }
    Ok(())
}

/// Installs Lydra Band, or turns on the copy that is there. Two copies that are on would draw two bands.
async fn install_band(ctx: &Ctx, still: impl Fn() -> bool) -> Result<(), String> {
    let claude = claude_cli::find(ctx).ok_or(NO_CLAUDE)?;
    let ours = |all: &[Installed]| all.first().is_none_or(|p| p.id == plugin::id(BAND));
    if ours(&bands(&claude).await?) {
        plugin::ensure(ctx, BAND).await?;
    }
    let _one = CHANGING.lock().await;
    if !still() {
        return Ok(());
    }
    let all = bands(&claude).await?;
    if ours(&all) {
        plugin::on(ctx, &claude, BAND).await?;
    } else if !all[0].enabled {
        plugin::switch(&claude, &all[0].id, true, plugin::name(BAND)).await?;
    }
    bands_off(&claude, all.get(1..).unwrap_or_default()).await
}

/// Only a copy that is on gets updates. One from another marketplace is updated from there.
async fn update_band(ctx: &Ctx, list: &fetch::List) -> Result<(), String> {
    let Some(claude) = claude_cli::find(ctx) else { return Ok(()) };
    let Some(p) = bands(&claude).await?.into_iter().next().filter(|p| p.enabled) else { return Ok(()) };
    let ours = p.id == plugin::id(BAND);
    let have = if ours { plugin::version(ctx, BAND) } else { p.version.clone() };
    let newer = fetch::newer(list, BAND, have.as_deref(), &ctx.app);
    if let (true, Some(entry)) = (ours, newer) {
        plugin::download(ctx, BAND, entry).await?;
    }
    // Ours also when the package came before and Claude's own update failed then.
    let behind = if ours { p.version != plugin::version(ctx, BAND) } else { newer.is_some() };
    if behind { tell_claude(ctx, &claude, &p.id, BAND).await } else { Ok(()) }
}

/// Claude's own copy follows. Lydra's marketplace is written again, in case that failed after a download.
async fn tell_claude(ctx: &Ctx, claude: &Path, id: &str, tool: &str) -> Result<(), String> {
    let _one = CHANGING.lock().await;
    if id == plugin::id(tool) {
        plugin::write_marketplace(ctx)?;
    }
    plugin::update(claude, id, plugin::name(tool)).await
}

/// Only a Retro that is on gets updates. A run that is going on keeps the version it started with.
async fn update_retro<H: Hub>(ctx: &Ctx, hub: &H, list: &fetch::List) -> Result<(), String> {
    let Some(have) = plugin::version(ctx, RETRO) else { return Ok(()) };
    if !review::enabled(ctx, hub).await? {
        return Ok(());
    }
    match fetch::newer(list, RETRO, Some(&have), &ctx.app) {
        Some(entry) => plugin::download(ctx, RETRO, entry).await?,
        None => plugin::ensure(ctx, RETRO).await?,
    }
    let Some(claude) = claude_cli::find(ctx) else { return Ok(()) };
    match plugin::installed(&claude, RETRO).await? {
        Some(p) if p.enabled && p.version != plugin::version(ctx, RETRO) => tell_claude(ctx, &claude, &p.id, RETRO).await,
        _ => Ok(()),
    }
}

fn settings(app: &AppHandle) -> Settings {
    app.state::<AppState>().settings.lock().unwrap().clone()
}

fn save(app: &AppHandle, change: impl FnOnce(&mut Settings)) -> Result<(), String> {
    let state = app.state::<AppState>();
    let mut held = state.settings.lock().unwrap();
    let mut next = held.clone();
    change(&mut next);
    if next != *held {
        settings::save(&state.settings_path, &next).map_err(|e| e.to_string())?;
        *held = next;
    }
    Ok(())
}

fn want(app: &AppHandle, tool: &'static str, on: bool) -> Result<(), String> {
    PROBLEMS.lock().unwrap().remove(tool);
    save(app, |s| {
        s.tools_wanted.retain(|t| t != tool);
        if on {
            s.tools_wanted.push(tool.into());
        }
    })
}

fn wanted(app: &AppHandle, tool: &str) -> bool {
    settings(app).tools_wanted.iter().any(|t| t == tool)
}

/// Shows `tool` as being worked on for as long as it lives.
struct Working(&'static str);

impl Working {
    fn on(tool: &'static str) -> Self {
        WORKING.lock().unwrap().push(tool);
        Working(tool)
    }
}

impl Drop for Working {
    fn drop(&mut self) {
        let mut all = WORKING.lock().unwrap();
        if let Some(i) = all.iter().position(|t| *t == self.0) {
            all.swap_remove(i);
        }
    }
}

fn note(ctx: &Ctx, tool: &'static str, result: &Result<(), String>) {
    let mut all = PROBLEMS.lock().unwrap();
    match result {
        Ok(()) => drop(all.remove(tool)),
        Err(e) => {
            if all.insert(tool, e.clone()).as_ref() != Some(e) {
                (ctx.log)(&format!("{tool}: {e}"));
            }
        }
    }
}

async fn hub_answers(ctx: &Ctx) -> bool {
    match crate::hub_view::local_client() {
        Ok(hub) => review::enabled(ctx, &hub).await.is_ok(),
        Err(_) => false,
    }
}

/// Finishes the installs that wait.
async fn install(app: &AppHandle, ctx: &Ctx) {
    for tool in [BAND, RETRO] {
        if !wanted(app, tool) {
            continue;
        }
        let shown = Working::on(tool);
        let done = match tool {
            BAND => install_band(ctx, || wanted(app, tool)).await,
            _ => match crate::hub_view::local_client() {
                Ok(hub) => review::install(ctx, &hub, || wanted(app, tool)).await,
                Err(e) => Err(e),
            },
        };
        BAND_SEEN.clear();
        if tool == RETRO {
            NO_HUB.store(done.is_err() && !hub_answers(ctx).await, Ordering::SeqCst);
        }
        // Turned off while it ran: nothing is left to report.
        if !wanted(app, tool) {
            continue;
        }
        if done.is_ok() {
            if let Err(e) = save(app, |s| s.tools_wanted.retain(|t| t != tool)) {
                (ctx.log)(&format!("{tool}: {e}"));
            }
        }
        note(ctx, tool, &done);
        drop(shown);
        if done.is_ok() {
            freshen(app, tool);
        }
    }
}

/// A tool that was here before is turned on at its old version: the newest follows at once.
pub fn freshen(app: &AppHandle, tool: &'static str) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let Ok(ctx) = super::place::context(&app) else { return };
        // Without the list the next pass does it.
        if let Ok(list) = read_list(&ctx).await {
            let _ = update(&app, &ctx, &list, Some(tool)).await;
        }
    });
}

async fn read_list(ctx: &Ctx) -> Result<fetch::List, String> {
    let list = fetch::list(&ctx.source).await?;
    *LIST.lock().unwrap() = Some(list.clone());
    Ok(list)
}

/// Whether the tool is on. A tool that cannot be asked counts as on, so its error stays.
async fn is_on(ctx: &Ctx, tool: &str) -> bool {
    if tool == BAND {
        let Some(claude) = claude_cli::find(ctx) else { return false };
        return bands(&claude).await.map_or(true, |all| all.iter().any(|p| p.enabled));
    }
    match crate::hub_view::local_client() {
        Ok(hub) => review::enabled(ctx, &hub).await.unwrap_or(true),
        Err(_) => true,
    }
}

/// Updates `only`, or each tool. Returns the first failure. A tool that waits for its install is `install`'s,
/// which also owns the reason it waits.
async fn update(app: &AppHandle, ctx: &Ctx, list: &fetch::List, only: Option<&'static str>) -> Result<(), String> {
    let mut first = Ok(());
    for tool in [BAND, RETRO].into_iter().filter(|t| only.is_none_or(|o| o == *t) && !wanted(app, t)) {
        let _shown = Working::on(tool);
        let mut done = match tool {
            BAND => update_band(ctx, list).await,
            _ => match crate::hub_view::local_client() {
                Ok(hub) => update_retro(ctx, &hub, list).await,
                // Without its hub Retro does not run, so there is nothing to keep up to date.
                Err(_) => Ok(()),
            },
        };
        BAND_SEEN.clear();
        // Turned off while it ran: its failure is no news.
        if done.is_err() && !is_on(ctx, tool).await {
            done = Ok(());
        }
        note(ctx, tool, &done);
        first = first.and(done);
    }
    first
}

/// The tools update by themselves, whatever Lydra's own `auto_update` says (the owner's rule).
/// The first try soon after the start, then every 6 hours. Wall clock: time asleep counts.
pub fn watch(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut next = crate::state::now_ms();
        tokio::time::sleep(TICK).await;
        loop {
            if settings(&app).tools_accepted {
                if let Ok(ctx) = super::place::context(&app) {
                    install(&app, &ctx).await;
                    // A list that cannot be read is tried again with the next round.
                    if crate::state::now_ms() >= next {
                        if let Ok(list) = read_list(&ctx).await {
                            next = crate::state::now_ms() + EVERY.as_millis() as i64;
                            let _ = update(&app, &ctx, &list, None).await;
                        }
                    }
                }
            }
            for _ in 0..RETRY.as_secs() / TICK.as_secs() {
                tokio::time::sleep(TICK).await;
                if !NO_HUB.load(Ordering::SeqCst) || !wanted(&app, RETRO) {
                    continue;
                }
                match super::place::context(&app) {
                    Ok(ctx) if hub_answers(&ctx).await => break,
                    _ => {}
                }
            }
        }
    });
}

/// `accepted`: the first-launch step is done. Per tool: `on` (null: not known), `version`, a `newer`
/// one, an install that waits, one that runs, and why the last try failed.
pub async fn view(app: &AppHandle, ctx: &Ctx) -> Value {
    let now = settings(app);
    let list = LIST.lock().unwrap().clone().unwrap_or_default();
    let claude = claude_cli::find(ctx);
    let found = match &claude {
        Some(c) => band_seen(c).await,
        None => Ok(None),
    };
    let problems = PROBLEMS.lock().unwrap().clone();
    let working = WORKING.lock().unwrap().clone();
    let tool = |tool: &str, version: Option<String>, on: Option<bool>, unread: Option<String>| {
        json!({
            "newer": version.as_deref().and_then(|v| fetch::newer(&list, tool, Some(v), &ctx.app)).map(|e| e.version.to_string()),
            "version": version, "on": on, "wanted": now.tools_wanted.iter().any(|t| t == tool), "working": working.iter().any(|t| *t == tool),
            "problem": problems.get(tool).cloned().or(unread),
        })
    };
    let (band, unread) = match found {
        Ok(p) => (p, None),
        Err(e) => (None, Some(e)),
    };
    json!({
        "supported": true, "accepted": now.tools_accepted, "claude": claude.is_some(),
        "band": tool(BAND, band.as_ref().and_then(|p| p.version.clone()), (unread.is_none()).then_some(band.is_some_and(|p| p.enabled)), unread),
        // Whether it is on is the review's view's to say.
        "retro": tool(RETRO, plugin::version(ctx, RETRO), None, None),
    })
}

/// Turns a tool on or off. `wait`: return once it is done, not once it is asked for.
pub async fn set(app: &AppHandle, ctx: &Ctx, tool: &'static str, on: bool, wait: bool) -> Result<(), String> {
    want(app, tool, on)?;
    if on {
        if wait {
            install(app, ctx).await;
            return PROBLEMS.lock().unwrap().get(tool).map_or(Ok(()), |e| Err(e.clone()));
        }
        soon(app);
        return Ok(());
    }
    if tool == RETRO {
        return super::run(app, super::Op::Disable).await.map(drop);
    }
    let _one = CHANGING.lock().await;
    // Without Claude Code there is no copy to turn off.
    let Some(claude) = claude_cli::find(ctx) else { return Ok(()) };
    let done = bands_off(&claude, &bands(&claude).await?).await;
    BAND_SEEN.clear();
    done
}

fn soon(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Ok(ctx) = super::place::context(&app) {
            install(&app, &ctx).await;
        }
    });
}

/// The first-launch step's Continue: the owner's one approval of both tools (ADR 0002). Lydra Band left off is turned
/// off where it is; Retro left off stays as it is, so an update never stops a review that runs. Returns once the
/// answer is saved.
pub fn accept(app: &AppHandle, band: bool, retro: bool) -> Result<(), String> {
    save(app, |s| {
        s.tools_accepted = true;
        s.tools_wanted = [(BAND, band), (RETRO, retro)].into_iter().filter(|(_, on)| *on).map(|(tool, _)| tool.into()).collect();
    })?;
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let Ok(ctx) = super::place::context(&app) else { return };
        if !band {
            let done = set(&app, &ctx, BAND, false, true).await;
            note(&ctx, BAND, &done);
        }
        install(&app, &ctx).await;
    });
    Ok(())
}

/// Retro was turned off, moved or enabled on its own page, so an install that waited is answered.
pub fn settled(app: &AppHandle) -> Result<(), String> {
    want(app, RETRO, false)
}

/// The window's Try again: one tool.
pub async fn refresh(app: &AppHandle, ctx: &Ctx, tool: &'static str) -> Result<(), String> {
    if wanted(app, tool) {
        return set(app, ctx, tool, true, true).await;
    }
    update(app, ctx, &read_list(ctx).await?, Some(tool)).await
}

/// The window's Check for updates: answers once the list is read. The installs follow.
pub async fn check(app: &AppHandle, ctx: &Ctx) -> Result<(), String> {
    let list = read_list(ctx).await?;
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Ok(ctx) = super::place::context(&app) {
            let _ = update(&app, &ctx, &list, None).await;
        }
    });
    Ok(())
}
