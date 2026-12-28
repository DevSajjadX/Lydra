#!/usr/bin/env bash
# A tool installs from ~/.claude/plugins/cache/<marketplace>/<tool>/<version>/ and `claude plugin update`
# only picks up a new version, so a change to a shipped file needs a plugin.json version bump.
# usage: tool-version.sh [base-rev]   (default HEAD~1, also when base-rev is not a commit here)
#        tool-version.sh selftest
# Exit 1 on a tool changed since base with the same version.
set -u
ROOT=.

version_of() { sed -n 's/.*"version": *"\([^"]*\)".*/\1/p' | head -1; }

check() {
  local base=${1:-HEAD~1} fail=0 mod old new
  # All zeros on a new branch, or a commit this clone lacks after a force push: git diff would show no change.
  git -C "$ROOT" rev-parse -q --verify "$base^{commit}" >/dev/null || base=HEAD~1
  for dir in "$ROOT"/tools/*/; do
    mod=$(basename "$dir")
    # A mod that shows its version keeps it in hooks/version.ts; it must match the manifest.
    if [ -f "$dir/hooks/version.ts" ] && [ "$(version_of < "$dir/.claude-plugin/plugin.json")" != "$(sed -n "s/.*VERSION = '\([^']*\)'.*/\1/p" "$dir/hooks/version.ts")" ]; then
      echo "FAIL $mod: hooks/version.ts differs from plugin.json"; fail=1
    fi
    [ -n "$(git -C "$ROOT" diff --name-only "$base" HEAD -- "tools/$mod" ":!tools/$mod/tests" ":!tools/$mod/bench")" ] || continue
    old=$(git -C "$ROOT" show "$base:tools/$mod/.claude-plugin/plugin.json" 2>/dev/null | version_of)
    [ -n "$old" ] || continue # a new mod has no earlier version to keep
    new=$(version_of < "$dir/.claude-plugin/plugin.json")
    if [ "$old" = "$new" ]; then
      echo "FAIL $mod: shipped files changed since $base but version is still $old"
      fail=1
    fi
  done
  return $fail
}

selftest() {
  local t rc=0
  t=$(mktemp -d)
  mkdir -p "$t/tools/m/.claude-plugin" "$t/tools/m/hooks" "$t/tools/m/tests"
  printf '{"name":"m","version":"1.0.0"}\n' > "$t/tools/m/.claude-plugin/plugin.json"
  echo a > "$t/tools/m/hooks/x.ts"; echo a > "$t/tools/m/tests/x.test.ts"
  git -C "$t" init -q && git -C "$t" add -A && git -C "$t" -c user.name=t -c user.email=t@example.com commit -qm base
  expect() { # <want rc> <label>
    ROOT=$t check HEAD~1 >/dev/null; [ $? -eq "$1" ] && echo "ok   $2" || { echo "FAIL $2"; rc=1; }
  }
  step() { git -C "$t" add -A && git -C "$t" -c user.name=t -c user.email=t@example.com commit -qm "$1"; }
  echo b > "$t/tools/m/tests/x.test.ts"; step tests-only; expect 0 "tests-only change passes"
  echo b > "$t/tools/m/hooks/x.ts"; step unbumped; expect 1 "unbumped shipped change fails"
  echo c > "$t/tools/m/hooks/x.ts"; printf '{"name":"m","version":"1.0.1"}\n' > "$t/tools/m/.claude-plugin/plugin.json"; step bumped; expect 0 "bumped shipped change passes"
  echo d > "$t/tools/m/hooks/x.ts"; step unbumped-again
  ROOT=$t check 1111111111111111111111111111111111111111 >/dev/null; [ $? -eq 1 ] && echo "ok   unknown base falls back" || { echo "FAIL unknown base falls back"; rc=1; }
  rm -rf "$t"
  return $rc
}

if [ "${1:-}" = selftest ]; then selftest; else check "${1:-}"; fi
