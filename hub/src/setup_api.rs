//! Setup requests (ADR 0002): the app publishes which settings exist, an agent asks for new values, the owner
//! approves or dismisses them in the window. The hub knows no setting by name and applies none.
use crate::api::{bad, internal, parse, ApiErr, Res};
use crate::auth::{self, Origin, Scope};
use crate::core::Hub;
use crate::jobs;
use axum::body::Bytes;
use axum::extract::{Extension, State};
use axum::http::StatusCode;
use axum::Json;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::sync::Arc;

const MAX_TEXT: usize = 1024;
const MAX_LIST: usize = 50;
const MAX_WHY: usize = 300;
pub const ALREADY: &str = "Lydra is already set up like this.";

pub type Changes = BTreeMap<String, Value>;

/// `setup.json`.
#[derive(Default, Serialize, Deserialize)]
struct Published {
    at: Option<String>,
    fields: Vec<Value>,
    steps: Vec<String>,
    last: Option<Value>,
}

/// `setup-ask.json`: the one request that waits.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Waiting {
    changes: Changes,
    why: Option<String>,
    created: String,
    added_by: Origin,
}

/// Over the changes alone, so the owner's approval binds to what they saw (keys are sorted).
fn hash(changes: &Changes) -> String {
    auth::hex(&Sha256::digest(serde_json::to_vec(changes).unwrap_or_default()))
}

/// A file that cannot be read counts as not there. The log gets the kind only.
fn read<T: DeserializeOwned>(hub: &Hub, path: &std::path::Path, what: &str) -> Option<T> {
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Err(e) => {
            hub.log(&format!("{what} read failed: {:?}", e.kind()));
            return None;
        }
    };
    serde_json::from_slice(&bytes).map_err(|e| hub.log(&format!("{what} read failed: {:?}", e.classify()))).ok()
}

fn write<T: Serialize>(path: &std::path::Path, value: &T) -> Result<(), ApiErr> {
    let bytes = serde_json::to_vec_pretty(value).map_err(|_| internal())?;
    crate::store::write_atomic(path, &bytes).map_err(|_| internal())
}

/// Free text an agent wrote. The joiners stay, as in a job's folder: Persian and emoji need them.
fn clean(text: &str, max: usize) -> bool {
    text.chars().count() <= max && !text.chars().any(|c| jobs::is_hidden(c) && !matches!(c, '\u{200c}' | '\u{200d}'))
}

/// Each key and value against the published fields. The hub asks before it stores, the app before it applies.
pub fn check(fields: &[Value], changes: &Changes) -> Result<(), String> {
    for (key, v) in changes {
        let Some(f) = fields.iter().find(|f| f["key"] == key.as_str()) else {
            return Err(if clean(key, 100) {
                format!("Lydra has no setting named {key}. Setup show lists them.")
            } else {
                "A setting name is not valid. Setup show lists them.".into()
            });
        };
        if let Some(why) = f["locked"].as_str() {
            return Err(format!("{key} is locked: {why}"));
        }
        let text = |v: &Value| v.as_str().is_some_and(|s| clean(s, MAX_TEXT));
        let allowed = match f["kind"].as_str() {
            Some("bool") => (!v.is_boolean()).then(|| "true or false".to_string()),
            Some("number") => {
                let (min, max) = (f["min"].as_i64().unwrap_or(i64::MIN), f["max"].as_i64().unwrap_or(i64::MAX));
                (!v.as_i64().is_some_and(|n| (min..=max).contains(&n))).then(|| format!("a whole number from {min} to {max}"))
            }
            Some("choice") => {
                let ids: Vec<&str> = f["options"].as_array().into_iter().flatten().filter_map(|o| o["id"].as_str()).collect();
                (!v.as_str().is_some_and(|s| ids.contains(&s))).then(|| format!("one of: {}", ids.join(", ")))
            }
            Some("time") => v.as_str().is_none_or(|s| jobs::parse_at(s).is_err()).then(|| "a time like 10:37".to_string()),
            Some("text") => {
                let max = f["max"].as_u64().map_or(MAX_TEXT, |m| m as usize);
                // The word for an empty value cannot also be a value: the two would read the same.
                let none = f["none"].as_str().map(|n| n.to_lowercase());
                if v.as_str().is_some_and(|s| Some(s.trim().to_lowercase()) == none) {
                    return Err(format!("\"{}\" is a reserved word in {key}. Send \"\" for none, or another text.", f["none"].as_str().unwrap_or_default()));
                } else {
                    (!v.as_str().is_some_and(|s| clean(s, max))).then(|| format!("a text of at most {max} characters, without hidden characters"))
                }
            }
            Some("list") => (!v.as_array().is_some_and(|a| a.len() <= MAX_LIST && a.iter().all(text)))
                .then(|| format!("a list of at most {MAX_LIST} texts, each at most {MAX_TEXT} characters, without hidden characters")),
            _ => Some("a value this version of Lydra does not know".to_string()),
        };
        if let Some(a) = allowed {
            return Err(format!("{key} must be {a}."));
        }
    }
    Ok(())
}

