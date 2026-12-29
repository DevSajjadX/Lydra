//! `lydra`: the command line client of the hub. Hand-parsed args, results as JSON on stdout,
//! errors as `lydra: <message>` on stderr. Exit 0 ok, 1 error, 2 usage.
use crate::client::{self, ClientErr};
use crate::store::{self, Store};
use crate::{hosts, tls};
use serde_json::Value;
use std::io::{IsTerminal, Write};

const USAGE: &str = "usage: lydra [--host H | --app APP] [--by MODEL] <command>
  notify [--source S] [--open PATH] [--details TEXT] [--level L] [--] TITLE [MESSAGE]
  job add --name N (--every 30m | --at HH:MM [--at ...] [--weekdays 1,2,3 | --month-days 1,15]) [--cwd DIR] [--env K=V ...] [--timeout SECS] -- CMD [ARGS...]
  job edit N [--every 30m | --at HH:MM ...] [--weekdays 1,2,3 | --month-days 1,15] [--cwd DIR] [--env K=V ...] [--unset-env K ...] [--timeout SECS] [-- CMD [ARGS...]]
  job list | job run N | job stop N | job log N [--tail N] | job remove N
  setup show | setup ask [--why TEXT] KEY=VALUE ...   (the owner approves the request in the Lydra window)
  status
  history [--after ID]
  host add NAME URL [--fingerprint FP]   (token from a prompt or stdin) | host list | host remove NAME
  token show [--app APP | --fingerprint]
  mcp [--app APP]
--app picks this machine's agent app token (else LYDRA_APP, else the legacy agent token).
--by names the model you run as (else LYDRA_MODEL); the owner sees it as a claim.";

enum E {
    Usage,
    Fail(String),
}

impl From<ClientErr> for E {
    fn from(e: ClientErr) -> E {
        E::Fail(e.to_string())
    }
}

fn fail<T>(m: impl Into<String>) -> Result<T, E> {
    Err(E::Fail(m.into()))
}

/// Removes `--name VALUE` pairs and returns the values.
fn take_all(a: &mut Vec<String>, name: &str) -> Result<Vec<String>, E> {
    let mut out = vec![];
    while let Some(i) = a.iter().position(|x| x == name) {
        if i + 1 >= a.len() {
            return Err(E::Usage);
        }
        out.push(a.remove(i + 1));
        a.remove(i);
    }
    Ok(out)
}

fn take(a: &mut Vec<String>, name: &str) -> Result<Option<String>, E> {
    let mut v = take_all(a, name)?;
    match v.len() {
        0 => Ok(None),
        1 => Ok(v.pop()),
        _ => Err(E::Usage),
    }
}

fn take_flag(a: &mut Vec<String>, name: &str) -> bool {
    let n = a.len();
    a.retain(|x| x != name);
    a.len() != n
}

/// Leading global options only. Stops at the first word that is not an option, so nothing
/// after the subcommand is global.
#[derive(Default)]
struct Global {
    host: Option<String>,
    app: Option<String>,
    by: Option<String>,
}

fn global(mut a: Vec<String>) -> Result<(Global, Vec<String>), E> {
    let mut g = Global::default();
    while a.first().is_some_and(|x| x.starts_with('-')) {
        if a.len() < 2 {
            return Err(E::Usage);
        }
        let slot = match a[0].as_str() {
            "--host" => &mut g.host,
            "--app" => &mut g.app,
            "--by" => &mut g.by,
            _ => return Err(E::Usage),
        };
        if slot.is_some() {
            return Err(E::Usage);
        }
        *slot = Some(a.remove(1));
        a.remove(0);
    }
    if g.host.is_some() && g.app.is_some() {
        return fail("--app is for this machine only; a saved host uses its own token");
    }
    Ok((g, a))
}

fn print(v: &Value) {
    println!("{}", serde_json::to_string_pretty(v).unwrap_or_default());
}

const VALUE_FLAGS: &[&str] = &[
    "--host", "--app", "--by", "--source", "--open", "--details", "--level", "--after", "--tail", "--name", "--every", "--at",
    "--weekdays", "--month-days", "--cwd", "--env", "--unset-env", "--timeout", "--why",
];

