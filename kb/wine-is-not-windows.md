---
name: wine-is-not-windows
description: Wine passes some things that real Windows refuses, such as a lock on an append-only file
type: feedback
---

A Wine run is a quick first check, never proof that something works on Windows.

**Why:** On 2026-12-27 `lydrad.exe` passed every Wine check. The review then found that real Windows refuses to lock a file opened with `append(true)` only, so the hub could never start there. Wine's Restart Manager also does nothing.

**How to apply:** Open a file with `read(true)` too before you lock it. Check locks, installers and banners on a real Windows runner before a release.
