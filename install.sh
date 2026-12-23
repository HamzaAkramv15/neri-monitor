#!/usr/bin/env bash
# Builds Neri Monitor and installs it for your user only (~/.local): the program and its launcher entry. Remove with ./install.sh --uninstall
set -euo pipefail
cd "$(dirname "$0")"
BIN="${HOME}/.local/bin"; APPS="${HOME}/.local/share/applications"
if [[ ${1:-} == --uninstall ]]; then
  # neri-monitor-px was the name of the same program while it was being moved to the Neri look
  rm -f "$BIN/neri-monitor" "$BIN/neri-monitor-px" "$APPS/neri-monitor.desktop"; echo "removed"; exit 0
fi
cargo build --release --locked
install -Dm755 target/release/neri-monitor "$BIN/neri-monitor"
# the old name goes: one program, one name
rm -f "$BIN/neri-monitor-px"
install -Dm644 packaging/neri-monitor.desktop "$APPS/neri-monitor.desktop"
echo "installed: $BIN/neri-monitor (and the launcher entry)"