/// The flag words of `a`: its index of the first `--` that ends the options (None when there is
/// none) and whether `-h`/`--help` stands in a flag position. A word right after a value-taking
/// option is that option's value, so it is neither.
fn scan(a: &[String]) -> (Option<usize>, bool) {
    let host_add = a.iter().any(|x| x == "host");
    let mut i = 0;
    let mut help = false;
    while i < a.len() {
        match a[i].as_str() {
            "--" => return (Some(i), help),
            "-h" | "--help" => help = true,
            f if VALUE_FLAGS.contains(&f) || (f == "--fingerprint" && host_add) => i += 1,
            _ => {}
        }
        i += 1;
    }
    (None, help)
}

pub fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // Past a `--`, the words belong to a command (`job add ... -- CMD`) or to TITLE, never to lydra.
    if scan(&args).1 {
        println!("{USAGE}\n\n{}", crate::setup::SET_UP);
        std::process::exit(0);
    }
    let code = match run(args) {
        Ok(()) => 0,
        Err(E::Usage) => {
            eprintln!("{USAGE}");
            2
        }
        Err(E::Fail(m)) => {
            eprintln!("lydra: {m}");
            1
        }
    };
    std::process::exit(code);
}

fn run(a: Vec<String>) -> Result<(), E> {
    let (g, a) = global(a)?;
    let root = store::root(std::env::consts::OS, &|k| std::env::var(k).ok()).map_err(E::Fail)?;
    let store = Store::new(root).map_err(E::Fail)?;
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| E::Fail("cannot start the async runtime".into()))?;
    let mut it = a.into_iter();
    let cmd = it.next().ok_or(E::Usage)?;
    let rest: Vec<String> = it.collect();
    rt.block_on(dispatch(&store, g, &cmd, rest))
}

/// Inside a job, notify uses the run token unless `--app` or `LYDRA_APP` names an app. Other
/// commands keep their usual token.
fn notify_who(who: &dyn Fn() -> Result<client::Who, ClientErr>, explicit: bool) -> Result<client::Who, ClientErr> {
    let named = explicit || std::env::var("LYDRA_APP").is_ok_and(|v| !v.is_empty());
    match std::env::var("LYDRA_JOB_TOKEN") {
        Ok(t) if !named && !t.is_empty() => Ok(client::Who::Job(t)),
        _ => who(),
    }
}

async fn dispatch(store: &Store, g: Global, cmd: &str, mut a: Vec<String>) -> Result<(), E> {
    // `mcp` and `token show` also take `--app` after the command.
    let mut app = g.app;
    if matches!(cmd, "mcp" | "token") {
        if let Some(x) = take(&mut a, "--app")? {
            if app.replace(x).is_some() {
                return Err(E::Usage);
            }
        }
    }
    let host = g.host;
    let explicit = app.is_some();
    let who = || client::local_app(store, app.clone(), &|k| std::env::var(k).ok());
    let ctx = client::Context::from_env(g.by);
    let api = || client::resolve(store, host.as_deref(), &who()?, &ctx).map_err(E::Fail);
    match cmd {
        "status" if a.is_empty() => print(&api()?.status().await?),
        "history" => {
            let after = take(&mut a, "--after")?;
            if !a.is_empty() {
                return Err(E::Usage);
            }
            print(&api()?.history_after(after.as_deref()).await?);
        }
        "notify" => {
            // Everything after `--` is text, even when it starts with `-`.
            let tail = scan(&a).0.map(|i| {
                let t = a.split_off(i + 1);
                a.pop();
                t
            });
            // `job.<name>` is the default only when the job token is the one used; any other sender would be refused.
            let local_who = host.is_none().then(|| notify_who(&who, explicit));
            let default = std::env::var("LYDRA_JOB")
                .ok()
                .filter(|j| crate::jobs::valid_name(j) && matches!(local_who, Some(Ok(client::Who::Job(_)))))
                .map_or_else(|| "cli".into(), |j| format!("job.{j}"));
            let source = take(&mut a, "--source")?.unwrap_or(default);
            let open = take(&mut a, "--open")?;
            let details = take(&mut a, "--details")?;
            let level = take(&mut a, "--level")?;
            // Only words that look like flags (`--x`, `-x`) are errors; `-5C` or `- item` is text.
            let flag = |x: &String| {
                let b = x.as_bytes();
                (b.len() >= 3 && x.starts_with("--") && b[2].is_ascii_alphabetic()) || (b.len() == 2 && b[0] == b'-' && b[1].is_ascii_alphabetic())
            };
            if a.iter().any(flag) {
                return Err(E::Usage);
            }
            a.extend(tail.unwrap_or_default());
            let (title, message) = match a.as_slice() {
                [t] => (t.as_str(), ""),
                [t, m] => (t.as_str(), m.as_str()),
                _ => return Err(E::Usage),
            };
            // The local case keeps the typed error: only a failed socket connection is Down.
            let r = match &host {
                None => match local_who.unwrap_or(Err(ClientErr::Down)).and_then(|w| client::Client::local(store, &w)) {
                    Ok(c) => c.with_context(&ctx).notify(&source, title, message, open.as_deref(), details.as_deref(), level.as_deref()).await,
                    Err(e) => Err(e),
                },
                Some(_) => api()?.notify(&source, title, message, open.as_deref(), details.as_deref(), level.as_deref()).await,
            };
            match r {
                Ok(v) => print(&v),
                Err(ClientErr::Down) if host.is_none() => {
                    if crate::channels::can_banner() {
                        let _ = crate::channels::banner(&format!("{title} (lydrad is down)"), message).await;
                    }
                    return Err(ClientErr::Down.into());
                }
                Err(e) => return Err(e.into()),
            }
        }
        "job" => job(api, a).await?,
        "setup" => setup(api, a).await?,
        "host" => hosts_cmd(a).await?,
        "token" => {
            let w = if explicit { Some(who()?) } else { None };
            token(store, w.as_ref(), a)?
        }
        "mcp" if a.is_empty() => crate::mcp::run(store.clone(), who()?).await.map_err(E::Fail)?,
        _ => return Err(E::Usage),
    }
    Ok(())
}

