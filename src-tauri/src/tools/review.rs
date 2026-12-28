//! The window's Retro: the view, the calls to the package's script, and the hub job.
use super::{claude_cli, codex_cli, plugin, takeover, Ctx, Op, CHANGING};
use hub::client::{Client, ClientErr};
use serde_json::{json, Value};
use std::path::Path;
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

pub const JOB: &str = "retro";
pub const TIME: &str = "10:37";
/// Long enough for every call a run may make, for both brands.
const JOB_TIMEOUT: u64 = 129_600;
const LIMIT: Duration = Duration::from_secs(30);
const PREVIEW_LIMIT: Duration = Duration::from_secs(60);
const NOT_HERE: &str = "Retro is not on this computer yet. Enable it first.";
const NO_CLAUDE: &str = "Claude reviews need the claude command on this computer.";
const NO_CODEX: &str = "ChatGPT reviews need the codex command on this computer.";
const NO_COMMAND: &str = "Retro needs the claude or the codex command on this computer.";
const FOREIGN: &str = "Another job has the name retro, which Lydra needs. Remove it in Jobs, or add it again under another name.";
const NO_START: &str = "Retro did not start. Try again.";
const OLD_ACTIVE: &str = "The old automation is active again. It uses your Claude plan too.";
const OLD_NOTICE: &str = "The old session notice is still there.";

/// The hub as the tool code sees it: lydrad with the owner token, or a stand-in in the test.
pub trait Hub {
    async fn call(&self, method: &str, path: &str, body: Value) -> Result<Value, ClientErr>;
}

impl Hub for Client {
    async fn call(&self, method: &str, path: &str, body: Value) -> Result<Value, ClientErr> {
        match method {
            "GET" => self.get(path).await,
            "POST" => self.post(path, body).await,
            "PUT" => self.put(path, body).await,
            _ => self.delete(path).await,
        }
    }
}

pub fn hub_msg(e: &ClientErr) -> String {
    crate::hub_view::client_msg(e)
}

pub async fn jobs<H: Hub>(hub: &H) -> Result<Vec<Value>, ClientErr> {
    Ok(hub.call("GET", "/v1/jobs", Value::Null).await?.as_array().cloned().unwrap_or_default())
}

fn command(ctx: &Ctx) -> String {
    ctx.tools.join("retro.sh").to_string_lossy().into_owned()
}

/// Lydra's own job, None when there is none. A job of that name that runs something else is never touched.
pub fn ours<'a>(ctx: &Ctx, jobs: &'a [Value]) -> Result<Option<&'a Value>, String> {
    let Some(entry) = jobs.iter().find(|e| e["job"]["name"] == JOB) else { return Ok(None) };
    let job = &entry["job"];
    let same = job["cmd"] == json!([command(ctx), "--job"]) && job["state"] != "pending";
    same.then_some(Some(entry)).ok_or_else(|| FOREIGN.into())
}

pub fn private_dir(dir: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(dir)
        .and_then(|()| std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700)))
        .map_err(|e| format!("Lydra could not make its folder ({:?}).", e.kind()))
}

pub fn data_dir(ctx: &Ctx) -> std::path::PathBuf {
    ctx.tools.join("retro-data")
}

/// One call of the script. Its stdout is JSON; exit 2 carries a sentence for the user. `old` points it at another
/// install's folder, to read it.
pub async fn script(ctx: &Ctx, args: &[&str], input: Option<Vec<u8>>, old: Option<&Path>) -> Result<Value, String> {
    let mut cmd = Command::new(ctx.tools.join("retro.sh"));
    cmd.args(args).env_remove("LYDRA_RETRO_HOME");
    if let Some(folder) = old {
        cmd.env("LYDRA_RETRO_HOME", folder);
    }
    let limit = if args[0] == "--preview" { PREVIEW_LIMIT } else { LIMIT };
    let answer = |out: &[u8]| serde_json::from_slice::<Value>(out).ok();
    let why = match claude_cli::output(cmd, input, limit).await {
        Ok((Some(0), out)) => match answer(&out) {
            Some(v) => return Ok(v),
            None => "gave no JSON".to_string(),
        },
        Ok((code, out)) => match (code, answer(&out).and_then(|v| v["error"].as_str().map(String::from))) {
            (Some(2), Some(sentence)) => return Err(sentence),
            _ => format!("ended with {code:?}"),
        },
        Err(e) => e.to_string(),
    };
    // The command name only: arguments and output can hold text from sessions.
    (ctx.log)(&format!("review: {} {why}", args[0]));
    Err("Retro did not answer. Try again.".into())
}

