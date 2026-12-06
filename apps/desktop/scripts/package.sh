#!/usr/bin/env bash
set -euo pipefail

usage() {
  cat <<'EOF'
Builds Kaeso.app for release, signs it with the hardened runtime and packs it into Kaeso-<version>.dmg.

  apps/desktop/scripts/package.sh

KAESO_VERSION             The version, read from the root package.json when unset
KAESO_BUILD               The build number Sparkle compares, taken from the version when unset (build-number.sh)
KAESO_SPARKLE_PUBLIC_KEY  The updater's public key; without it the app never checks for updates
KAESO_SPARKLE_FEED_URL    Another feed for a test build signed ad hoc, such as http://127.0.0.1:8000/appcast.xml
SIGN_IDENTITY             The Developer ID Application identity, by name or SHA-1 hash, or - (the default) to sign ad hoc
SIGN_KEYCHAIN             The keychain that holds the identity
NOTARY_KEY                The App Store Connect API key (.p8) that notarizes and staples the app and the disk image
NOTARY_KEY_ID             Its key ID
NOTARY_ISSUER             Its issuer ID
BUNDLE_ID                 Another bundle identifier, for a copy beside the app you use
OUT                       The folder for the disk image, apps/desktop/build/release when unset
XCODEGEN, PYTHON          xcodegen and Python 3.11 or later, from the path when unset
EOF
}

if [[ "${1:-}" == "-h" || "${1:-}" == "--help" ]]; then
  usage
  exit 0
fi

fail() {
  echo "error: $*" >&2
  exit 1
}

desktop="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
root="$(cd "$desktop/../.." && pwd)"
version="${KAESO_VERSION:-$(plutil -extract version raw -o - "$root/package.json")}"
public_key="${KAESO_SPARKLE_PUBLIC_KEY:-}"
feed="${KAESO_SPARKLE_FEED_URL:-}"
identity="${SIGN_IDENTITY:--}"
out="${OUT:-$desktop/build/release}"
python="${PYTHON:-python3}"
dmg="$out/Kaeso-$version.dmg"

[[ "$version" =~ ^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(-[0-9A-Za-z-]+(\.[0-9A-Za-z-]+)*)?$ ]] || fail "$version is not a version like 1.4.0 or 1.4.0-rc.1."
build="${KAESO_BUILD:-}"
[[ -n "$build" ]] || build="$("$desktop/scripts/build-number.sh" "$version")"
[[ "$build" =~ ^[1-9][0-9]*$ ]] || fail "KAESO_BUILD must be a whole number, not $build."
[[ -z "$public_key" || "$(printf '%s' "$public_key" | base64 -D 2>/dev/null | wc -c)" -eq 32 ]] || fail "KAESO_SPARKLE_PUBLIC_KEY isn't an Ed25519 public key like the one generate_keys -p prints."
[[ -z "$feed" || "$identity" == "-" ]] || fail "KAESO_SPARKLE_FEED_URL is for test builds signed ad hoc; a Developer ID build reads the latest release's feed."
notarize=false
if [[ -n "${NOTARY_KEY:-}${NOTARY_KEY_ID:-}${NOTARY_ISSUER:-}" ]]; then
  [[ -n "${NOTARY_KEY:-}" && -n "${NOTARY_KEY_ID:-}" && -n "${NOTARY_ISSUER:-}" ]] || fail "Notarizing needs NOTARY_KEY, NOTARY_KEY_ID and NOTARY_ISSUER together."
  [[ "$identity" != "-" ]] || fail "Apple notarizes only an app signed with a Developer ID Application identity; set SIGN_IDENTITY to its name or SHA-1 hash, which security find-identity -v -p codesigning lists."
  notarize=true
