//! lydrad: single instance, tokens and config on first start, scheduler plus API,
//! clean shutdown on SIGTERM or SIGINT (Windows: `lydrad --stop`).
use crate::config::Config;
use crate::core::Hub;
use crate::runner::{self, Reason};
use crate::secrets::Secrets;
use crate::store::{self, Store};
use crate::{auth, relay, scheduler, tls};
use fs2::FileExt;
use std::sync::Arc;
use std::time::Duration;

fn die(msg: &str) -> ! {
    eprintln!("lydrad: {msg}");
    std::process::exit(1);
}

#[cfg(windows)]
fn hostname() -> String {
    std::env::var("COMPUTERNAME").ok().filter(|n| !n.is_empty()).unwrap_or_else(|| "unknown".into())
}

#[cfg(unix)]
fn hostname() -> String {
    let mut b = [0u8; 256];
    // SAFETY: the buffer is 256 bytes and gethostname gets that length.
    let ok = unsafe { libc::gethostname(b.as_mut_ptr().cast(), b.len() - 1) } == 0;
    let n = b.iter().position(|c| *c == 0).unwrap_or(0);
    match ok {
        true if n > 0 => String::from_utf8_lossy(&b[..n]).into_owned(),
        _ => "unknown".into(),
    }
}

pub fn main() {
    tls::init();
    let root = store::root(std::env::consts::OS, &|k| std::env::var(k).ok()).unwrap_or_else(|e| die(&e));
    let store = Store::new(root).unwrap_or_else(|e| die(&e));
    #[cfg(windows)]
    if std::env::args().nth(1).as_deref() == Some("--stop") {
        std::process::exit(stop(&store));
    }
    // 700: the socket and token files inside are not reachable by other users. Windows: the profile folder's own
    // permissions do that.
    let prep = || -> std::io::Result<()> {
        store::ensure(&store.root)?;
        #[cfg(unix)]
        std::fs::set_permissions(&store.root, std::os::unix::fs::PermissionsExt::from_mode(0o700))?;
        Ok(())
    };
    prep().unwrap_or_else(|e| die(&format!("cannot prepare the store folder: {:?}", e.kind())));
    // `read`: Windows refuses to lock a file that is open for append only.
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .read(true)
        .append(true)
        .open(store.lock())
        .unwrap_or_else(|e| die(&format!("cannot open the lock file: {:?}", e.kind())));
    // Windows: `store::in_use` holds the lock for a moment, which is no other lydrad.
    let tries = if cfg!(windows) { 10 } else { 1 };
    let locked = (0..tries).any(|i| {
        if i > 0 {
            std::thread::sleep(Duration::from_millis(50));
        }
        lock.try_lock_exclusive().is_ok()
    });
    if !locked {
        die(&format!("another lydrad already runs on {}", store.root.display()));
    }
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap_or_else(|_| die("cannot start the async runtime"));
    let code = rt.block_on(run(store));
    drop(lock);
    std::process::exit(code);
}

