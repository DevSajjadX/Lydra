//! What each channel of this Mac hears. Its address, chat ID and token are never read into a setting.
use super::{field, named, Step};
use crate::choices::word;
use hub::setup_api::Changes;
use serde_json::{json, Map, Value};

/// `channels`: as `GET /v1/channels` lists them.
pub fn fields(channels: &[Value]) -> Vec<Value> {
    let mut out = vec![];
    for c in channels {
        let Some(name) = c["name"].as_str() else { continue };
        for (key, at, label, list, help) in [
            ("reach", "default", word("/settings/channelReach/label"), "reach", "Which sources send to this channel."),
            ("level", "level", word("/settings/channelLevel/label"), "level", "Which notifications this channel delivers."),
        ] {
            out.push(field(format!("channels.{name}.{key}"), "Channels", &format!("{name}: {label}"), "choice", c[at].clone(), help,
                json!({ "options": named(list) })));
        }
    }
    out
}

/// One write of the Channels page for each asked channel. `there` never creates a channel that was removed.
pub(super) fn steps(channels: &[Value], changes: &Changes) -> Result<Vec<Step>, String> {
    let mut bodies: std::collections::BTreeMap<&str, Map<String, Value>> = Default::default();
    for (key, value) in changes {
        let cannot = || format!("This version of Lydra cannot set {key}.");
        let (name, what) = key.strip_prefix("channels.").and_then(|k| k.rsplit_once('.')).ok_or_else(cannot)?;
        let at = match what {
            "reach" => "default",
            "level" => "level",
            _ => return Err(cannot()),
        };
        bodies.entry(name).or_default().insert(at.into(), value.clone());
    }
    bodies
        .into_iter()
        .map(|(name, mut body)| {
            let kind = channels.iter().find(|c| c["name"] == name).map(|c| c["kind"].clone()).ok_or(super::CHANGED)?;
            body.insert("kind".into(), kind);
            body.insert("expect".into(), json!("there"));
            Ok(Step::Channel(name.into(), Value::Object(body)))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    #[test]
    fn a_channels_secrets_never_reach_the_published_list() {
        let listed = [json!({ "name": "hook", "kind": "webhook", "default": "all", "level": "warn", "secret": true,
            "url": "https://hooks.example.com/T0/SECRET-path", "chatId": "-100998877", "storedFor": ["job.x"] })];
        let out = super::fields(&listed);
        assert_eq!(out.len(), 2);
        let text = serde_json::to_string(&out).unwrap();
        for secret in ["SECRET", "hooks.example.com", "-100998877"] {
            assert!(!text.contains(secret), "{secret}");
        }
    }
}
