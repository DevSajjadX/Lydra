# 0005. Built-in tools ship on their own channel, and the user's off always wins

- **Status:** accepted
- **Date:** 2026-12-29
- **Deciders:** the owner

## Invariants

- **A tool release is never the "latest" release.** Tools publish to the prerelease `tools`. Wrong code: a normal release for a tool, which breaks the app updater. Checked in `.github/workflows/tools.yml`.
- **Nothing is downloaded or runs before the first-launch step is answered** (`tools_accepted`). Wrong code: a pass that reads the tool list without it.
- **A pass never turns a tool on.** Only the user's Continue, switch, Enable or approved setup request does. Wrong code: a "repair" that adds a missing job or enables a disabled plugin.
- **On and off are read from Claude and from lydrad, never from Lydra's settings.** `tools_wanted` is an open install request, never the state. Wrong code: a saved `enabled` flag that disagrees with them.
- **A "no" during an install wins.** The install asks again before it turns the tool on, under the lock `CHANGING`. No download runs inside that lock, so "off" takes effect at once. Wrong code: enabling after a download without that question, or a download under `CHANGING`.
- **Built-in tools always update by themselves.** The app's own `auto_update` setting does not count for them (the owner's rule).
- **Only a package signed with the updater key is unpacked,** and only a higher version replaces one. Retro's Python counts through its checksum in the signed package. Wrong code: a fallback that skips the check.
- **Continue is the owner's approval of the Retro job.** Only the window sends it, with the owner token. Wrong code: an agent route that enables Retro without an approved setup request (ADR 0002).
- **Lydra asks Claude and Codex only whether they are signed in.** Wrong code: reading or logging another field of `claude auth status`.
- **An existing install is never doubled and never deleted.** Wrong code: installing `lydra-band@lydra-app` beside a `usage-band@...` or another `lydra-band@...`, turning off only one of two copies, or moving an older Retro without the user's click.

## Where it lives

`src-tauri/src/tools/` (`fetch.rs` downloads and checks, `plugin.rs` installs, `delivery.rs` decides, `review.rs` runs Retro), `scripts/tool-package.sh`, `.github/workflows/tools.yml`.