async fn job(api: impl Fn() -> Result<client::Client, E>, mut a: Vec<String>) -> Result<(), E> {
    if a.is_empty() {
        return Err(E::Usage);
    }
    let sub = a.remove(0);
    if sub == "list" && a.is_empty() {
        print(&api()?.job_list().await?);
        return Ok(());
    }
    if sub == "add" {
        let spec = job_spec(a)?;
        let r = api()?.job_add(&spec).await?;
        if let Some(w) = r.get("warning").and_then(Value::as_str) {
            eprintln!("lydra: warning: {w}");
        }
        print(&r);
        eprintln!("The job is pending until the owner approves it in the Lydra window.");
        return Ok(());
    }
    if sub == "edit" {
        let name = if a.first().is_some_and(|x| !x.starts_with('-')) { a.remove(0) } else { return Err(E::Usage) };
        let r = api()?.job_edit(&name, &job_patch(a)?).await?;
        print(&r);
        eprintln!("{}", edit_note(&r));
        return Ok(());
    }
    let tail = if sub == "log" { take(&mut a, "--tail")? } else { None };
    let [name] = a.as_slice() else { return Err(E::Usage) };
    let c = api()?;
    match sub.as_str() {
        "run" => print(&c.job_run(name).await?),
        "stop" => print(&c.job_stop(name).await?),
        "remove" => print(&c.job_remove(name).await?),
        "log" => {
            let tail = tail.map(|t| t.parse::<usize>().map_err(|_| E::Usage)).transpose()?;
            let v = c.job_log(name, tail).await?;
            for l in v["lines"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                println!("{l}");
            }
        }
        _ => return Err(E::Usage),
    }
    Ok(())
}

async fn setup(api: impl Fn() -> Result<client::Client, E>, mut a: Vec<String>) -> Result<(), E> {
    if a.is_empty() {
        return Err(E::Usage);
    }
    let sub = a.remove(0);
    if sub == "show" && a.is_empty() {
        print(&api()?.setup_show().await?);
        return Ok(());
    }
    if sub != "ask" {
        return Err(E::Usage);
    }
    let why = take(&mut a, "--why")?;
    let pairs: Vec<(&str, &str)> = a.iter().map(|kv| kv.split_once('=').ok_or(E::Usage)).collect::<Result<_, _>>()?;
    if pairs.is_empty() {
        return Err(E::Usage);
    }
    let c = api()?;
    let shown = c.setup_show().await?;
    let mut changes = crate::setup_api::Changes::new();
    for (key, text) in pairs {
        let field = shown["fields"].as_array().into_iter().flatten().find(|f| f["key"] == key);
        let value = setup_value(field.and_then(|f| f["kind"].as_str()), text)?;
        if changes.insert(key.to_string(), value).is_some() {
            return fail(format!("{key} is given twice"));
        }
    }
    print(&c.setup_ask(&changes, why.as_deref()).await?);
    eprintln!("The request waits until the owner approves it: open Needs You in the Lydra window.");
    Ok(())
}

