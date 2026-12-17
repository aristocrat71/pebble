#!/bin/sh
# Cargo runner. Signs the pebble binary with one stable identity before it runs,
# so macOS keeps its permissions across rebuilds. Other binaries run as they are.
bin="$1"
identity="${PEBBLE_SIGN_IDENTITY:-Pebble Dev}"
if [ "$(basename "$bin")" = "pebble" ]; then
  if security find-identity -p codesigning | grep -q "\"$identity\""; then
    codesign --force --sign "$identity" --identifier com.mitul.pebble "$bin" || exit 1
  else
    echo "dev-run: no \"$identity\" signing identity, so pebble runs unsigned (see NOTES.md)" >&2
  fi
fi
exec "$@"
