#!/bin/sh
# The helper's build phase: a build for release brings along the real kaeso command, every other one the stand-in.
set -eu
[ "$CONFIGURATION" = Release ] || exit 0
if [ ! -f "${KAESO_COMMAND:-}" ]; then
  echo "error: A Release build brings the kaeso command along. Set KAESO_COMMAND to the file that scripts/command.sh writes."
  exit 1
fi
place="$TARGET_BUILD_DIR/$CONTENTS_FOLDER_PATH/Helpers"
mkdir -p "$place"
install -m 755 "$KAESO_COMMAND" "$place/kaeso"
# Before the helper, whose signature seals it. An export for release signs both again.
codesign --force --sign "${EXPANDED_CODE_SIGN_IDENTITY:--}" --options runtime --timestamp=none --identifier "$KAESO_BUNDLE_ID.command" "$place/kaeso"
