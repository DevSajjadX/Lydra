---
name: tool-version-both-files
description: Lydra Band's version lives in plugin.json and hooks/version.ts; bump both and run the CI check before push
metadata:
  type: feedback
---

Bump `.claude-plugin/plugin.json` `version` and `hooks/version.ts` `VERSION` in the same change. Any change to a tool's shipped files (outside tests/ and bench/) needs a bump in its plugin.json.

**Why:** usage-band 0.7.1 shipped with version.ts still at 0.7.0, and CI on main went red. The local test suite does not check this; only `scripts/tool-version.sh` (then `tests/mod-version.sh` in the skills repo) does.

**How to apply:** before a commit that touches tools/, run `bash scripts/tool-version.sh HEAD` from the repo root (it checks the version match; with an unpushed commit, pass the last pushed rev instead).
