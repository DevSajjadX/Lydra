//! Delivers one notification to one channel. Errors become a short kind
//! (`connect`, `timeout`, `status:<code>`, `body`, ...), never the error text:
//! a reqwest error holds the URL, and a Telegram URL holds the bot token.
use crate::config::{Channel, Kind};
use crate::history::Entry;
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(10);

pub fn client() -> reqwest::Client {
    crate::tls::init();
    reqwest::Client::builder()
        .timeout(TIMEOUT)
        // A redirect would resend the webhook's bearer secret to whatever host it names.
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .expect("reqwest client")
}

fn kind_of(e: reqwest::Error) -> String {
    let e = e.without_url();
    if e.is_timeout() {
        "timeout"
    } else if e.is_connect() {
        "connect"
    } else if e.is_body() || e.is_decode() {
        "body"
    } else {
        "request"
    }
    .to_string()
}

async fn send(req: reqwest::RequestBuilder) -> Result<(), String> {
    let resp = req.send().await.map_err(kind_of)?;
    let st = resp.status();
    if st.is_success() {
        Ok(())
    } else {
        Err(format!("status:{}", st.as_u16()))
    }
}

/// `Ok(())` when delivered; `Err(kind)` otherwise. `secret` is `secrets.json` `channel.<name>`.
pub async fn deliver(
    http: &reqwest::Client,
    ch: &Channel,
    secret: Option<&str>,
    e: &Entry,
) -> Result<(), String> {
    // On a phone, "scan failed" alone does not say which machine.
    let title = match &e.via {
        Some(v) => format!("{} · {}", e.title, v.host),
        None => e.title.clone(),
    };
    match ch.kind {
        Kind::Desktop => banner(&title, &e.message).await,
        Kind::Telegram => {
            let token = secret.ok_or("no-secret")?;
            let chat = ch.chat_id.as_deref().ok_or("no-chat")?;
            let body = serde_json::json!({
                "chat_id": chat,
                "text": format!("{title}\n{}", e.message),
            });
            let url = format!("https://api.telegram.org/bot{token}/sendMessage");
            send(
                http.post(url)
                    .header("content-type", "application/json")
                    .body(body.to_string()),
            )
            .await
        }
        Kind::Webhook => {
            let url = ch.url.as_deref().ok_or("no-url")?;
            let body = serde_json::to_string(&Entry { added_by: None, ..e.clone() }).map_err(|_| "body".to_string())?;
            let mut req = http
                .post(url)
                .header("content-type", "application/json")
                .body(body);
            if let Some(t) = secret {
                req = req.bearer_auth(t);
            }
            send(req).await
        }
    }
}

/// Must match `identifier` in `src-tauri/tauri.conf.json`: macOS and Windows show the banner as that app.
#[cfg(all(any(target_os = "macos", windows), not(test)))]
const BUNDLE_ID: &str = "io.github.esi-abolfazl.lydra";

/// Desktop banner as the Lydra app, also used by the CLI when lydrad is down.
/// The text goes straight to the notification API, so nothing is parsed as script.
/// Unit tests get the unsupported stub below, so they never show a banner.
#[cfg(all(target_os = "macos", not(test)))]
pub async fn banner(title: &str, message: &str) -> Result<(), String> {
    static SET: std::sync::Once = std::sync::Once::new();
    let (title, message) = (title.to_string(), message.to_string());
    let run = tokio::task::spawn_blocking(move || {
        // An "already set" error only means another call got there first.
        SET.call_once(|| {
            let _ = mac_notification_sys::set_application(BUNDLE_ID);
        });
        mac_notification_sys::Notification::new().title(&title).message(&message).send().map(|_| ())
    });
    match tokio::time::timeout(TIMEOUT, run).await {
        Err(_) => Err("timeout".into()),
        Ok(Ok(Ok(()))) => Ok(()),
        Ok(_) => Err("send".into()),
    }
}

/// Desktop banner through the session's notification service.
#[cfg(all(target_os = "linux", not(test)))]
pub async fn banner(title: &str, message: &str) -> Result<(), String> {
    let (title, message) = (title.to_string(), message.to_string());
    let run = tokio::task::spawn_blocking(move || {
        // Most services read the body as markup: a link or a `<` from an agent must show as text.
        let plain = notify_rust::get_capabilities().is_ok_and(|c| !c.iter().any(|c| c == "body-markup"));
        let body = if plain { message } else { message.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;") };
        notify_rust::Notification::new()
            // Not the app's own name, and no desktop entry hint: GNOME removes the banner of an app it knows as soon as
            // the sender leaves the bus, which is right after this call.
            .appname("Lydra hub")
            .icon("Lydra")
            .summary(&title)
            .body(&body)
            .show()
            .map(|_| ())
    });
    match tokio::time::timeout(TIMEOUT, run).await {
        Err(_) => Err("timeout".into()),
        Ok(Ok(Ok(()))) => Ok(()),
        Ok(_) => Err("send".into()),
    }
}

/// Desktop banner as the Lydra app. The text is set as text, never parsed as markup.
#[cfg(all(windows, not(test)))]
pub async fn banner(title: &str, message: &str) -> Result<(), String> {
    static SET: std::sync::Once = std::sync::Once::new();
    let (title, message) = (title.to_string(), message.to_string());
    let run = tokio::task::spawn_blocking(move || {
        // Windows drops the banner of an app it does not know. The installer's Start menu shortcut names Lydra, but the
        // user can delete it.
        SET.call_once(|| {
            let key = windows_registry::CURRENT_USER.create(format!(r"Software\Classes\AppUserModelId\{BUNDLE_ID}"));
            let _ = key.and_then(|k| k.set_string("DisplayName", "Lydra"));
        });
        // `subtitle` is the first line under the title; `body` would leave an empty one above it.
        notify_rust::Notification::new().app_id(BUNDLE_ID).summary(&title).subtitle(&message).show().map(|_| ())
    });
    match tokio::time::timeout(TIMEOUT, run).await {
        Err(_) => Err("timeout".into()),
        Ok(Ok(Ok(()))) => Ok(()),
        Ok(_) => Err("send".into()),
    }
}

/// Can this machine show a banner? Linux needs a session bus, which a container does not have.
pub fn can_banner() -> bool {
    let set = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty());
    match std::env::consts::OS {
        "macos" | "windows" => true,
        "linux" => {
            set("DBUS_SESSION_BUS_ADDRESS").is_some()
                || set("XDG_RUNTIME_DIR").is_some_and(|d| std::path::Path::new(&d).join("bus").exists())
        }
        _ => false,
    }
}

#[cfg(any(not(any(target_os = "macos", target_os = "linux", windows)), test))]
pub async fn banner(_title: &str, _message: &str) -> Result<(), String> {
    Err("unsupported".into())
}
