#!/usr/bin/env bash
set -euo pipefail

APP_PATH="${1:?Usage: sign-macos-adhoc.sh <Filo.app path>}"

if [ ! -d "$APP_PATH" ]; then
  echo "App bundle not found at: $APP_PATH" >&2
  exit 1
fi

xattr -cr "$APP_PATH"

# Sign all embedded dylibs/frameworks/shared objects first (inside-out signing)
while IFS= read -r -d '' bin; do
  codesign --force --sign - --timestamp=none "$bin"
done < <(find "$APP_PATH" \( -type f -o -type d \) \( -name "*.dylib" -o -name "*.so" -o -name "*.framework" \) -print0)

# Sign main app bundle cleanly binding Info.plist & sealed Resources
codesign --force --deep --sign - --timestamp=none "$APP_PATH"

# Strictly verify resource seal and executable signature
codesign --verify --deep --strict --verbose=2 "$APP_PATH"
echo "Verified clean bundle signature for: $APP_PATH"