fn id(id: &str) -> Result<&str, String> {
    (id.len() == 6 && id.bytes().all(|c| c.is_ascii_hexdigit())).then_some(id).ok_or_else(|| "That proposal id is not valid.".into())
}

fn check_time(time: &str) -> Result<(), String> {
    hub::jobs::parse_at(time).map(|_| ()).map_err(|_| "Use a time like 10:37.".into())
}

/// Whose proposal an action is for.
fn brand(by: &str) -> Result<&str, String> {
    matches!(by, "claude" | "chatgpt").then_some(by).ok_or_else(|| "Choose Claude or ChatGPT.".into())
}

/// Keeps `<tools>/lydra` on this app's own command line tool: a review sends its notices with it.
fn link_own(ctx: &Ctx) {
    let beside = std::env::current_exe().ok().map(|exe| exe.with_file_name("lydra-cli"));
    if let Some(cli) = beside.into_iter().chain(["/usr/bin/lydra-cli".into()]).find(|p| p.is_file()) {
        claude_cli::keep(ctx, "lydra", cli);
    }
}

/// The two commands, each with its link under `<tools>` brought up to date: the job runs through the links.
fn commands(ctx: &Ctx) -> (Option<std::path::PathBuf>, Option<std::path::PathBuf>) {
    link_own(ctx);
    (claude_cli::link(ctx), codex_cli::link(ctx))
}

/// Refuses when neither command is there. `claude`, when there is one, gets the plugin.
pub fn any_command(ctx: &Ctx) -> Result<Option<std::path::PathBuf>, String> {
    match commands(ctx) {
        (None, None) => Err(NO_COMMAND.into()),
        (claude, _) => Ok(claude),
    }
}

pub async fn set(ctx: &Ctx, patch: &Value) -> Result<Value, String> {
    private_dir(&data_dir(ctx))?;
    script(ctx, &["--set"], Some(patch.to_string().into_bytes()), None).await
}

/// Starts the script in a process group of its own, so neither this call nor quitting Lydra ends it half way.
/// Returns once the script says it started or refused; how it ends shows in the view.
async fn apply(ctx: &Ctx, id: &str, by: &str) -> Result<(), String> {
    let mut child = Command::new(ctx.tools.join("retro.sh"))
        .args(["--apply", id, "--by", by])
        .env_remove("LYDRA_RETRO_HOME")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .map_err(|_| NO_START)?;
    let mut lines = BufReader::new(child.stdout.take().ok_or(NO_START)?).lines();
    let first = tokio::time::timeout(LIMIT, lines.next_line()).await;
    tauri::async_runtime::spawn(async move {
        // Read to the end, so the script never writes to a closed pipe while Lydra runs.
        while let Ok(Some(_)) = lines.next_line().await {}
        child.wait().await
    });
    let answer: Value = first.ok().and_then(Result::ok).flatten().and_then(|l| serde_json::from_str(&l).ok()).unwrap_or_default();
    match (answer["started"] == true, answer["error"].as_str()) {
        (true, _) => Ok(()),
        (_, Some(sentence)) => Err(sentence.into()),
        _ => Err(NO_START.into()),
    }
}

/// The newest run of each brand.
fn newest(view: &Value) -> [Value; 2] {
    ["claude", "chatgpt"].map(|by| view[by]["runs"][0]["id"].clone())
}

