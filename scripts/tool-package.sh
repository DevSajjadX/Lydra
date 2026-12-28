#!/usr/bin/env bash
# Builds the package that Lydra installs: <out>/<tool>-<version>.tar.gz, with everything under <tool>/.
# usage: tool-package.sh lydra-band|retro <commit> <out folder>
set -euo pipefail
TOOL=$1 SHA=$2 OUT=$3
ROOT=$(git rev-parse --show-toplevel)
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT
git -C "$ROOT" archive "$SHA" LICENSE tools | tar -x -C "$TMP"
version_of() { sed -n 's/.*"version": *"\([^"]*\)".*/\1/p' "$1" | head -1; }

if [ "$TOOL" = retro ]; then
  python3 "$TMP/tools/retro-automation/package/build.py" "$TMP/pack/retro"
else
  SRC="$TMP/tools/$TOOL"
  mkdir -p "$TMP/pack/$TOOL"
  cp -R "$SRC/.claude-plugin" "$SRC/hooks" "$SRC/types" "$TMP/LICENSE" "$TMP/pack/$TOOL/"
  SHOWN=$(sed -n "s/.*VERSION = '\([^']*\)'.*/\1/p" "$SRC/hooks/version.ts")
  [ "$(version_of "$SRC/.claude-plugin/plugin.json")" = "$SHOWN" ] || { echo "hooks/version.ts says $SHOWN, plugin.json does not" >&2; exit 1; }
fi
mkdir -p "$OUT"
# COPYFILE_DISABLE: macOS tar would add its own ._ files.
COPYFILE_DISABLE=1 tar -czf "$OUT/$TOOL-$(version_of "$TMP/pack/$TOOL/.claude-plugin/plugin.json").tar.gz" -C "$TMP/pack" "$TOOL"
