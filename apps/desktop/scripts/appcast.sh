#!/usr/bin/env bash
set -euo pipefail

usage() {
  cat <<'EOF'
Signs a stable release's disk image for Sparkle and writes the appcast that offers it.

  apps/desktop/scripts/appcast.sh <Kaeso-version.dmg> <appcast.xml>

KAESO_VERSION             The version, read from the root package.json when unset
KAESO_BUILD               The build number the app was built with, taken from the version when unset (build-number.sh)
SPARKLE_PRIVATE_KEY       The private EdDSA key, as generate_keys -x exports it
KAESO_SPARKLE_PUBLIC_KEY  The public key the app was built with; the signature must verify with it
REPOSITORY                owner/name of the repository whose releases hold the disk image
RELEASE_NOTES             A Markdown file with the release's notes, which the app's update window shows
SPARKLE_TOOLS             A folder with Sparkle's sign_update, downloaded when unset
EOF
}

if [[ "${1:-}" == "-h" || "${1:-}" == "--help" ]]; then
  usage
  exit 0
fi
[[ $# -eq 2 ]] || { usage >&2; exit 2; }

fail() {
  echo "error: $*" >&2
  exit 1
}

# The same release as project.yml's exactVersion, so sign_update and the app's Sparkle agree.
sparkle_version=2.10.1
sparkle_sha256=1a856d2a9edb8e628de88121d7be04cf0e2167f8641650b78fca00b14244cf27

desktop="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
root="$(cd "$desktop/../.." && pwd)"
dmg="$1"
appcast="$2"
version="${KAESO_VERSION:-$(plutil -extract version raw -o - "$root/package.json")}"
build="${KAESO_BUILD:-}"
repository="${REPOSITORY:-${GITHUB_REPOSITORY:-logicplanes/kaeso}}"
minimum="$(sed -n 's/^    macOS: "\(.*\)"$/\1/p' "$desktop/project.yml")"

grep -qx "    exactVersion: $sparkle_version" "$desktop/project.yml" || fail "project.yml pins another Sparkle than $sparkle_version; change sparkle_version and sparkle_sha256 here with it."
[[ -f "$dmg" ]] || fail "$dmg doesn't exist."
[[ "$version" =~ ^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$ ]] || fail "$version is not a stable version: the feed never offers a pre-release."
[[ -n "$build" ]] || build="$("$desktop/scripts/build-number.sh" "$version")"
[[ "$build" =~ ^[1-9][0-9]*$ ]] || fail "KAESO_BUILD must be a whole number, not $build."
[[ "$repository" =~ ^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$ ]] || fail "$repository is not owner/name."
[[ "$minimum" =~ ^[0-9]+\.[0-9]+$ ]] || fail "project.yml has no macOS deployment target."
[[ -n "${SPARKLE_PRIVATE_KEY:-}" ]] || fail "Set SPARKLE_PRIVATE_KEY."
[[ -n "${KAESO_SPARKLE_PUBLIC_KEY:-}" ]] || fail "Set KAESO_SPARKLE_PUBLIC_KEY to the public key the app was built with."
[[ -z "${RELEASE_NOTES:-}" || -s "$RELEASE_NOTES" ]] || fail "RELEASE_NOTES names $RELEASE_NOTES, which doesn't exist or is empty."

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

tools="${SPARKLE_TOOLS:-}"
if [[ -z "$tools" ]]; then
  archive="$work/Sparkle-$sparkle_version.tar.xz"
  curl -fsSL --retry 3 -o "$archive" "https://github.com/sparkle-project/Sparkle/releases/download/$sparkle_version/Sparkle-$sparkle_version.tar.xz"
  echo "$sparkle_sha256  $archive" | shasum -a 256 -c - >/dev/null || fail "Sparkle $sparkle_version doesn't match its checksum."
  mkdir "$work/sparkle"
  tar -xJf "$archive" -C "$work/sparkle" ./bin/sign_update
  tools="$work/sparkle/bin"
fi

signature="$(printf '%s' "$SPARKLE_PRIVATE_KEY" | "$tools/sign_update" --ed-key-file - -p "$dmg")"
[[ "$signature" =~ ^[A-Za-z0-9+/]+={0,2}$ ]] || fail "sign_update printed no signature."

cat >"$work/verify.swift" <<'EOF'
import CryptoKit
import Foundation

let arguments = CommandLine.arguments
guard let key = Data(base64Encoded: arguments[1]), let signature = Data(base64Encoded: arguments[2]),
      let publicKey = try? Curve25519.Signing.PublicKey(rawRepresentation: key),
      let update = FileManager.default.contents(atPath: arguments[3])
else { exit(2) }
exit(publicKey.isValidSignature(signature, for: update) ? 0 : 1)
EOF
xcrun swift "$work/verify.swift" "$KAESO_SPARKLE_PUBLIC_KEY" "$signature" "$dmg" ||
  fail "The update's signature doesn't verify with KAESO_SPARKLE_PUBLIC_KEY, so the app would refuse it: SPARKLE_PRIVATE_KEY and the public key aren't one pair."

length="$(stat -f %z "$dmg")"
notes="https://github.com/$repository/releases/tag/v$version"
url="https://github.com/$repository/releases/download/v$version/$(basename "$dmg")"
published="$(LC_ALL=C date -u '+%a, %d %b %Y %H:%M:%S +0000')"
description=""
if [[ -n "${RELEASE_NOTES:-}" ]]; then
  # A CDATA section ends at the first "]]>", so one in the notes is split across two sections.
  description="      <description sparkle:format=\"markdown\"><![CDATA[$(sed 's/]]>/]]]]><![CDATA[>/g' "$RELEASE_NOTES")]]></description>
"
fi

cat >"$work/appcast.xml" <<EOF
<?xml version="1.0" encoding="utf-8"?>
<rss version="2.0" xmlns:sparkle="http://www.andymatuschak.org/xml-namespaces/sparkle">
  <channel>
    <title>Kaeso</title>
    <link>https://github.com/$repository/releases</link>
    <description>The Kaeso app for Mac</description>
    <language>en</language>
    <item>
      <title>Kaeso $version</title>
      <link>$notes</link>
      <pubDate>$published</pubDate>
      <sparkle:version>$build</sparkle:version>
      <sparkle:shortVersionString>$version</sparkle:shortVersionString>
      <sparkle:minimumSystemVersion>$minimum</sparkle:minimumSystemVersion>
      <sparkle:fullReleaseNotesLink>$notes</sparkle:fullReleaseNotesLink>
${description}      <enclosure url="$url" length="$length" type="application/octet-stream" sparkle:edSignature="$signature"/>
    </item>
  </channel>
</rss>
EOF
xmllint --noout "$work/appcast.xml"
mv "$work/appcast.xml" "$appcast"
echo "$appcast"