/// Waits until the run the hub just started shows in the script's own record, so the window never offers a second one.
async fn started(ctx: &Ctx, last: &[Value; 2]) {
    for _ in 0..20 {
        match script(ctx, &["--view"], None, None).await {
            Ok(v) if v["running"].is_null() && newest(&v) == *last => tokio::time::sleep(Duration::from_millis(500)).await,
            _ => return,
        }
    }
}

/// Plugin (when there is a `claude`), then job. A job that fails takes back a plugin that was off before.
pub async fn turn_on<H: Hub>(ctx: &Ctx, hub: &H, claude: Option<&Path>, job: Option<&Value>, time: Option<&str>) -> Result<(), String> {
    let was_on = match claude {
        Some(c) => plugin::installed(c, plugin::RETRO).await?.is_some_and(|p| p.enabled),
        None => false,
    };
    let done = async {
        if let Some(c) = claude {
            plugin::on(ctx, c, plugin::RETRO).await?;
        }
        let path = format!("/v1/jobs/{JOB}");
        let sent = match job {
            // Only the owner token may add a job that is already enabled (ADR 0002). `JobSpec` has no `state`.
            None => hub.call("POST", "/v1/jobs", json!({ "name": JOB, "schedule": { "at": [time.unwrap_or(TIME)] },
                "cmd": [command(ctx), "--job"], "timeoutSecs": JOB_TIMEOUT, "state": "enabled" })).await,
            Some(_) => {
                if let Some(t) = time {
                    hub.call("PUT", &path, json!({ "schedule": { "at": [t] } })).await.map_err(|e| hub_msg(&e))?;
                }
                hub.call("POST", &format!("{path}/enable"), json!({})).await
            }
        };
        sent.map(|_| ()).map_err(|e| hub_msg(&e))
    }
    .await;
    if let (true, false, Some(c)) = (done.is_err(), was_on, claude) {
        let _ = plugin::off(ctx, c).await;
    }
    done
}

/// How often Retro was turned off, for an enable that still downloads.
pub static OFFS: AtomicU64 = AtomicU64::new(0);

/// The package is here already.
async fn enable<H: Hub>(ctx: &Ctx, hub: &H, patch: Option<Value>, time: Option<String>) -> Result<(), String> {
    if let Some(t) = &time {
        check_time(t)?;
    }
    let claude = any_command(ctx)?;
    let jobs = jobs(hub).await.map_err(|e| hub_msg(&e))?;
    let job = ours(ctx, &jobs)?;
    if let Some(old) = takeover::find(ctx, &jobs).await? {
        if old.active() || !takeover::taken(ctx, &old) {
            return Err("An older Retro runs on this computer. Choose Move it to Lydra first.".into());
        }
    }
    private_dir(&data_dir(ctx))?;
    if let Some(p) = patch {
        set(ctx, &p).await?;
    }
    let (claude_on, _) = on(&script(ctx, &["--view"], None, None).await?);
    turn_on(ctx, hub, claude.as_deref().filter(|_| claude_on), job, time.as_deref()).await
}

/// Lydra's own job is there and enabled.
pub async fn enabled<H: Hub>(ctx: &Ctx, hub: &H) -> Result<bool, String> {
    let jobs = jobs(hub).await.map_err(|e| hub_msg(&e))?;
    Ok(ours(ctx, &jobs)?.is_some_and(|j| j["job"]["state"] == "enabled"))
}

/// The install the user asked for without opening Retro's page. Next to an older Retro it only downloads: the page
/// then offers to move that one, and starts no second job.
/// `still`: the user has not turned it off while it downloaded.
pub async fn install<H: Hub>(ctx: &Ctx, hub: &H, still: impl Fn() -> bool) -> Result<(), String> {
    plugin::ensure(ctx, plugin::RETRO).await?;
    let _one = CHANGING.lock().await;
    let jobs = jobs(hub).await.map_err(|e| hub_msg(&e))?;
    if !still() || takeover::find(ctx, &jobs).await?.is_some_and(|old| old.active() || !takeover::taken(ctx, &old)) {
        return Ok(());
    }
    // Never set up: each brand whose command is here reviews its own sessions. Retro's page shows both and turns either off.
    let fresh = !data_dir(ctx).join("config.json").exists();
    let (claude, codex) = commands(ctx);
    let both = fresh.then(|| json!({ "claude": { "on": claude.is_some() }, "chatgpt": { "on": codex.is_some() } }));
    enable(ctx, hub, both, None).await
}