/// The text of one `KEY=VALUE` by the field's kind. What does not fit stays text, so the hub says what is allowed.
fn setup_value(kind: Option<&str>, text: &str) -> Result<Value, E> {
    Ok(match kind {
        Some("bool") if text == "true" || text == "false" => Value::Bool(text == "true"),
        Some("number") => text.parse::<i64>().map_or_else(|_| text.into(), Value::from),
        Some("list") if text.starts_with('[') => serde_json::from_str(text).or_else(|_| fail("a list is JSON like [\"a\",\"b\"], or a,b"))?,
        Some("list") => text.split(',').map(str::trim).filter(|s| !s.is_empty()).collect::<Vec<_>>().into(),
        _ => text.into(),
    })
}

/// `--weekdays 1,2,3` or `--month-days 1,15`; none given is empty.
fn take_days(a: &mut Vec<String>, flag: &str) -> Result<Vec<u8>, E> {
    let Some(days) = take(a, flag)? else { return Ok(vec![]) };
    days.split(',').map(|d| d.trim().parse()).collect::<Result<_, _>>().map_err(|_| E::Usage)
}

/// The job from `job add` args. `JobSpec::validate` and the server check every value.
fn job_spec(mut a: Vec<String>) -> Result<client::JobSpec, E> {
    let split = a.iter().position(|x| x == "--").ok_or(E::Usage)?;
    let cmd: Vec<String> = a.split_off(split).into_iter().skip(1).collect();
    let name = take(&mut a, "--name")?.ok_or(E::Usage)?;
    let every = take(&mut a, "--every")?;
    let at = take_all(&mut a, "--at")?;
    let weekdays = take_days(&mut a, "--weekdays")?;
    let month_days = take_days(&mut a, "--month-days")?;
    let cwd = take(&mut a, "--cwd")?;
    let timeout_secs = take(&mut a, "--timeout")?.map(|t| t.parse::<u64>().map_err(|_| E::Usage)).transpose()?;
    let mut env = std::collections::BTreeMap::new();
    for kv in take_all(&mut a, "--env")? {
        let (k, v) = kv.split_once('=').ok_or(E::Usage)?;
        env.insert(k.to_string(), v.to_string());
    }
    if !a.is_empty() {
        return Err(E::Usage);
    }
    let spec = client::JobSpec { name, every, at, weekdays, month_days, cmd, cwd, env, timeout_secs };
    spec.validate().map_err(|e| E::Fail(e.to_string()))?;
    Ok(spec)
}

/// What happened to an edit, in one line, from the hub's `result`.
pub fn edit_note(r: &Value) -> &'static str {
    match r["result"].as_str() {
        Some("applied") => "The change is applied. It takes effect from the next run.",
        Some("pending") => "The job is still pending: the owner approves it with this change in the Lydra window.",
        _ => "The approved version keeps running. The change waits for the owner's approval in the Lydra window.",
    }
}

/// The edit from `job edit` args. Every flag is optional; the server checks the merged job.
fn job_patch(mut a: Vec<String>) -> Result<client::JobPatch, E> {
    let cmd: Vec<String> = match a.iter().position(|x| x == "--") {
        Some(i) => a.split_off(i).into_iter().skip(1).collect(),
        None => vec![],
    };
    let every = take(&mut a, "--every")?;
    let at = take_all(&mut a, "--at")?;
    let weekdays = take_days(&mut a, "--weekdays")?;
    let month_days = take_days(&mut a, "--month-days")?;
    if every.is_some() && !at.is_empty() || (!weekdays.is_empty() || !month_days.is_empty()) && at.is_empty() {
        return Err(E::Usage);
    }
    let cwd = take(&mut a, "--cwd")?;
    let timeout_secs = take(&mut a, "--timeout")?.map(|t| t.parse::<u64>().map_err(|_| E::Usage)).transpose()?;
    let mut env = std::collections::BTreeMap::new();
    for kv in take_all(&mut a, "--env")? {
        let (k, v) = kv.split_once('=').ok_or(E::Usage)?;
        env.insert(k.to_string(), v.to_string());
    }
    let env_remove = take_all(&mut a, "--unset-env")?;
    if !a.is_empty() {
        return Err(E::Usage);
    }
    Ok(client::JobPatch { every, at, weekdays, month_days, cmd, cwd, env, env_remove, timeout_secs })
}