fi
if [[ "$identity" != "-" ]]; then
  # codesign takes an identity's SHA-1 hash or a part of its name; find which one before the build, not after it.
  keychains="${SIGN_KEYCHAIN:-the keychain search list}"
  listed="$(security find-identity -v -p codesigning ${SIGN_KEYCHAIN:+"$SIGN_KEYCHAIN"})" || fail "security find-identity can't read $keychains."
  matches="$(awk -v want="$identity" '
    match($0, /^ *[0-9]+\) [0-9A-F]+ "/) && length($2) == 40 {
      name = substr($0, RSTART + RLENGTH); sub(/"$/, "", name)
      by_hash = length(want) == 40 && want ~ /^[0-9A-Fa-f]+$/
      if ((by_hash ? toupper(want) != $2 : !index(name, want)) || seen[$2]++) next
      if (name == want) exact = $2 " " name
      found = found $2 " " name "\n"
    }
    END { printf "%s", (exact != "" ? exact : found) }' <<<"$listed")"
  developer_ids="$(awk -F'"' '$2 ~ /^Developer ID Application: / && !seen[$2]++ { print "  " $2 }' <<<"$listed")"
  if [[ -n "$developer_ids" ]]; then
    missing=$'\n'"The Developer ID Application identities in $keychains:"$'\n'"$developer_ids"
  else
    missing=" There is no Developer ID Application identity in $keychains: import the Apple Developer team's Developer ID Application certificate with its private key."
  fi
  [[ -n "$matches" ]] || fail "No code signing identity in $keychains matches SIGN_IDENTITY \"$identity\".$missing"
  [[ "$matches" != *$'\n'* ]] || fail "SIGN_IDENTITY \"$identity\" matches more than one identity in $keychains; give the SHA-1 hash of one:"$'\n'"$matches"
  [[ "${matches#* }" == "Developer ID Application: "* ]] || fail "SIGN_IDENTITY \"$identity\" is \"${matches#* }\", not a Developer ID Application identity, which other Macs and Apple's notary service require.$missing"
fi
"$python" -c 'import sys; sys.exit(sys.version_info < (3, 11))' || fail "dmgbuild needs Python 3.11 or later; set PYTHON."

work="$out/work"
derived="$out/derived"
rm -rf "$work" "$dmg"
mkdir -p "$work/stage"

echo "Building Kaeso $version ($build)"
(cd "$desktop" && "${XCODEGEN:-xcodegen}" generate --quiet)
overrides=()
if [[ -n "${BUNDLE_ID:-}" ]]; then overrides+=("PRODUCT_BUNDLE_IDENTIFIER=$BUNDLE_ID"); fi
if [[ -n "$feed" ]]; then overrides+=("KAESO_SPARKLE_FEED_URL=$feed"); fi
# Xcode signs ad hoc here and the steps below sign everything again, inside out, as Sparkle's helpers need. Packages
# resolve without the keychain, whose lookup for github.com can wait on a password prompt that nobody answers.
xcodebuild build \
  -project "$desktop/Kaeso.xcodeproj" \
  -scheme Kaeso \
  -configuration Release \
  -destination "generic/platform=macOS" \
  -derivedDataPath "$derived" \
  -packageAuthorizationProvider netrc \
  -quiet \
  KAESO_VERSION="$version" \
  KAESO_BUILD="$build" \
  KAESO_SPARKLE_PUBLIC_KEY="$public_key" \
  CODE_SIGN_STYLE=Manual \
  CODE_SIGN_IDENTITY=- \
  CODE_SIGN_INJECT_BASE_ENTITLEMENTS=NO \
  ${overrides[@]+"${overrides[@]}"}

app="$work/stage/Kaeso.app"
ditto "$derived/Build/Products/Release/Kaeso.app" "$app"
info="$app/Contents/Info.plist"
bundle_id="$(/usr/libexec/PlistBuddy -c "Print :CFBundleIdentifier" "$info")"
[[ "$(/usr/libexec/PlistBuddy -c "Print :CFBundleShortVersionString" "$info")" == "$version" ]] || fail "The app doesn't state version $version."
[[ "$(/usr/libexec/PlistBuddy -c "Print :CFBundleVersion" "$info")" == "$build" ]] || fail "The app doesn't state build $build."
[[ "$(/usr/libexec/PlistBuddy -c "Print :SUPublicEDKey" "$info")" == "$public_key" ]] || fail "The app doesn't hold the updater's public key it was given."
[[ -z "$feed" || "$(/usr/libexec/PlistBuddy -c "Print :SUFeedURL" "$info")" == "$feed" ]] || fail "The app doesn't read the feed it was given."