/// Job first, so no run starts without its skill. A run that is going on stops too. All data stays.
async fn disable<H: Hub>(ctx: &Ctx, hub: &H) -> Result<(), String> {
    let jobs = jobs(hub).await.map_err(|e| hub_msg(&e))?;
    if ours(ctx, &jobs)?.is_some() {
        hub.call("POST", &format!("/v1/jobs/{JOB}/disable"), json!({})).await.map_err(|e| hub_msg(&e))?;
        match hub.call("POST", &format!("/v1/jobs/{JOB}/stop"), json!({})).await {
            Ok(_) | Err(ClientErr::Status(409, _)) => {}
            Err(e) => return Err(hub_msg(&e)),
        }
    }
    let Some(claude) = claude_cli::link(ctx) else {
        plugin::forget(ctx);
        return Ok(());
    };
    let Err(e) = plugin::off(ctx, &claude).await else { return Ok(()) };
    // A broken `claude` is no news to someone whose Claude reviews are off.
    match script(ctx, &["--view"], None, None).await {
        Ok(view) if !on(&view).0 => {
            (ctx.log)(&format!("review: {e}"));
            Ok(())
        }
        _ => Err(e),
    }
}

/// Whether each brand reviews, from the script's config. Without one, as a missing key: Claude on, ChatGPT off.
fn on(view: &Value) -> (bool, bool) {
    (view["config"]["claude"]["on"] != false, view["config"]["chatgpt"]["on"] == true)
}

pub const CLAUDE_MODELS: [(&str, &str); 4] = [("opus", "Opus"), ("sonnet", "Sonnet"), ("haiku", "Haiku"), ("fable", "Fable")];

/// `brands` of the view: each brand's sign-in, and its problem when it is on. ChatGPT off starts no `codex`.
async fn brands(view: &Value, claude: Option<&Path>, codex: Option<&Path>) -> Value {
    let (claude_on, chatgpt_on) = on(view);
    let claude_side = async {
        // Claude Code has no list to check a model against: a full name is as good as an alias.
        match claude {
            Some(c) => (claude_cli::signed_in(c).await, None),
            None => (None, claude_on.then(|| NO_CLAUDE.to_string())),
        }
    };
    let chatgpt_side = async {
        if !chatgpt_on {
            return (None, None);
        }
        let (signed_in, problem) = chatgpt(view, codex).await;
        // Said only when it matters: a session waits, or the last run failed for this.
        let last = &view["chatgpt"]["runs"][0];
        let matters = problem.as_ref().is_some_and(|p| {
            let failed = |e: &str| e == p.as_str() || (codex.is_none() && e.contains("codex command"));
            last["sessionsWaiting"].as_u64() > Some(0) || (last["result"] == "failed" && last["error"].as_str().is_some_and(failed))
        });
        (signed_in, problem.filter(|_| matters))
    };
    let (c, g) = tokio::join!(claude_side, chatgpt_side);
    json!({ "claude": { "signedIn": c.0, "problem": c.1 }, "chatgpt": { "signedIn": g.0, "problem": g.1 } })
}

async fn chatgpt(view: &Value, codex: Option<&Path>) -> (Option<bool>, Option<String>) {
    let Some(codex) = codex else { return (None, Some(NO_CODEX.into())) };
    let signed_in = codex_cli::signed_in(codex).await;
    // Signed out, or a list that cannot be read, says nothing about the plan.
    if signed_in == Some(false) {
        return (signed_in, None);
    }
    let Some(models) = codex_cli::models(codex).await else { return (signed_in, None) };
    let model = view["config"]["chatgpt"]["model"].as_str().unwrap_or("sol");
    let offered = match model {
        "sol" => codex_cli::sol(&models).is_some(),
        _ => models.iter().any(|m| m["id"] == model),
    };
    let name = if model == "sol" { "Sol" } else { model };
    (signed_in, (!offered).then(|| format!("{name} is not on your ChatGPT plan. Choose another model in Setup.")))
}