/// The host token, from a prompt with echo off in a terminal, else the first stdin line.
/// Never an argument: argv shows in `ps` and in shell history.
fn read_secret(tty: bool) -> Result<String, E> {
    let mut s = String::new();
    if tty {
        s = rpassword::prompt_password("Token (from `lydra token show` on that host): ").map_err(|_| E::Fail("could not read the token".into()))?;
    } else {
        std::io::stdin().read_line(&mut s).map_err(|_| E::Fail("could not read the token from stdin".into()))?;
    }
    let s = s.trim().to_string();
    if s.is_empty() {
        return fail("no token given");
    }
    Ok(s)
}

fn confirm() -> bool {
    print!("Same fingerprint? [y/N] ");
    let _ = std::io::stdout().flush();
    let mut s = String::new();
    std::io::stdin().read_line(&mut s).is_ok() && matches!(s.trim().to_lowercase().as_str(), "y" | "yes")
}

async fn hosts_cmd(mut a: Vec<String>) -> Result<(), E> {
    if a.is_empty() {
        return Err(E::Usage);
    }
    let sub = a.remove(0);
    match sub.as_str() {
        "list" if a.is_empty() => {
            for h in hosts::load().map_err(E::Fail)? {
                println!("{}\t{}\t{}", h.name, h.url, h.fingerprint);
            }
        }
        "remove" => {
            let [name] = a.as_slice() else { return Err(E::Usage) };
            if !hosts::remove(name).map_err(E::Fail)? {
                return fail(format!("no host named {name}"));
            }
        }
        "add" => {
            let given = take(&mut a, "--fingerprint")?;
            let [name, url] = a.as_slice() else { return Err(E::Usage) };
            let tty = std::io::stdin().is_terminal();
            let mut h = hosts::Host { name: name.clone(), url: url.clone(), fingerprint: String::new(), token: String::new() };
            hosts::validate(&h).map_err(E::Fail)?;
            h.token = read_secret(tty)?;
            h.fingerprint = match given {
                Some(g) => g,
                None if !tty => return fail("give --fingerprint, or run this in a terminal to compare it by eye"),
                None => {
                    // The token is not sent until the user has confirmed this fingerprint.
                    let (fp, host) = client::fetch_fingerprint(url).await?;
                    println!("Host: {}", host.as_deref().unwrap_or("unknown"));
                    println!("Fingerprint: {fp}");
                    println!("Compare it with `lydra token show --fingerprint` on that host.");
                    if !confirm() {
                        return fail("not added");
                    }
                    fp
                }
            };
            // The token goes out only through the pinned client.
            match client::Client::remote(&h)?.status().await {
                Ok(_) => {}
                Err(ClientErr::Pin) => return fail("the fingerprint does not match: not added"),
                Err(e) => return Err(e.into()),
            }
            hosts::add(h).map_err(E::Fail)?;
            println!("Added host {name}.");
        }
        _ => return Err(E::Usage),
    }
    Ok(())
}

/// `token show`: the legacy agent token, or `--app`'s. A remote setup pastes it into `host add`.
fn token(store: &Store, app: Option<&client::Who>, mut a: Vec<String>) -> Result<(), E> {
    if a.first().map(String::as_str) != Some("show") {
        return Err(E::Usage);
    }
    a.remove(0);
    let fp = take_flag(&mut a, "--fingerprint");
    if !a.is_empty() || fp && app.is_some() {
        return Err(E::Usage);
    }
    let file = match app {
        Some(client::Who::App(slug)) => store.app_token(slug),
        _ => store.agent_token(),
    };
    let out = if fp {
        tls::existing_fingerprint(&store.tls_dir()).map_err(|_| E::Fail("HTTPS was never enabled on this host: no certificate yet".into()))
    } else {
        std::fs::read_to_string(file).map(|t| t.trim().to_string()).map_err(|_| E::Fail(ClientErr::Down.to_string()))
    }?;
    println!("{out}");
    Ok(())
}
