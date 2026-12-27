#!/bin/sh
# Stops the hub of each signed-in user when the package is removed. An update restarts it from the app instead.
# `try-restart` on purpose: the unit's condition now fails, so lydrad stops, stays off, and a new install can tell this
# from a hub that the user stopped (`state` in daemon.rs).
[ "$1" = remove ] || exit 0
command -v loginctl >/dev/null || exit 0
for uid in $(loginctl list-users --no-legend | awk '{print $1}'); do
  timeout 40 systemctl --user -M "$uid@.host" try-restart lydrad.service 2>/dev/null || true
done