/// What Setup can choose from. Claude's list is fixed: the aliases follow new versions.
async fn models(ctx: &Ctx) -> Value {
    let claude = claude_cli::link(ctx);
    let codex = codex_cli::link(ctx);
    let claude_side = async {
        match &claude {
            Some(c) => claude_cli::signed_in(c).await,
            None => None,
        }
    };
    let codex_side = async {
        match &codex {
            Some(c) => tokio::join!(codex_cli::signed_in(c), codex_cli::models(c)),
            None => (None, None),
        }
    };
    let (claude_in, (codex_in, listed)) = tokio::join!(claude_side, codex_side);
    let listed = listed.unwrap_or_default();
    let fixed: Vec<Value> =
        CLAUDE_MODELS.iter().map(|(id, name)| json!({ "id": id, "name": name, "efforts": ["low", "medium", "high"] })).collect();
    json!({
        "claude": { "found": claude.is_some(), "signedIn": claude_in, "models": fixed },
        "chatgpt": { "found": codex.is_some(), "signedIn": codex_in, "models": listed, "sol": codex_cli::sol(&listed) },
    })
}

/// Reads everything fresh. It changes two things: a job whose plugin was turned off in Claude is
/// turned off too, and `<tools>/claude` and `<tools>/codex` follow a moved command.
async fn view<H: Hub>(ctx: &Ctx, hub: Result<H, String>, may_act: bool) -> Value {
    let mut out = json!({ "state": "missing", "problem": null, "version": null, "time": null, "nextRunAt": null,
        "brands": { "claude": { "signedIn": null, "problem": null }, "chatgpt": { "signedIn": null, "problem": null } },
        "older": null, "data": null });
    let Some(version) = plugin::version(ctx, plugin::RETRO) else {
        // The window says so, because then Lydra offers to move it and not to start a second one.
        if let Ok(jobs) = async { jobs(&hub?).await.map_err(|e| hub_msg(&e)) }.await {
            if let Ok(Some(old)) = takeover::find(ctx, &jobs).await {
                out["older"] = json!({ "folder": old.folder, "proposals": 0, "saved": 0, "answers": 0, "reviewed": 0, "chatgpt": false });
            }
        }
        return out;
    };
    out["version"] = json!(version);
    let (claude, codex) = commands(ctx);
    let found = match hub {
        Ok(hub) => jobs(&hub).await.map(|jobs| (hub, jobs)).map_err(|e| (!matches!(e, ClientErr::Down)).then(|| hub_msg(&e))),
        Err(e) => Err(Some(e)),
    };
    let mut old_folder = None;
    // The script's view, when the plugin check below read it already.
    let mut mine = None;
    let state = match found {
        Err(problem) => {
            out["problem"] = json!(problem);
            "needsHub"
        }
        Ok(_) if claude.is_none() && codex.is_none() => "needsClaude",
        Ok((hub, jobs)) => {
            let job = ours(ctx, &jobs).unwrap_or_else(|e| {
                out["problem"] = json!(e);
                None
            });
            let mut enabled = job.is_some_and(|j| j["job"]["state"] == "enabled");
            if let Some(j) = job {
                out["time"] = j["job"]["schedule"]["at"][0].clone();
            }
            if let (true, Some(claude)) = (enabled && may_act, &claude) {
                mine = script(ctx, &["--view"], None, None).await.ok();
                // The plugin is Claude's part: with that brand off, or unknown, it is left alone.
                if let Some((true, chatgpt_on)) = mine.as_ref().map(on) {
                    if !plugin::added(ctx) {
                        plugin::add_late(ctx, claude).await;
                    } else if plugin::is_off(claude).await {
                        // Removing the plugin never stops ChatGPT's reviews.
                        if !chatgpt_on {
                            enabled = hub.call("POST", &format!("/v1/jobs/{JOB}/disable"), json!({})).await.is_err();
                        } else {
                            match set(ctx, &json!({ "claude": { "on": false } })).await {
                                Ok(_) => {
                                    plugin::forget(ctx);
                                    mine = None;
                                }
                                Err(e) => (ctx.log)(&format!("review: {e}")),
                            }
                        }
                    }
                }
            }
            if enabled {
                out["nextRunAt"] = job.map_or(Value::Null, |j| j["run"]["nextRunAt"].clone());
            }
            match takeover::find(ctx, &jobs).await {
                Err(e) => {
                    out["problem"] = json!(e);
                    if enabled { "on" } else { "older" }
                }
                Ok(Some(old)) => {
                    // `chatgpt`: whether the take-over turns ChatGPT's reviews on.
                    out["older"] = json!({ "folder": old.folder, "proposals": 0, "saved": 0, "answers": 0, "reviewed": 0,
                        "chatgpt": codex.is_some() });
                    if enabled || takeover::taken(ctx, &old) {
                        out["problem"] = json!(if old.active() { OLD_ACTIVE } else { OLD_NOTICE });
                        if enabled { "on" } else { "disabled" }
                    } else {
                        old_folder = old.folder;
                        "older"
                    }
                }
                Ok(None) if enabled => "on",
                Ok(None) if job.is_some() => "disabled",
                Ok(None) => "new",
            }
        }
    };
    out["state"] = json!(state);
    // With an older install and no folder to read, Lydra's own data would look like the old one's.
    if state != "older" || old_folder.is_some() {
        let data = match mine.filter(|_| old_folder.is_none()) {
            Some(data) => Ok(data),
            None => script(ctx, &["--view"], None, old_folder.as_deref()).await,
        };
        match data {
            Ok(mut data) => {
                if state == "older" {
                    // Lydra's script read the folder, so its own defaults stand where the old script had others.
                    if let (Some(Value::Object(old)), Some(now)) = (old_folder.as_deref().map(takeover::old_limits), data["config"]["limits"].as_object_mut()) {
                        now.extend(old);
                    }
                    for (key, from) in [("proposals", "proposals"), ("saved", "saved"), ("answers", "answered")] {
                        out["older"][key] = json!(data["claude"][from].as_array().map_or(0, Vec::len));
                    }
                    out["older"]["reviewed"] = data["claude"]["reviewed"].clone();
                }
                if out["problem"].is_null() {
                    out["problem"] = data["problem"].clone();
                }
                out["data"] = data;
            }
            Err(e) => out["problem"] = json!(e),
        }
    }
    out["brands"] = brands(&out["data"], claude.as_deref(), codex.as_deref()).await;
    out
}

