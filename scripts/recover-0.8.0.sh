#!/usr/bin/env bash
set -euo pipefail

version=$(jq -er .version package.json)
source_commit=87624810906690ad9c119f45961024c8fe5e561d
release_commit=40fbc3b51efa62b43cd9e99ea57daac26e6c2aa7
original_run=48101838657
manifest_sha=c2c1f1d6ae157434ca1f0d5a05120953d5f6e2f77cf3ff8021a216e35705b08e
repo=logicplanes/kaeso
out=${1:?pass an output directory}
assets="$out/assets"
packages="$out/packages"

[[ "$(git rev-parse HEAD)" == "$release_commit" ]]
[[ "$(git rev-parse HEAD^)" == "$source_commit" ]]
mkdir -p "$assets" "$packages" "$out/brief"

artifact() {
  local id=$1 expected=$2 dest=$3
  local zip="$out/$id.zip"
  gh api "repos/$repo/actions/artifacts/$id/zip" > "$zip"
  test "$(sha256sum "$zip" | cut -d' ' -f1)" = "$expected"
  unzip -oq "$zip" -d "$dest"
  rm "$zip"
}

# Pin the artifact IDs because the run exposes two archives named kaeso-downloads.
artifact 16197920428 f5d6da32b92af7b402c42e974c1de6e646664688c6291af2fdb85a5db4d67fee "$assets"
artifact 16194924711 ea12b836d7a235b55656da4851587a3c238925352b813ea5b379e9bfcb91d219 "$assets"
artifact 16197821782 2be2b586ede866f8ed66974eb589bfdcd8f0c50262cbc6a7d7bc87ac80a21da7 "$assets"
artifact 16193469335 e345e9ca7a40ad8a2f4980294e04e2bd6a9a868f7754c792122e5258ccbb2822 "$assets"
artifact 16194992303 35a45e12dc1e3bde3612fb849021b8bfb38273617c43cb72ae31e6fa3d2ceefd "$packages"
artifact 16195252421 99662b5cca08b207b13439a4199b89fd23c5d88110e360d9a1979d01164f96fe "$packages"
artifact 16195873001 558d7fcc238c7bf3ee03580761e7b725ccd0f4fbdce422f29a7f71e0d8a0f1b2 "$packages"
artifact 16188165508 0bfd051a840f6fd9ea67b3a1034cbdd27c78fc7b7ba64abbb9289f05f402be9a "$out/brief"

manifest="$assets/release.json"
test "$(sha256sum "$manifest" | cut -d' ' -f1)" = "$manifest_sha"
jq -e --arg version "$version" --arg commit "$source_commit" \
  '.version == $version and .commit == $commit and .manual == true and .manual_since == $version' "$manifest" > /dev/null
test "$(sha256sum "$assets/compose.yaml" | cut -d' ' -f1)" = "$(jq -er .compose.sha256 "$manifest")"
trust=(--repo "$repo" --signer-workflow "$repo/.github/workflows/release.yml" --source-ref refs/heads/prod --source-digest "$source_commit")
for service in gateway console updater; do
  digest=$(jq -er --arg service "$service" '.images[$service].digest' "$manifest")
  grep -qxF "    image: ghcr.io/$repo-$service:$version@$digest" "$assets/compose.yaml"
  gh attestation verify "oci://ghcr.io/$repo-$service@$digest" "${trust[@]}"
done
(
  cd "$assets"
  [[ $(wc -l < kaeso-checksums.txt) -eq 12 ]]
  sha256sum -c kaeso-checksums.txt
  while read -r _ file; do gh attestation verify "$file" "${trust[@]}"; done < kaeso-checksums.txt
  for file in kaeso-checksums.txt "kaeso-cli-$version-package-manifests.tar.gz" install-cli.sh install-cli.ps1; do
    gh attestation verify "$file" "${trust[@]}"
  done
)
shopt -s nullglob
signatures=("$packages"/*.sig)
[[ ${#signatures[@]} -eq 7 ]]
for file in "${signatures[@]}"; do
  gh attestation verify "${file%.sig}" "${trust[@]}"
done

cp deploy/kaeso.example.toml "$assets/"
cp deploy/.env.example "$assets/env.example"
cp deploy/install.sh "$assets/install.sh"
for package in tokens ui; do
  curl -fsSL --retry 5 --retry-all-errors -o "$assets/logicplanes-kaeso-$package-$version.tgz" \
    "https://registry.npmjs.org/@logicplanes/kaeso-$package/-/kaeso-$package-$version.tgz"
done
for crate in kaeso-kpp kaeso-codecs; do
  curl -fsSL --retry 5 --retry-all-errors -o "$assets/$crate-$version.crate" \
    "https://static.crates.io/crates/$crate/$crate-$version.crate"
done
node scripts/release-notes.mjs body --version "$version" --brief "$out/brief/brief.json" > "$out/notes.md"
node scripts/desktop-update.mjs feed "$packages" "$version" "$repo" "$out/notes.md"
jq -e --arg version "$version" '.version == $version and (.platforms | length == 10)' "$packages/desktop-update.json" > /dev/null
cp "$packages"/Kaeso-*.{exe,deb,rpm,AppImage} "$packages/desktop-update.json" "$assets/"

# Keep the original source as a material for the manifest, while naming the actual recovery invocation and commit.
workflow=.github/workflows/release.yml
server=https://github.com
jq -n --arg repo "$server/$repo" --arg workflow "$workflow" --arg source "$source_commit" \
  --arg tag "$release_commit" --arg version "$version" --arg run "$original_run" --arg recovery "${GITHUB_SHA:?}" \
  --arg invocation "${GITHUB_RUN_ID:?}/attempts/${GITHUB_RUN_ATTEMPT:?}" --arg sha "$manifest_sha" \
  --arg repo_id "${GITHUB_REPOSITORY_ID:?}" --arg owner_id "${GITHUB_REPOSITORY_OWNER_ID:?}" \
  --arg environment "${RUNNER_ENVIRONMENT:?}" --arg event "${GITHUB_EVENT_NAME:?}" '
  {
    buildDefinition: {
      buildType: "https://actions.github.io/buildtypes/workflow/v1",
      externalParameters: {workflow: {repository: $repo, path: $workflow, ref: "refs/heads/prod"}},
      internalParameters: {github: {event_name: $event, repository_id: $repo_id, repository_owner_id: $owner_id, runner_environment: $environment}},
      resolvedDependencies: [
        {uri: ("git+" + $repo + "@refs/heads/prod"), digest: {gitCommit: $recovery}},
        {uri: ("git+" + $repo + "@" + $source), digest: {gitCommit: $source}},
        {uri: ("git+" + $repo + "@refs/tags/v" + $version), digest: {gitCommit: $tag}},
        {uri: ($repo + "/actions/runs/" + $run + "/artifacts/16197920428#release.json"), digest: {sha256: $sha}, name: "release.json"}
      ]
    },
    runDetails: {
      builder: {id: ($repo + "/" + $workflow + "@refs/heads/prod")},
      metadata: {invocationId: ($repo + "/actions/runs/" + $invocation)}
    }
  }' > "$out/provenance.json"
