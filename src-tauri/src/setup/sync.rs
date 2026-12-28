//! How often Lydra syncs, which accounts share a group, and which groups share environments. An account is named as
//! the window names it, never by its login.
use super::{field, named, option, Step};
use crate::choices::word;
use crate::claude::accounts::group_key;
use crate::claude::manage::MAX_NAME_CHARS;
use crate::settings::{Settings, SettingsPatch};
use hub::setup_api::Changes;
use serde_json::{json, Value};

const INTERVAL: &str = "sync.interval";

/// One account as the window shows it.
pub struct Member {
    pub id: String,
    pub who: String,
    pub group: Option<String>,
}

pub fn fields(accounts: &[Member], s: &Settings, os_sync: bool) -> Vec<Value> {
    let f = |key: String, label: &str, kind: &str, value: Value, help: &str, more: Value| {
        let mut f = field(key, "Sync", label, kind, value, help, more);
        if !os_sync {
            f["locked"] = json!(word("/words/syncOff"));
        }
        f
    };
    let saved = s.sync_interval_secs.to_string();
    let mut every = named("syncSeconds");
    if !every.iter().any(|o| o["id"] == saved.as_str()) {
        every.push(option(&saved, &word("/words/seconds").replace("{n}", &saved)));
    }
    let mut out = vec![f(INTERVAL.into(), word("/settings/syncInterval/label"), "choice", json!(saved), "How often accounts in a group share their sessions.", json!({ "options": every }))];
    let mut groups = std::collections::BTreeMap::new();
    for a in accounts {
        let group = a.group.as_deref().unwrap_or_default();
        if !group.is_empty() {
            groups.entry(group_key(group)).or_insert(group);
        }
        out.push(f(format!("sync.accounts.{}.group", a.id), &format!("{}: {}", a.who, word("/settings/syncGroup/label")), "text", json!(group),
            "Accounts in one group share their sessions. A new member's sessions are copied to its group.",
            json!({ "max": MAX_NAME_CHARS, "none": word("/words/notSynced"), "who": a.who })));
    }
    for (key, name) in groups {
        out.push(f(format!("sync.environments.{key}"), &format!("{name}: {}", word("/settings/syncEnvironments/label")), "bool", json!(s.environment_groups.contains(&key)),
            "The names and values of saved environments are shared inside this group. Environment variables never sync.", json!({})));
    }
    out
}

/// What the approval also binds to: who is in each group the request touches, and whether it shares environments.
/// The window sends the same (setupText.ts `context`).
pub fn context(fields: &[Value], changes: &Changes) -> Changes {
    let accounts: Vec<(&str, &Value)> = fields.iter().filter_map(|f| Some((f["key"].as_str()?, &f["value"]))).filter(|(k, _)| k.starts_with("sync.accounts.")).collect();
    let group = |v: &Value| group_key(v.as_str().unwrap_or_default());
    let mut touched = std::collections::BTreeSet::new();
    for (key, to) in changes {
        if let Some(name) = key.strip_prefix("sync.environments.") {
            touched.insert(name.to_string());
        } else if key.starts_with("sync.accounts.") {
            touched.insert(group(to));
            touched.extend(accounts.iter().find(|(k, _)| k == key).map(|(_, v)| group(v)));
        }
    }
    touched.remove("");
    let mut out: Changes = accounts.iter().filter(|(_, v)| touched.contains(&group(v))).map(|(k, v)| (k.to_string(), (*v).clone())).collect();
    for name in touched {
        let key = format!("sync.environments.{name}");
        if let Some(v) = super::value(fields, &key) {
            out.insert(key, v.clone());
        }
    }
    out
}

/// The window's calls for the asked `sync.` values: environments off, then all moves at once, then environments on,
/// so no pass between two steps shares more than the request asks.
pub(super) fn steps(changes: &Changes) -> Result<Vec<Step>, String> {
    let (mut first, mut moves, mut last) = (vec![], vec![], vec![]);
    for (key, value) in changes {
        let cannot = || format!("This version of Lydra cannot set {key}.");
        if key == INTERVAL {
            let secs = value.as_str().and_then(|v| v.parse().ok()).ok_or_else(cannot)?;
            first.push(Step::Settings(SettingsPatch { sync_interval_secs: Some(secs), ..Default::default() }));
        } else if let Some(group) = key.strip_prefix("sync.environments.") {
            let on = value.as_bool().ok_or_else(cannot)?;
            if on { &mut last } else { &mut first }.push(Step::Environments(group.into(), on));
        } else {
            let id = key.strip_prefix("sync.accounts.").and_then(|k| k.strip_suffix(".group")).ok_or_else(cannot)?;
            moves.push((id.to_string(), Some(value.as_str().ok_or_else(cannot)?.to_string())));
        }
    }
    if !moves.is_empty() {
        first.push(Step::Moves(moves));
    }
    first.extend(last);
    Ok(first)
}