pub async fn run<H: Hub>(ctx: &Ctx, hub: &(dyn Fn() -> Result<H, String> + Sync), op: Op) -> Result<Value, String> {
    let installed = || plugin::version(ctx, plugin::RETRO).ok_or_else(|| NOT_HERE.to_string());
    match op {
        Op::View => {
            let held = CHANGING.try_lock();
            return Ok(view(ctx, hub(), held.is_ok()).await);
        }
        Op::Models => return Ok(models(ctx).await),
        Op::Preview => {
            installed()?;
            return script(ctx, &["--preview"], None, None).await;
        }
        Op::Download => plugin::ensure(ctx, plugin::RETRO).await?,
        Op::Set { patch } => {
            installed()?;
            let _one = CHANGING.lock().await;
            // Claude turned on while the reviews run needs its plugin first; a failure leaves the switch off.
            if patch["claude"]["on"] == true {
                if let Some(claude) = claude_cli::link(ctx) {
                    if !on(&script(ctx, &["--view"], None, None).await?).0 {
                        let jobs = jobs(&hub()?).await.map_err(|e| hub_msg(&e))?;
                        if ours(ctx, &jobs)?.is_some_and(|j| j["job"]["state"] == "enabled") {
                            plugin::on(ctx, &claude, plugin::RETRO).await?;
                        }
                    }
                }
            }
            return set(ctx, &patch).await;
        }
        Op::Note { id: n, words, by } => {
            installed()?;
            script(ctx, &["--note", id(&n)?, "--by", brand(&by)?], Some(words.into_bytes()), None).await?;
        }
        Op::Drop { id: n, by } => {
            installed()?;
            script(ctx, &["--drop", id(&n)?, "--by", brand(&by)?], None, None).await?;
        }
        Op::Undo { id: n, by } => {
            installed()?;
            script(ctx, &["--undo", id(&n)?, "--by", brand(&by)?], None, None).await?;
        }
        Op::Apply { id: n, by } => {
            installed()?;
            // The proposal's own brand does the edit, also when that brand is off now.
            match brand(&by)? {
                "claude" => claude_cli::link(ctx).ok_or(NO_CLAUDE)?,
                _ => codex_cli::link(ctx).ok_or(NO_CODEX)?,
            };
            apply(ctx, id(&n)?, &by).await?;
        }
        Op::Run { mode } => {
            if !["daily", "weekly", "monthly"].contains(&mode.as_str()) {
                return Err("Choose daily, weekly or monthly.".into());
            }
            installed()?;
            let (claude, codex) = commands(ctx);
            let hub = hub()?;
            let _one = CHANGING.lock().await;
            let jobs = jobs(&hub).await.map_err(|e| hub_msg(&e))?;
            if !ours(ctx, &jobs)?.is_some_and(|j| j["job"]["state"] == "enabled") {
                return Err("Enable Retro first.".into());
            }
            let view = script(ctx, &["--view"], None, None).await?;
            // One brand that can run is enough: the script ends the other one by itself.
            let (claude_on, chatgpt_on) = on(&view);
            if !(claude_on && claude.is_some() || chatgpt_on && codex.is_some()) {
                let both = claude.is_none() && codex.is_none();
                return Err(if both { NO_COMMAND } else if claude_on { NO_CLAUDE } else { NO_CODEX }.into());
            }
            let last = newest(&view);
            script(ctx, &["--queue", &mode], None, None).await?;
            hub.call("POST", &format!("/v1/jobs/{JOB}/run"), json!({})).await.map_err(|e| hub_msg(&e))?;
            started(ctx, &last).await;
        }
        Op::Stop | Op::Schedule { .. } => {
            let hub = hub()?;
            let _one = CHANGING.lock().await;
            let jobs = jobs(&hub).await.map_err(|e| hub_msg(&e))?;
            ours(ctx, &jobs)?.ok_or("Enable Retro first.")?;
            let sent = match &op {
                Op::Schedule { time } => {
                    check_time(time)?;
                    hub.call("PUT", &format!("/v1/jobs/{JOB}"), json!({ "schedule": { "at": [time] } })).await
                }
                _ => hub.call("POST", &format!("/v1/jobs/{JOB}/stop"), json!({})).await,
            };
            sent.map_err(|e| hub_msg(&e))?;
        }
        Op::Enable { patch, time } => {
            let hub = hub()?;
            any_command(ctx)?;
            let offs = OFFS.load(Ordering::SeqCst);
            plugin::ensure(ctx, plugin::RETRO).await?;
            let _one = CHANGING.lock().await;
            // Turned off while it downloaded.
            if OFFS.load(Ordering::SeqCst) == offs {
                enable(ctx, &hub, patch, time).await?;
            }
        }
        Op::Disable => {
            let hub = hub()?;
            let _one = CHANGING.lock().await;
            disable(ctx, &hub).await?;
        }
        Op::TakeOver => {
            installed()?;
            let claude = any_command(ctx)?;
            let hub = hub()?;
            let _one = CHANGING.lock().await;
            takeover::run(ctx, &hub, claude.as_deref()).await?;
        }
    }
    Ok(Value::Null)
}
