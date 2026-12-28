//! Lydra hub core: store, history, routes, channels, secrets, jobs and the daemon. No Tauri dependency.
/// The one version of lydrad. The window compares its running daemon against this.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub mod auth;
pub mod channels;
pub mod config;
pub mod history;
pub mod jobs;
pub mod log;
pub mod routes;
pub mod secrets;
pub mod setup;
pub mod setup_api;
pub mod store;
pub mod tls;

pub mod api;
pub mod channels_api;
pub mod cli;
pub mod client;
pub mod core;
pub mod daemon;
pub mod hosts;
#[cfg(windows)]
mod job_windows;
pub mod mcp;
pub mod relay;
pub mod runner;
pub mod scheduler;