/// `lydrad --stop`: asks the running lydrad to stop and waits until it did. The app and the installer call it.
#[cfg(windows)]
fn stop(store: &Store) -> i32 {
    use crate::client::{Client, Who};
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap_or_else(|_| die("cannot start the async runtime"));
    let _ = rt.block_on(async { Client::local(store, &Who::Owner)?.post("/v1/shutdown", serde_json::json!({})).await });
    // The lock is the answer: a lydrad that hangs, or one that never got the request, still holds it.
    for _ in 0..200 {
        if !store::in_use(store) {
            return 0;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    1
}

#[cfg(windows)]
async fn stop_asked(hub: &Hub) {
    hub.shutdown.notified().await;
}

#[cfg(unix)]
async fn stop_asked(_: &Hub) {
    use tokio::signal::unix::{signal, SignalKind};
    let (Ok(mut term), Ok(mut int)) = (signal(SignalKind::terminate()), signal(SignalKind::interrupt())) else {
        die("cannot install signal handlers")
    };
    tokio::select! { _ = term.recv() => {}, _ = int.recv() => {} }
}

async fn run(store: Store) -> i32 {
    let cfg = match Config::load(&store.config()) {
        Ok(c) if store.config().exists() => c,
        Ok(_) => {
            let c = Config::seed(crate::channels::can_banner(), std::env::var("LYDRA_REMOTE").is_ok_and(|v| v == "1"));
            if let Err(e) = c.save(&store.config()) {
                die(&format!("cannot write config.json: {:?}", e.kind()));
            }
            c
        }
        Err(e) => die(&e),
    };
    let mut secrets = Secrets::load(&store.secrets()).unwrap_or_else(|e| die(&format!("secrets.json: {:?}", e.kind())));
    let fresh = auth::ensure(&store, &mut secrets).unwrap_or_else(|e| die(&format!("cannot write tokens: {:?}", e.kind())));
    let hub = Hub::new(store, hostname(), cfg, secrets);
    hub.log(&format!("lydrad {} starting on {}", crate::VERSION, hub.store.root.display()));
    if fresh {
        hub.log("tokens created: owner.token and agent.token");
        // First start only: confirms the install, since a working hub shows no other sign.
        let h = hub.clone();
        tokio::spawn(async move {
            let msg = "Scripts and agents can now send notifications and add jobs on this machine.";
            let _ = h.notify("lydrad", "Background hub is on", msg, None, None, None, None, None).await;
        });
    }
    if !runner::disclaim_available() {
        hub.log("responsibility disclaim is unavailable; jobs spawn normally and may prompt in Lydra's name");
    }

    // The local connection needs the certificate. Made here, before two listeners can both make one.
    if cfg!(windows) {
        if let Err(e) = tls::load_or_create(&hub.store.tls_dir()) {
            die(&format!("cannot prepare the local connection: {:?}", e.kind()));
        }
    }

    let (stop_tx, stop_rx) = tokio::sync::watch::channel(false);
    let sched = tokio::spawn(scheduler::run(hub.clone(), stop_rx.clone()));
    let servers = vec![
        tokio::spawn(serve("local", crate::api::serve_local(hub.clone(), stop_rx.clone()), hub.clone())),
        tokio::spawn(remote(hub.clone(), stop_rx.clone())),
        tokio::spawn(relay::run(hub.clone(), stop_rx.clone())),
    ];

    stop_asked(&hub).await;
    hub.log("shutting down");

    let _ = stop_tx.send(true);
    // No new run can start after this flag. It is set under `hub.jobs`, so a `start` that saw
    // it unset has finished `begin` before stop_all looks. SIGTERM to every job group; each
    // run task then marks its state interrupted. A job that ignores SIGTERM gets SIGKILL
    // after 10 s, so 15 s covers it.
    {
        let _g = hub.jobs.lock().unwrap();
        hub.shutting_down.store(true, std::sync::atomic::Ordering::SeqCst);
    }
    for _ in 0..150 {
        hub.runs.stop_all(Reason::Shutdown);
        if hub.runs.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let _ = tokio::time::timeout(Duration::from_secs(3), async {
        let _ = sched.await;
        for s in servers {
            let _ = s.await;
        }
    })
    .await;
    let _ = std::fs::remove_file(if cfg!(windows) { hub.store.port() } else { hub.store.socket() });
    hub.log("stopped");
    0
}

/// Logs the kind of a server error, so a dead listener is not silent.
async fn serve(what: &str, f: impl std::future::Future<Output = std::io::Result<()>>, hub: Arc<Hub>) {
    if let Err(e) = f.await {
        hub.log(&format!("{what} server stopped: {:?}", e.kind()));
    }
}

/// Keeps the HTTPS listener in step with `config.remote`: started when enabled, replaced on a
/// port change, stopped (open connections dropped) when disabled.
async fn remote(hub: Arc<Hub>, mut stop: tokio::sync::watch::Receiver<bool>) {
    let mut rx = hub.remote.subscribe();
    loop {
        let cur = rx.borrow_and_update().clone();
        let srv = cur.enabled.then(|| {
            hub.log(&format!("HTTPS API on port {}", cur.port));
            tokio::spawn(serve("https", crate::api::serve_remote(hub.clone(), cur.port), hub.clone()))
        });
        let stopped = tokio::select! {
            r = rx.changed() => r.is_err(),
            _ = stop.wait_for(|v| *v) => true,
        };
        if let Some(s) = srv {
            // Awaited so the port is free before a new listener binds it.
            s.abort();
            let _ = s.await;
        }
        if stopped {
            return;
        }
    }
}
