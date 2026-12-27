//! The bundle's `lydrad`: the daemon lives in the `hub` crate; this only gives it a name in the app.
// No console window on Windows.
#![cfg_attr(windows, windows_subsystem = "windows")]

fn main() {
    hub::daemon::main()
}
