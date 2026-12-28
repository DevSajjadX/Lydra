//! The app's own settings, under the names the Settings page shows.
use super::{field, named};
use crate::choices::word;
use crate::settings::{SettingsPatch, LOG_TIME_FORMATS};
use hub::setup_api::Changes;
use serde_json::{json, Map, Value};

/// `os` is `std::env::consts::OS`; `login`: Open at login works in this build.
pub fn fields(s: &crate::settings::Settings, os: &str, login: bool, icons: &[&str]) -> Vec<Value> {
    let f = |key: &str, label: &str, kind: &str, value: Value, help: &str, more: Value| field(format!("app.{key}"), "Lydra", label, kind, value, help, more);
    let only = |list: &str, ids: &[&str]| json!({ "options": named(list).into_iter().filter(|o| ids.iter().any(|id| o["id"] == *id)).collect::<Vec<_>>() });
    let mac = os == "macos";
    let hidden = word("/settings/openAtLogin/help").replace("{place}", if mac { "menu bar" } else { "tray" });
    let mut at_login = f("openAtLogin", word("/settings/openAtLogin/label"), "bool", json!(s.open_at_login), &hidden, json!({}));
    if !login {
        at_login["locked"] = json!(word("/settings/openAtLogin/unavailable"));
    }
    let mut out = vec![at_login];
    if mac {
        out.push(f("showInDock", word("/settings/showInDock/label"), "bool", json!(s.show_in_dock), word("/settings/showInDock/help"), json!({})));
    }
    let icon = word(if mac { "/settings/trayIcon/mac" } else { "/settings/trayIcon/other" });
    let updates = format!("{} Off means you install each update yourself.", word("/settings/autoUpdate/help"));
    out.extend([
        f("autoUpdate", word("/settings/autoUpdate/label"), "bool", json!(s.auto_update), &updates, json!({})),
        f("trayIcon", icon, "choice", json!(s.tray_icon), "How the icon shows your limits.", only("trayIcons", icons)),
        f("logTime", word("/settings/logTimeFormat/label"), "choice", json!(s.log_time_format), word("/settings/logTimeFormat/help"), only("logTimes", &LOG_TIME_FORMATS)),
    ]);
    out
}

/// The Settings page's one save, for the asked `app.` values.
pub fn patch(changes: &Changes) -> Result<Option<SettingsPatch>, String> {
    let mut out = Map::new();
    for (key, value) in changes {
        let name = match key.as_str() {
            "app.openAtLogin" => "openAtLogin",
            "app.showInDock" => "showInDock",
            "app.autoUpdate" => "autoUpdate",
            "app.trayIcon" => "trayIcon",
            "app.logTime" => "logTimeFormat",
            _ => return Err(format!("This version of Lydra cannot set {key}.")),
        };
        out.insert(name.into(), value.clone());
    }
    if out.is_empty() {
        return Ok(None);
    }
    serde_json::from_value(Value::Object(out)).map(Some).map_err(|_| "A value is not one Lydra can save.".into())
}
