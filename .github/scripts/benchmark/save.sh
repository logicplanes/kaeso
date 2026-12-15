#!/usr/bin/env bash
# Commits benchmark.json and benchmark.md from FILES to BRANCH as VERSION/benchmark.{json,md} through GitHub's Git data API,
# on top of the branch or as its first commit. Environment: BRANCH, FILES, VERSION, GH_TOKEN, GITHUB_REPOSITORY.
set -euo pipefail
[[ "$BRANCH" =~ ^[a-z0-9][a-z0-9/-]*$ ]] || { echo "::error::$BRANCH is not a branch this script writes."; exit 1; }
if [[ ! "$VERSION" =~ ^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(-[0-9A-Za-z-]+(\.[0-9A-Za-z-]+)*)?$ ]]; then
  echo "::error::$VERSION is not a release version."
  exit 1
fi
api="repos/$GITHUB_REPOSITORY"
blob() { jq -n --rawfile content "$1" '{content: $content, encoding: "utf-8"}' | gh api "$api/git/blobs" --input - --jq .sha; }
json="$(blob "$FILES/benchmark.json")"
md="$(blob "$FILES/benchmark.md")"
parent="" base=""
if parent="$(gh api "$api/git/ref/heads/$BRANCH" --jq .object.sha 2>/dev/null)"; then
  base="$(gh api "$api/git/commits/$parent" --jq .tree.sha)"
else
  parent=""
fi
tree="$(jq -n --arg base "$base" --arg v "$VERSION" --arg json "$json" --arg md "$md" \
  '{tree: [{path: "\($v)/benchmark.json", mode: "100644", type: "blob", sha: $json}, {path: "\($v)/benchmark.md", mode: "100644", type: "blob", sha: $md}]}
   + (if $base == "" then {} else {base_tree: $base} end)' | gh api "$api/git/trees" --input - --jq .sha)"
baseline="$(jq -r .baseline "$FILES/benchmark.json")"
commit="$(jq -n --arg tree "$tree" --arg parent "$parent" --arg message "Benchmark of $VERSION against $baseline" \
  '{message: $message, tree: $tree, parents: (if $parent == "" then [] else [$parent] end)}' | gh api "$api/git/commits" --input - --jq .sha)"
if [[ -n "$parent" ]]; then
  gh api --method PATCH "$api/git/refs/heads/$BRANCH" -f sha="$commit" -F force=false --silent
else
  gh api --method POST "$api/git/refs" -f ref="refs/heads/$BRANCH" -f sha="$commit" --silent
fi
