# 0001. Stack and ground rules

- **Status:** accepted
- **Date:** 2026-11-29
- **Deciders:** the owner

## Context

People with several Claude accounts run the Claude desktop app once per account, each with its own data folder. Their sessions stay apart, and each account's limits live in a different place. Existing tools switch one account in and out, or route requests through a proxy. Lydra runs the accounts side by side instead.

The app must run on macOS, Windows and Linux, live in the tray, start at login and update itself.

Amended 2026-12-19: Lydra also becomes the background hub for the owner's scripts and agents. A headless daemon, lydrad, records and delivers notifications and runs jobs. It runs on macOS and in Docker. The window views it. ADR 0002 holds the hub's invariants.

## Decision

- **Stack:** Tauri 2 with a Rust core and a React UI, built with pnpm and Vite.
- **Claude only, for accounts.** The Claude-specific code sits in one Rust module. There is no adapter layer for other clients. The hub (`hub/` crate) is not Claude-specific and holds no Claude code.
- **No tokens, ever.** Lydra never reads, copies, stores or sends Claude tokens or cookies. It asks for no Claude sign-in. Usage comes from files on disk.
- **Network calls.** Lydra calls only the update endpoint, the channels the user configures (Telegram, webhooks) and the user's own hosts (other lydrad instances). Amended 2026-12-19: before the hub, its only network call was the update check. Amended 2026-12-29: the update endpoint also covers the `tools` release of the same repo, from which Lydra downloads its built-in tools (ADR 0005).
- **Companion to Lydra Band.** Lydra works alone. When the Lydra Band mod is installed, Lydra reads its limits and frame files for reset times, the model-scoped weekly limit and the shared account frame.
- **Fail closed.** If Lydra cannot tell whether a Claude window runs, it treats every window as running and writes nothing. Amended 2026-12-22: sync lists the windows again before each update, move or delete of a session, because a window can open during a pass.
- **Session backups.** Sync saves a session before it overwrites it. Added 2026-12-22: it keeps the newest 10 backups per session and account, for at most 30 days. Before, 30 days was the only limit, and one busy session collected 735 copies. The cost: a very active session has less time to go back.
- **Platforms.** macOS has full sync in v1. Windows and Linux ship with sync off until a spike confirms Claude's folders and launch behaviour there. lydrad runs on macOS (LaunchAgent) and in a Linux Docker image. The Windows and Linux app builds compile the hub client out. Amended 2026-12-27: the Windows spike passed for Open, on Claude 20.3155.1.0. Lydra starts Claude's app alias with `--user-data-dir`, and a second start on the same folder brings the open window forward, also from the tray. A tester confirmed this and the folder repair on a Windows PC the same day. Sync stays off on Windows: it still needs directory links and a polite quit. Amended 2026-12-27: the Linux spike passed for Open, on Claude 20.3155.1 and Debian 13 with Xfce (X11). Lydra starts `claude-desktop` in the same way, and a second start brings the open window forward. Claude joins its whole command line into one string there, so Lydra splits it before it reads the folder. Sync stays off on Linux. Amended 2026-12-27: the hub runs on Linux too. Lydra starts `lydrad` as a systemd user service, not inside the app, so jobs go on when the user quits Lydra. The window hides launchd jobs and live sessions there: launchd is macOS only, and live sessions need their own spike. Linux without systemd has no hub. Amended 2026-12-27: the hub runs on Windows too, as its own process, so jobs go on when the user quits Lydra. No system service: that needs administrator rights and runs outside the user's session.
- **Sign-in on Linux.** Added 2026-12-27: a `claude://` link starts the program in Claude's desktop entry, so it opens the default account. When Lydra opens another account that waits for its sign-in, it puts a copy of that entry in the user's `applications` folder, with the account's data folder in it. The link goes from the browser to Claude, and Lydra never gets it. The copy goes after the sign-in, after 10 minutes, when the account is removed, when Lydra opens another account, and when Lydra starts or quits. A logout or a crash in those 10 minutes leaves it until Lydra starts again. While it is there, the Claude entry in the app menu opens that account too. Lydra never changes an entry that the user made. A line in `mimeapps.list` does not work: Claude writes its own line at each start.
- **Account folders on Windows.** Added 2026-12-27: they live in `<home>\.lydra`. Claude for Windows is a packaged app, and Windows sends the new files it writes in `AppData\Roaming` to a private copy that Lydra does not see. Claude's own `Claude-Data` folder has no such redirect, but Claude tells users they can delete it after an uninstall.

## Alternatives considered

- **Electron:** mature updater and tray, but about 150 MB per app and heavy memory use.
- **Wails (Go):** could reuse Go code from similar tools, but has no official updater or autostart.
- **Native per OS (Swift, WinUI, GTK):** best look on each OS, but three codebases to keep in step.
- **Read usage with the account's token:** gives live numbers without the mod, but breaks the no-tokens rule and needs risky access.

## Consequences

**Positive:**

- One codebase for three OSes, and a small app.
- Users give Lydra no credentials, so a bug or a leak in Lydra cannot expose an account.
- Fail-closed detection protects running Claude windows from writes.

**Negative / accepted trade-offs:**

- Without Lydra Band, limits show only percentages from Claude's local history, with no reset times.
- Linux tray icons may not deliver click events on every desktop.
- Windows and Linux users get no sync yet.

**Follow-ups:**

- Test sign-in to a second account on Windows. The browser returns through a `claude://` link that names no data folder, so it can reach the default account.
- Test a real sign-in to a second account on Linux. Only links without sign-in data are tested.
- Test on Linux: a second sign-in of an account that signed out. Lydra now reads the sign-out, so it routes that sign-in too.
- Test Open on Linux with GNOME, KDE and Wayland.
