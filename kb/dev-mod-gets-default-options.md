---
name: dev-mod-gets-default-options
description: A dev-mods copy of a mod gets the plugin's default options, not the user's pluginConfigs
metadata:
  type: reference
---

A copy under `~/.claude/dev-mods/<session>/` receives `options` filled with the manifest defaults (for Lydra Band `accountFrames: ''`), not the values in `~/.claude/settings.json` `pluginConfigs`. Spreading those options after a fallback wipes the fallback.

**How to apply:** to test a framed Lydra Band in a dev copy, run `/lydra-band frame <color> <LABEL>` in that window (it writes `~/.claude/usage-band/frames/<account uuid>.json`, which wins over the options); clear it with `/lydra-band frame off`.