echo "Signing with ${identity/#-/an ad hoc signature}"
sign_flags=()
if [[ "$identity" == "-" ]]; then sign_flags+=(--timestamp=none); else sign_flags+=(--timestamp); fi
if [[ -n "${SIGN_KEYCHAIN:-}" ]]; then sign_flags+=(--keychain "$SIGN_KEYCHAIN"); fi
sign() { codesign --force --sign "$identity" --options runtime "${sign_flags[@]}" "$@"; }
# The order and flags are Sparkle's: https://sparkle-project.org/documentation/sandboxing/#code-signing
sparkle="$app/Contents/Frameworks/Sparkle.framework"
sign "$sparkle/Versions/B/XPCServices/Installer.xpc"
sign --preserve-metadata=entitlements "$sparkle/Versions/B/XPCServices/Downloader.xpc"
sign "$sparkle/Versions/B/Autoupdate"
sign "$sparkle/Versions/B/Updater.app"
sign "$sparkle"
codesign --display --entitlements "$work/entitlements.plist" --xml "$app" 2>/dev/null
if [[ "$identity" == "-" ]]; then
  # An ad hoc signature names no team, so library validation would refuse the ad hoc Sparkle.framework and the app
  # wouldn't open; a Developer ID signs both with one team and keeps library validation.
  /usr/libexec/PlistBuddy -c "Add :com.apple.security.cs.disable-library-validation bool true" "$work/entitlements.plist"
fi
sign --entitlements "$work/entitlements.plist" "$app"

codesign --verify --strict --deep "$app"
codesign --display --entitlements "$work/signed.plist" --xml "$app" 2>/dev/null
entitlement() { /usr/libexec/PlistBuddy -c "Print :$1" "$work/signed.plist" 2>/dev/null; }
[[ "$(entitlement com.apple.security.app-sandbox)" == true ]] || fail "The app isn't sandboxed."
[[ -z "$(entitlement com.apple.security.get-task-allow)" ]] || fail "The app allows debuggers to attach, which notarization refuses."
[[ "$identity" == "-" || -z "$(entitlement com.apple.security.cs.disable-library-validation)" ]] || fail "The app signed with a Developer ID turns library validation off."
lookups="$(entitlement com.apple.security.temporary-exception.mach-lookup.global-name)"
[[ "$lookups" == *"$bundle_id-spks"* && "$lookups" == *"$bundle_id-spki"* ]] || fail "The app can't reach Sparkle's installer: its mach-lookup entitlement doesn't name $bundle_id."

submit() {
  local result status id
  result="$(xcrun notarytool submit "$1" --key "$NOTARY_KEY" --key-id "$NOTARY_KEY_ID" --issuer "$NOTARY_ISSUER" --wait --timeout 1h --output-format json)"
  status="$(plutil -extract status raw -o - - <<<"$result")"
  id="$(plutil -extract id raw -o - - <<<"$result")"
  if [[ "$status" != Accepted ]]; then
    xcrun notarytool log "$id" --key "$NOTARY_KEY" --key-id "$NOTARY_KEY_ID" --issuer "$NOTARY_ISSUER" >&2 || true
    fail "Apple's notary service answered $status for $(basename "$1") ($id)."
  fi
  echo "Notarized $(basename "$1") ($id)"
}

if [[ "$notarize" == true ]]; then
  echo "Notarizing the app"
  ditto -c -k --keepParent "$app" "$work/Kaeso.zip"
  submit "$work/Kaeso.zip"
  xcrun stapler staple -q "$app"
  xcrun stapler validate -q "$app"
  spctl --assess --type execute --verbose=2 "$app"
fi

echo "Packing $(basename "$dmg")"
"$python" -m venv "$work/venv"
"$work/venv/bin/pip" install --quiet --disable-pip-version-check --require-hashes --no-deps --only-binary :all: -r "$desktop/scripts/dmg/requirements.txt"
cp "$desktop/scripts/dmg/background.png" "$desktop/scripts/dmg/background@2x.png" "$work/stage/"
(cd "$work/stage" && "$work/venv/bin/dmgbuild" -s "$desktop/scripts/dmg/settings.json" Kaeso "$dmg")
codesign --force --sign "$identity" "${sign_flags[@]}" "$dmg"
codesign --verify --strict "$dmg"

if [[ "$notarize" == true ]]; then
  echo "Notarizing the disk image"
  submit "$dmg"
  xcrun stapler staple -q "$dmg"
  xcrun stapler validate -q "$dmg"
  spctl --assess --type open --context context:primary-signature --verbose=2 "$dmg"
fi

rm -rf "$work"
echo "$dmg"