pub(crate) async fn show(State(hub): State<Arc<Hub>>, Extension(scope): Extension<Scope>) -> Res {
    let _g = hub.setup.lock().unwrap();
    let p: Published = read(&hub, &hub.store.setup(), "setup").unwrap_or_default();
    let waiting = read::<Waiting>(&hub, &hub.store.setup_ask(), "setup request").map(|w| {
        // Another agent's folder and session are the owner's to see.
        let by = if scope.is_owner() { json!(w.added_by) } else { json!({ "app": w.added_by.app, "appName": w.added_by.app_name }) };
        json!({ "changes": w.changes, "why": w.why, "hash": hash(&w.changes), "created": w.created, "addedBy": by })
    });
    Ok(Json(json!({ "at": p.at, "fields": p.fields, "steps": p.steps, "waiting": waiting, "last": p.last })))
}

#[derive(Deserialize)]
struct PublishReq {
    fields: Vec<Value>,
    steps: Vec<String>,
}

pub(crate) async fn publish(State(hub): State<Arc<Hub>>, body: Bytes) -> Res {
    let r: PublishReq = parse(&body)?;
    let _g = hub.setup.lock().unwrap();
    let old: Published = read(&hub, &hub.store.setup(), "setup").unwrap_or_default();
    write(&hub.store.setup(), &Published { at: Some(auth::now()), fields: r.fields, steps: r.steps, last: old.last })?;
    Ok(Json(json!({ "published": true })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AskReq {
    changes: Changes,
    #[serde(default)]
    why: Option<String>,
}

fn refuse(code: StatusCode, sentence: impl Into<String>) -> ApiErr {
    ApiErr(code, sentence.into())
}

pub(crate) async fn ask(State(hub): State<Arc<Hub>>, Extension(origin): Extension<Origin>, body: Bytes) -> Res {
    let r: AskReq = parse(&body)?;
    if r.why.as_deref().is_some_and(|w| !clean(w, MAX_WHY)) {
        return Err(bad(&format!("Why must be at most {MAX_WHY} characters, without line breaks or hidden characters.")));
    }
    let app_name = origin.app_name.clone();
    let changes = {
        let _g = hub.setup.lock().unwrap();
        let p: Published = read(&hub, &hub.store.setup(), "setup").unwrap_or_default();
        if p.at.is_none() {
            return Err(refuse(StatusCode::BAD_REQUEST, "Lydra has not listed its settings yet. Open the Lydra app, then try again."));
        }
        let mut changes = r.changes;
        for (key, v) in &mut changes {
            if p.fields.iter().any(|f| f["key"] == key.as_str() && f["kind"] == "text") {
                if let Some(s) = v.as_str() {
                    *v = s.trim().into();
                }
            }
        }
        check(&p.fields, &changes).map_err(|m| refuse(StatusCode::BAD_REQUEST, m))?;
        changes.retain(|k, v| !p.fields.iter().any(|f| f["key"] == k.as_str() && f["value"] == *v));
        if changes.is_empty() {
            return Err(refuse(StatusCode::BAD_REQUEST, ALREADY));
        }
        let old = read::<Waiting>(&hub, &hub.store.setup_ask(), "setup request");
        if old.is_some_and(|w| w.added_by.app != origin.app) {
            return Err(refuse(StatusCode::CONFLICT, "Another app's setup request is waiting. The owner answers it first."));
        }
        let w = Waiting { changes, why: r.why, created: auth::now(), added_by: origin };
        write(&hub.store.setup_ask(), &w)?;
        w.changes
    };
    let msg = format!("{app_name} asks to set up Lydra. Open Needs You in Lydra to review it.");
    let h = hub.clone();
    tokio::spawn(async move {
        let _ = h.notify("lydrad", "Setup waiting for approval", &msg, None, None, None, None, None).await;
    });
    Ok(Json(json!({ "result": "waiting", "changes": changes })))
}

#[derive(Deserialize)]
struct CloseReq {
    hash: String,
    result: String,
}

pub(crate) async fn close(State(hub): State<Arc<Hub>>, body: Bytes) -> Res {
    let r: CloseReq = parse(&body)?;
    if !matches!(r.result.as_str(), "approved" | "dismissed") {
        return Err(bad("invalid-body"));
    }
    let _g = hub.setup.lock().unwrap();
    let waiting = read::<Waiting>(&hub, &hub.store.setup_ask(), "setup request");
    let Some(w) = waiting.filter(|w| hash(&w.changes) == r.hash) else {
        return Err(ApiErr::new(StatusCode::CONFLICT, "changed"));
    };
    let mut p: Published = read(&hub, &hub.store.setup(), "setup").unwrap_or_default();
    std::fs::remove_file(hub.store.setup_ask()).map_err(|_| internal())?;
    p.last = Some(json!({ "result": r.result, "at": auth::now(), "changes": w.changes }));
    write(&hub.store.setup(), &p)?;
    Ok(Json(json!({ "closed": true })))
}
