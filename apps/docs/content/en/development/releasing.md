---
title: Releasing
description: How versions and the changelog work, and how the maintainer makes, publishes and deploys a release.
order: 11
---

Kaeso is released as a whole. The gateway, the console, KPP's crates and the UI library's packages share one version, and one run of the Release workflow publishes all of them. Only the maintainer makes releases; contributors never create tags or releases.

A small release goes out every week that `dev` has changes for people who use or run Kaeso and its CI passes: the next pre-release while one is open, otherwise the next patch release. A release with a breaking change waits for the maintainer.

## Versions

Versions follow [semantic versioning](https://semver.org). A release that needs a manual step from people who run Kaeso, such as a migration that can't run by itself, is a major one. A pre-release adds `-rc.` and its number, such as `0.2.0-rc.1`. The [app for Mac](#the-app-for-mac) counts its builds from the version, so **Validate** refuses another suffix, a minor or patch version above 99 and a release candidate above 98. The Git tag is `v` and the version, such as `v0.2.0`.

The gateway and the console of one release belong together. The release's `compose.yaml` pins both images to that version and the digests the release built, and the console expects exactly the Platform API of its gateway.

## The version in the repository

The root `package.json` holds the version, and only a release changes it, with `node scripts/version.mjs set <version>`. That command writes the version into every file that has to state it. Those are the other `package.json` files, the root `Cargo.toml`, `Cargo.lock`, `fuzz/Cargo.lock`, the app for Windows and Linux's `Cargo.lock`, `openapi.json`, `deploy/compose.yaml`, the Helm chart's `Chart.yaml`, the platform templates in `deploy/` and the root, and the plugins' manifests. It also sets the dependency lines in the READMEs of `kaeso-kpp` and `kaeso-codecs`. `node scripts/version.mjs files` lists them.

Everything else reads the version instead of stating it. A page writes `\{{version}}`, the gateway reads `env!("CARGO_PKG_VERSION")`, and generated files read their `package.json`. `node scripts/version.mjs check`, part of `pnpm test`, fails on the current version anywhere else and names the file and line.

## Branches

| Branch | What it is | Who changes it |
| --- | --- | --- |
| `dev` | The default branch, where all work lands | Pull requests only ([get it merged](contributing.md#get-it-merged)) |
| `prod` | The latest release's tagged commit, or the commit about to become a release | The maintainer, always as a fast-forward |
| `hotfix/X.Y.Z` | A fix for the latest release, branched from its tag | The maintainer, who pushes it to `prod` |
| `claude-plugin` | The latest release's commit, where Claude's plugin directory reads the Claude Code plugin | The Release workflow's Tag job, always as a fast-forward |

`dev` and `prod` can't be deleted or force-pushed, only the maintainer can push to `prod`, and a `v*` tag can't be moved or deleted.

## The changelog

`CHANGELOG.md` follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and pull requests never change it. The Release workflow writes each version's section from the pull requests merged since the last published release. A version that was tagged and never published ([withdraw a release](#withdraw-a-release)) hands its section on to the next one, and its steps by hand count there too. Each pull request's title as merged becomes its line, with a link to the pull request, and its labels choose where the line goes.

The title as merged is the subject of the pull request's squash commit on `prod`, so editing a pull request after its merge changes nothing. For a pull request merged another way, it is the title at the moment of the merge. GitHub stops serving the pull requests of a suspended or flagged account; such a pull request's line comes from its squash commit alone, with no labels, so its title's first word chooses the section and it has no topic. A line under `[Unreleased]` that links it puts it where it belongs; without one, a pull request that GitHub didn't squash-merge, or whose number names an issue, stops the release.

Pull requests labelled `internal` are left out. Dependabot's updates become one line, "Dependencies updated". A pull request labelled `breaking` is also named at the top of the section.

To write the notes yourself, put lines under `[Unreleased]` in `CHANGELOG.md` on `dev`. The release puts those lines first, then a line for each pull request that none of them links as `[#42](…/pull/42)`. This suits a release whose notes need more than titles, and a hotfix, whose commits have no pull request. A line that links one of this repository's security advisories, as `[GHSA-…](…/security/advisories/GHSA-…)`, keeps the link on the entry written from it, like a pull request's.

When the repository's `release` environment has the secrets `LOG_AI_KEY` and `RELEASE_NOTES_API_URL`, a model drafts the section from the merged pull requests. The workflow calls it through the maintainer's Kaeso install at that URL. The model reads each pull request as merged: the squash commit's subject and body, or the commits of a pull request merged another way, without their HTML comments. It sees a linked issue's title only when the issue's author can write to the repository.

It keeps your lines under `[Unreleased]` as written. The model then reviews its draft once, as an editor, against the pull requests: claims they don't make, conditions dropped or merged, changes called breaking that people don't have to act on. The reviewed draft is used when it passes every check; otherwise the first draft stays. If the first draft fails a check or the request fails, the release falls back to the titles. To preview the notes of the next release without changing a file:

```bash
pnpm release:notes --dry-run --since v{{version}} --head origin/dev
```

A stable release after pre-releases of its version folds their sections into one, so its notes cover everything since the last stable release.

The GitHub release opens with one sentence, two or three highlights and the breaking changes. It then lists every entry of the section under its own heading, such as **Added**, **Changed**, **Removed** or **Fixed**. Each entry is one line with its topic, pull requests and security advisories. The contributors and links to the full changelog and the compare view close it.

The model writes the opening with the section; without the model, the release has no highlights, and its breaking changes are cut to their first sentence. The preview above prints the GitHub release after the notes.

### What the notes may say

Every line of the notes, from the model or from a title, passes these checks:

- No addresses: no URLs, email addresses or IP addresses.
- No host names but `kaeso.app` and its subdomains, `github.com/logicplanes/kaeso` and Kaeso's images on `ghcr.io/logicplanes`. `crates.io` may appear without a path. A name ending in a common top-level domain, such as `.com` or `.example`, counts as a host name, in code spans too.
- No image references outside `ghcr.io/logicplanes/`. A name counts as an image when it starts with a registry, such as `docker.io/example/kaeso-gateway:1.4.0`, has a digest, such as `example/kaeso-gateway@sha256:…`, or follows `FROM` or `image:`. A model id such as `google/gemma-4-31b-it:free` is fine.
- No shell pipelines such as `| sh` or `curl … | jq`, and no download commands such as `curl -fsSL` or `wget`.
- No commands that pull, install or run something: `docker run`, `docker pull`, `npx`, `pnpm dlx`, `npm install`, `npm i` or `pip install`.
- No instructions to set an environment variable, such as `set KAESO_…`, `export KAESO_…` or `KAESO_…=…`. Naming a setting is fine.

A draft that still fails after one correction falls back to the titles. A title that fails stops the **Prepare** job and names the pull request. Write a line for it under `[Unreleased]` on `dev`, linking the pull request, and run Release again.

### Review before the tag

Every job that uses a secret, writes to the repository or publishes runs in the `release` environment, in `release-macos` for the [app for Mac](#the-app-for-mac) or in `release-desktop` for the [app for Windows and Linux](#the-app-for-windows-and-linux), so it waits for the maintainer's approval. Approving **Release notes** lets the model draft. **Prepare** then writes the changelog and the [MCP view](#the-mcp-view) the gateway holds, [dates the pages](architecture/docs-site.md#dates) of the documentation and the showcase that changed since the last release, and shows the section and the GitHub release in its summary, exactly as the release publishes them.

**Tag** waits for your approval after that, so read the summary first. If anything in it is wrong, reject **Tag**, fix the cause on `dev` and run Release again.

### Labels

| Label | In the changelog |
| --- | --- |
| `added`, `changed`, `deprecated`, `removed`, `fixed`, `security` | The section, such as Added. Without one, the title's first word decides: Add, Fix, Remove and so on, otherwise Changed |
| `breaking` | Also named at the top, as a breaking change |
| `internal` | Left out |
| `area: gateway`, `area: kpp`, `area: console`, `area: cli`, `area: desktop`, `area: ui library`, `area: documentation`, `area: self-hosting` | The topic within the section. Exactly one area label sets it |

The **Labels** workflow sets the area labels and `internal` from the files a pull request changes, following `.github/labeler.yml`, on every push. It doesn't run for a pull request from a fork, whose labels the maintainer sets. A label you set by hand holds until the next push. The maintainer sets the type label when the title's first word doesn't choose the right section, and `breaking` when people must change something to upgrade.

## Make a release

1. Check that `dev` is ready: CI is green, every merged pull request has the labels its line needs, and the checks under [before a change is done](testing.md#before-a-change-is-done) pass.
2. Refresh the model data, so a fresh install starts with current models and prices, and merge the result into `dev` through a pull request:

   ```bash
   cargo xtask kpmr
   ```

3. Push `dev` to `prod` as a fast-forward:

   ```bash
   git switch dev
   git pull --ff-only
   git push origin dev:prod
   ```

4. Run the Release workflow on `prod` with the version. Tick **manual** in the workflow's inputs when the release needs steps by hand, so the updater never installs it. A change to the `docker-proxy` or `docker-filter` service, the `docker_filter` volume or the `docker` network makes a release manual by itself. Tick **manual** too when `docker-filter` must allow more than before, since installs keep the filter the installer started:

   ```bash
   gh workflow run release.yml --repo logicplanes/kaeso --ref prod \
     -f version=0.2.0
   ```

   Approve the run's jobs as they wait. Before you approve **Tag**, read the notes in the summary of **Prepare** ([review before the tag](#review-before-the-tag)).

5. Bring the release into `dev` and `prod`. The run's **Tag** job tries to fast-forward `prod` to the release commit, and its **Sync dev** job tries to merge the release into `dev`. Their tokens can't push past the rules of either branch, so both usually finish with a warning and show the command to run. Push by hand, which your bypass of the rules allows:

   ```bash
   git fetch origin --tags
   git push origin v0.2.0^{commit}:refs/heads/prod
   git switch dev
   git pull --ff-only
   git merge --no-ff -m "Merge release 0.2.0 into dev" v0.2.0
   git push origin dev
   ```

   The plugin directory on claude.ai reads the Claude Code plugin from `claude-plugin`. Only the Tag job moves that branch, to each release commit, so the directory scans every version once. The plugin's **Tracked branch or tag** in the directory's developer portal stays `claude-plugin`.

6. Deploy the sites from the release's tag ([deploy the sites](#deploy-the-sites)).

If the run stops because `prod` doesn't have the last release yet, merge its tag into `dev` as in step 5, then repeat step 3. When a publishing job fails, re-run the run's failed jobs. Each skips what is already published, and the GitHub release job replaces the assets and notes of a release it already created.

A release publishes:

| Where | What |
| --- | --- |
| GitHub releases | `vX.Y.Z` with its notes, `compose.yaml`, `install.sh`, `kaeso.example.toml`, `env.example`, `release.json`, the Helm chart, the npm tarballs, the `.crate` files, the [recorded profiles](#the-gateways-profile) the gateway's images are built with, the [app for Mac](#the-app-for-mac), the [app for Windows and Linux](#the-app-for-windows-and-linux) and the [`kaeso` command](#the-kaeso-command) |
| GitHub Container Registry | `kaeso-gateway`, `kaeso-console` and `kaeso-updater` for `linux/amd64` and `linux/arm64`, with build provenance and a software bill of materials, and the Helm chart as `charts/kaeso` with build provenance ([Kubernetes](../self-hosting/platforms/kubernetes.md)) |
| crates.io | `kaeso-kpp` and `kaeso-codecs` |
| npm | `@logicplanes/kaeso-ui` and `@logicplanes/kaeso-tokens` |
| Amazon S3 | `deploy/aws/quick-server.yaml` and `managed.yaml` at `https://kaeso-cloudformation.s3.amazonaws.com/vX.Y.Z/` and, for stable releases, `latest/`, which the Launch on AWS button opens ([AWS](../self-hosting/platforms/aws.md)) |

After a stable release is published, it can be benchmarked against the release before it; the results are then published in the [kaeso-benchmarks](https://github.com/logicplanes/kaeso-benchmarks) repository ([release benchmark](benchmark.md#release-benchmark)).

Images are tagged with the version and, for stable releases, with `MAJOR.MINOR`, `latest` and, from 1.0.0 on, `MAJOR`.

### Clean builds

Release jobs restore no cache that another run could have written. The images build with `no-cache`, and pnpm and Cargo start from an empty store; the app for Windows and Linux builds the UI library itself instead of restoring it. `scripts/release-caches.test.mjs` checks every release job for this. The npm packages are packed from an install without lifecycle scripts. The **crates.io build** job packages and compiles `kaeso-kpp` and `kaeso-codecs` without a publishing token. The **crates.io** job then holds the token and uploads them with `cargo publish --no-verify`, so it runs no build script.

### The gateway's profile

The released `kaeso-gateway` images are built with a recorded profile (profile-guided optimization): the compiler learns from a run which code requests go through, and places and inlines it accordingly. What Kaeso does stays the same. Every other build, such as `docker build` from a checkout or a pull request's images, does without one.

- **Recorded for each release.** A profile fits only the source, the version, the compiler and the architecture it was recorded with, so none is kept in the repository. The **Gateway profile** jobs record one natively on amd64 and on arm64, beside **Checks**, and nothing is tagged without them.
- **The recording.** `scripts/record-gateway-profile.sh` builds a gateway that counts what it runs, puts it in front of the mock provider and sends it the requests in `crates/kaeso-bench/src/workload.rs`: OpenAI Chat Completions, OpenAI Responses, Anthropic Messages and Gemini with and without streaming, translations between them, tool calls, long sessions, embeddings, speech, alias routes, limits, guardrails and the MCP portal, with request logs and TLS to the provider and again without either. It stops at the first request that fails, and when a guardrail, masking, the MCP server or the request log saw nothing of them. A few kinds, such as reranking and images, are left out on purpose: the nightly trial uses them to check that requests the recording never saw don't get slower. The jobs get no secrets and can write nothing, and the recorded gateway's network has no way out.
- **A profile that doesn't fit stops the release.** The compiler itself only warns. `deploy/gateway-profile.sh` refuses a missing or empty profile, one with another checksum, and one recorded for another source, compiler, architecture or Cargo profile. After the build, it refuses the gateway unless the compiler found at least 95% of the functions the recording ran.
- **Tried every night.** The **Gateway trial** workflow does all of this on both architectures without publishing anything, compares the gateway with one built without a profile, and runs the end-to-end tests against its image. Pull requests that change the recording or how the images are built run it too, and `gh workflow run gateway-trial.yml --ref dev` starts it by hand.

A release carries both profiles as `kaeso-gateway-profile-amd64.tar.zst` and `kaeso-gateway-profile-arm64.tar.zst`, each with a `gateway-profile.txt` that names its source, compiler and SHA-256. With one, you can build the release's image yourself:

```bash
tag=v0.2.0 arch=amd64
git clone --depth 1 --branch "$tag" https://github.com/logicplanes/kaeso.git
cd kaeso
gh release download "$tag" --repo logicplanes/kaeso --pattern "kaeso-gateway-profile-$arch.tar.zst"
tar --zstd -xf "kaeso-gateway-profile-$arch.tar.zst"
docker build -f deploy/gateway.Dockerfile --platform "linux/$arch" \
  --build-arg VERSION="${tag#v}" --build-arg PROFILE=dist \
  --build-arg PGO="$(sed -n 's/^sha256=//p' "gateway-profile-$arch/gateway-profile.txt")" \
  --build-context profile="gateway-profile-$arch" .
```

### Commits and attestations

The run starts on `prod`'s commit. When the version changes, the Tag job commits `Release X.Y.Z` on top of it and tags that commit `vX.Y.Z`. The release commit changes only `CHANGELOG.md`, the pages' dates in `apps/docs/lastmod.json` and `apps/showcase/lastmod.json`, the [MCP view](#the-mcp-view), and the files `node scripts/version.mjs files` lists. Before it commits, the Tag job checks that the view is the one another job built, and that the other changes, apart from `CHANGELOG.md` and the dates, equal what `node scripts/version.mjs set` writes in a job of its own.

The Tag job pushes the tag and then fast-forwards `prod` to the release commit, or leaves that push to you in step 5. It also fast-forwards `claude-plugin` to the release commit, or shows the command for it in its summary. Every image, package and asset is built from the tag.

`gh attestation verify` and the updater check the attestations of the images and of `release.json`. They name the commit the run started on, since GitHub signs them for the run, and `release.json` names the same commit. The build provenance inside each image, which BuildKit writes, names the tag's commit as its source. The tag's commit is therefore the attested commit, or a release commit directly on top of it that changes only the version and the changelog.

### Signing releases

The GitHub release job signs `release.json` with every key in `crates/kaeso-update/data/release-keys.txt` and attaches the signatures as `release.json.sig` (`scripts/release-signature.mjs`). Each line of the list is `<key id>:<base64 Ed25519 key>` or `<key id>:ml-dsa-87:<base64 ML-DSA-87 key>`, and the private keys are the release environment's secret `KAESO_RELEASE_SIGNING_KEYS`, in PEM. The job stops when the secret lacks the private key of a listed key, so no release goes out without a signature that updaters require. Updaters built with a key in the list refuse a `release.json` without a valid signature of each one; while the list is empty, the job signs nothing.

Make a key pair, keep the private file off the repository and put it in the secret:

```bash
node scripts/release-signature.mjs keygen kaeso-release-1 ~/kaeso-release-1.pem
gh secret set KAESO_RELEASE_SIGNING_KEYS --env release --repo logicplanes/kaeso < ~/kaeso-release-1.pem
```

The command prints the two public key lines for `release-keys.txt`. Add them in a pull request, and set the secret before the next release, which the first updaters with the keys will then verify.

## The MCP view

`crates/kaeso-server/assets/mcp-stats.html` is the page Kaeso's MCP server shows its usage statistics in, one document built from `apps/mcp-views` and the UI library. The gateway takes it as it is, so `cargo build` needs no Node.js.

Only a release writes it. Nearly every change to the UI library builds another page, so pull requests that each brought their own would always conflict. **Prepare** builds the page from the release's sources, and so does **Check the MCP view**, on its own. **Tag** goes on only when both are the same, byte for byte, so the gateway of a release, prereleases included, always holds the page of its own sources.

Between releases, a gateway built from `dev` shows the last release's page. CI still builds and checks the new one for every pull request, says in the summary of **TypeScript build** whether the two differ, and refuses a pull request that changes the file. To try your page in a gateway, run `pnpm --filter kaeso-mcp-views build` and `pnpm --filter kaeso-mcp-views embed`, and take the file back before you commit.

## The app for Mac

The Release workflow's **App for Mac** job builds the [Kaeso app for Mac](../console/desktop-app.md) from the tag on a macOS runner, with `apps/desktop/scripts/package.sh`. The app brings the [`kaeso` command](#the-kaeso-command) along, so the job waits for the **CLI** jobs and puts their two archives for macOS into it, as one file for both processors (`apps/desktop/scripts/command.sh`). It signs the app with a Developer ID and the hardened runtime, has Apple notarize it, and staples the ticket to the app and to `Kaeso-X.Y.Z.dmg`. For a stable release, `apps/desktop/scripts/appcast.sh` then signs the disk image for Sparkle, the app's updater, and writes `appcast.xml` with the GitHub release's notes, which the app shows to people who chose to be asked before an update installs. **Attest the app for Mac** records the disk image's build provenance, and **GitHub release** waits for both jobs and puts the disk image and `appcast.xml` on the release with everything else: a published release takes no more files.

Installed apps read `appcast.xml` from the latest release, which a pre-release never is. A pre-release gets its disk image without `appcast.xml`, so no app offers it as an update. A stable release that ships without the app keeps the `appcast.xml` of the release before it, so installed apps always find their feed.

The **Signing secrets of the app for Mac** job comes first, on Ubuntu. While a secret or the variable below is missing, it names them in its summary, **App for Mac** is skipped without waiting for a macOS runner, and the release goes out without the app. Both jobs run in the `release-macos` environment, so a release with the app asks for your approval twice. When the app fails to build or Apple doesn't notarize it, nothing is published: run the failed jobs again.

To ship an app signed and notarized elsewhere, put `Kaeso-X.Y.Z.dmg` and its `appcast.xml` on a draft release `vX.Y.Z` before you run Release. **GitHub release** adds its files to the draft, keeps the draft's `appcast.xml` and publishes it. A disk image added this way has no build provenance from the workflow:

```bash
gh release create v0.2.0 --repo logicplanes/kaeso --draft --title "Kaeso 0.2.0" Kaeso-0.2.0.dmg appcast.xml
```

### Set up the app's release

Do this once, on a Mac with the Developer ID Application certificate of the Apple Developer team:

1. Under the repository's **Settings** › **Environments**, create `release-macos`, with you as required reviewer and `prod` as its only deployment branch.
2. Export the certificate with its private key from Keychain Access as a `.p12` file with a password. Store the file and the password, then delete the file:

   ```bash
   base64 -i developer-id.p12 | gh secret set MACOS_CERTIFICATE_P12 --env release-macos --repo logicplanes/kaeso
   gh secret set MACOS_CERTIFICATE_PASSWORD --env release-macos --repo logicplanes/kaeso
   rm developer-id.p12
   ```

3. In App Store Connect, under **Users and Access** › **Integrations**, create a team API key with the **Developer** role. Store the downloaded `.p8` file, its key ID and the issuer ID above the list of keys:

   ```bash
   base64 -i AuthKey_ABC123DEF4.p8 | gh secret set APPLE_API_KEY_P8 --env release-macos --repo logicplanes/kaeso
   gh secret set APPLE_API_KEY_ID --env release-macos --repo logicplanes/kaeso --body ABC123DEF4
   gh secret set APPLE_API_ISSUER_ID --env release-macos --repo logicplanes/kaeso
   ```

4. Download the Sparkle release that `exactVersion` in `apps/desktop/project.yml` names from [Sparkle's releases](https://github.com/sparkle-project/Sparkle/releases) and unpack it. In its folder, make the update key pair. `generate_keys` keeps the private key in your login keychain and prints the public key:

   ```bash
   ./bin/generate_keys --account kaeso
   ```

5. Store the private key as a secret and the public key as a repository variable, which every app built from then on trusts:

   ```bash
   ./bin/generate_keys --account kaeso -x sparkle-private-key
   gh secret set SPARKLE_PRIVATE_KEY --env release-macos --repo logicplanes/kaeso < sparkle-private-key
   rm sparkle-private-key
   ./bin/generate_keys --account kaeso -p | gh variable set KAESO_SPARKLE_PUBLIC_KEY --repo logicplanes/kaeso
   ```

> [!IMPORTANT]
> Back up the private key from your keychain. Installed apps take only updates signed with it: without it, every copy stays on its version until people download the app again.

`appcast.sh` refuses to write `appcast.xml` when the signature doesn't verify with `KAESO_SPARKLE_PUBLIC_KEY`, so a key pair that doesn't match stops the job instead of reaching installed apps.

### Check a release's disk image

Download the disk image, then check that Gatekeeper accepts it, that its notarization ticket is stapled and that this workflow built it:

```bash
gh release download v0.2.0 --repo logicplanes/kaeso --pattern 'Kaeso-*.dmg'
spctl -a -vv -t open --context context:primary-signature Kaeso-0.2.0.dmg
xcrun stapler validate Kaeso-0.2.0.dmg
gh attestation verify Kaeso-0.2.0.dmg --repo logicplanes/kaeso
```

`spctl` answers `accepted` and `source=Notarized Developer ID`. Open the disk image and check the app in it the same way:

```bash
spctl -a -vv /Volumes/Kaeso/Kaeso.app
xcrun stapler validate /Volumes/Kaeso/Kaeso.app
```

`apps/desktop/scripts/package.sh` without settings builds the same disk image on your Mac, signed ad hoc and not notarized. It builds the `kaeso` command from the checkout for this Mac's processor alone; `KAESO_CLI` names a folder with a release's archives to take instead. `--help` lists its settings.

## The app for Windows and Linux

The Release workflow's **App for Linux** and **App for Windows** jobs build the [Kaeso app for Windows and Linux](../console/desktop-app-windows-linux.md) from the tag: a deb, an rpm and an AppImage for x86_64 and for aarch64 on Ubuntu 22.04, and the installer for x86_64 on Windows. Each package is named `Kaeso-X.Y.Z-<system>-<architecture>`, such as `Kaeso-X.Y.Z-linux-x86_64.deb` or `Kaeso-X.Y.Z-windows-x86_64-setup.exe`, and has a signature beside it, in a file of the same name that ends in `.sig`.

Each package carries the [`kaeso` command](#the-kaeso-command) of the same release, which the app runs to install and start Kaeso on the computer. These jobs therefore wait for the **CLI** jobs, check the archive they built against `kaeso-checksums.txt` and put its command into the package (`scripts/desktop-command.mjs`): the static build on Linux, so that it runs from an AppImage too.

**Attest the app for Windows and Linux** records each package's build provenance. For a stable release, **GitHub release** writes `desktop-update.json`, which names the version and, for each system, architecture and kind of package, its address and signature, and carries the release's notes, which the app shows before it asks to install (`scripts/desktop-update.mjs`). It puts the packages, their signatures and that file on the release.

Installed apps read `desktop-update.json` from the latest release, which a pre-release never is. A pre-release gets its packages without the file, so no app offers it as an update. A stable release that ships without the app keeps the `desktop-update.json` of the release before it.

The jobs run in the `release-desktop` environment. While the secret or the variable below is missing, they only name them in their summary, and the release goes out without the app. The Windows installer has no code-signing certificate, so SmartScreen may warn people who open it.

The AppImage contains GTK and WebKitGTK, which are under the LGPL ([licenses](contributing.md#the-app-for-windows-and-linux)).

### Set up the app's updates

Do this once:

1. Under the repository's **Settings** › **Environments**, create `release-desktop`, with you as required reviewer and `prod` as its only deployment branch.
2. Make the update key pair, with a password. The command writes the private key to `kaeso-desktop.key` and the public key to `kaeso-desktop.key.pub`:

   ```bash
   pnpm --filter kaeso-desktop app signer generate --write-keys kaeso-desktop.key
   ```

3. Store the private key and its password as secrets, and the public key as a repository variable, which every app built from then on trusts. Then move the private key off this computer:

   ```bash
   gh secret set TAURI_SIGNING_PRIVATE_KEY --env release-desktop --repo logicplanes/kaeso < kaeso-desktop.key
   gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD --env release-desktop --repo logicplanes/kaeso
   gh variable set KAESO_UPDATER_PUBLIC_KEY --repo logicplanes/kaeso < kaeso-desktop.key.pub
   ```

> [!IMPORTANT]
> Back up the private key and its password. Installed apps take only updates signed with it: without it, every copy stays on its version until people download the app again.

### Check a release's packages

Download a package and check that this workflow built it:

```bash
gh release download v0.2.0 --repo logicplanes/kaeso --pattern 'Kaeso-*-linux-x86_64.deb'
gh attestation verify Kaeso-0.2.0-linux-x86_64.deb --repo logicplanes/kaeso
```

`pnpm --filter kaeso-desktop app build` builds the same packages on your computer, without the update key, so they never update themselves.

## The kaeso command

The Release workflow's **CLI** jobs build the [`kaeso` command](../cli/install.md) from the tag for eight targets, each on a runner of its own system and processor: macOS and Windows for `aarch64` and `x86_64`, and Linux for both with glibc on Ubuntu 22.04 and as a static musl build. Each job packs `kaeso-X.Y.Z-<target>.tar.gz`, or `.zip` for Windows, with the command, its completions, its manual pages and the license (`scripts/cli-release.mjs`). The static builds also become `kaeso-cli-X.Y.Z-linux-<architecture>.deb` and `.rpm`.

Before a job uploads its archive, it installs the archive with the installer and upgrades it with `kaeso upgrade`, both from a copy of the release on the runner. CI runs the same jobs for a pull request that changes the command, so a release is never the first build of a target. For each system it builds one archive; those for the other processors follow when the change is to a dependency, the build or the packaging, the only parts that can differ between processors, and on every run on `dev`. The archive for Macs with an Apple processor is only compiled there, and built and run on such a Mac by the **Arm Macs** workflow on `dev`.

A release waits for a Mac with an Apple processor twice: in **Checks**, for this archive and the [app for Mac](#the-app-for-mac)'s tests, and after **Tag**, for the archive and the app it publishes. Before **Tag**, nothing is published yet. After it, the images, the npm packages and the crates are out, but the GitHub release waits, so no install is offered the new version. [Unstarted jobs](testing.md#continuous-integration) starts a job that got no machine again.

**kaeso downloads** then writes `kaeso-checksums.txt`, the SHA-256 of every archive and package, and adds the installers as `install-cli.sh` and `install-cli.ps1`. **Attest the CLI** records the build provenance of all of them. **GitHub release** signs `kaeso-checksums.txt` like `release.json` ([signing releases](#signing-releases)) and puts everything on the release. The installers and `kaeso upgrade` read `kaeso-checksums.txt` from the latest release, which a pre-release never is.

### Publish the package manifests

A release carries `kaeso-cli-X.Y.Z-package-manifests.tar.gz`: a Homebrew formula, a Scoop manifest and the winget manifests of `Logicplanes.KaesoCLI`, filled in with the release's addresses and checksums from the templates in `crates/kaeso-cli/packaging`. The Release workflow publishes the Homebrew formula to `logicplanes/homebrew-tap` after a stable release, so `brew install logicplanes/tap/kaeso` installs it. A pre-release does not replace that formula. To offer a release through Scoop or winget, download the archive and put its files where that manager reads them:

```bash
gh release download v0.2.0 --repo logicplanes/kaeso --pattern 'kaeso-cli-*-package-manifests.tar.gz'
tar -xzf kaeso-cli-0.2.0-package-manifests.tar.gz
```

- `homebrew/kaeso.rb` is what that workflow puts in `Formula/kaeso.rb`.
- `scoop/kaeso.json` goes into the `bucket` folder of a bucket.
- The files in `winget` go into `manifests/l/Logicplanes/KaesoCLI/0.2.0` of a pull request to `microsoft/winget-pkgs`.

`kaeso upgrade` leaves a command alone that one of them installed, and names the manager's own update.

### Check a release's command

Download an archive and check that this workflow built it:

```bash
gh release download v0.2.0 --repo logicplanes/kaeso --pattern 'kaeso-0.2.0-x86_64-unknown-linux-gnu.tar.gz'
gh attestation verify kaeso-0.2.0-x86_64-unknown-linux-gnu.tar.gz --repo logicplanes/kaeso
```

## Make a pre-release

Run the Release workflow on `prod` with a version such as `0.2.0-rc.1`. A pre-release gets the `next` tag on npm and only its version as an image tag, and GitHub never marks it as the latest release. Deploying the sites after it is optional.

## Make a hotfix

A hotfix fixes the latest release without what `dev` has gathered since. It works while `prod` hasn't moved past that release's tag.

1. Branch from the release's tag:

   ```bash
   git fetch origin --tags
   git switch -c hotfix/0.2.1 v0.2.0
   ```

2. Fix the bug with a test that shows it, and add a line under `[Unreleased]` in `CHANGELOG.md`. That line is the hotfix's changelog.
3. Push the branch to `prod`:

   ```bash
   git push origin hotfix/0.2.1:prod
   ```

4. Run the Release workflow on `prod` with the hotfix's version.
5. Bring the hotfix into `dev` as in [make a release](#make-a-release). If `CHANGELOG.md` conflicts, keep the lines of `dev` under `[Unreleased]` and the hotfix's section below them.

## Withdraw a release

When a fault shows after you started a release, stop the run: cancel it, or reject the job that waits. Installs, the apps and the installers learn of a version only from its GitHub release, the last thing a run publishes, so none of them gets a release that stopped before. What is already public stays, since someone may have it: never delete or move a tag, and never replace an image or a package.

| Stopped | Already public | Next number |
| --- | --- | --- |
| Before **Tag** ran | Nothing | The same |
| After **Tag** | The tag, with the release commit on `prod` and `claude-plugin` | The next one |
| After the images, the packages or the templates | These too, and `latest` points to them: for the images with `MAJOR.MINOR`, on npm, and in the templates the Launch on AWS button opens | The next one |
| After **GitHub release** | Everything, and installs may run it. Don't withdraw it: make a [hotfix](#make-a-hotfix) | The next one |

After **Tag**:

1. Merge the tag into `dev` as in step 5 of [make a release](#make-a-release). The next release stops in **Validate** without it.
2. Fix the fault on `dev` and make the next release soon, since only that moves every `latest` on. If it takes longer than a day, point the images and npm back to the last published version, such as 0.2.0:

   ```bash
   for image in gateway console updater; do
     docker buildx imagetools create -t "ghcr.io/logicplanes/kaeso-$image:latest" "ghcr.io/logicplanes/kaeso-$image:0.2.0"
   done
   npm dist-tag add @logicplanes/kaeso-tokens@0.2.0 latest
   npm dist-tag add @logicplanes/kaeso-ui@0.2.0 latest
   ```

3. If the fault is in a package itself, warn people who have it: `npm deprecate` for npm, `cargo yank` for crates.io.

The next release does the rest: its notes hold everything since the last published release, and a step by hand that came with the withdrawn one still counts. To say in public that a version was withdrawn, give its tag a GitHub release marked as a pre-release, with a sentence on why and no files. It still counts as withdrawn.

## Deploy the sites

The documentation at docs.kaeso.app and the showcase at ui.kaeso.app are static sites, built from a release's tag:

```bash
git fetch origin --tags
git checkout v0.2.0
pnpm install --frozen-lockfile && pnpm build:packages
pnpm --filter kaeso-docs build
pnpm --filter kaeso-showcase build
```

The documentation's build reads the star count of logicplanes/kaeso from GitHub's API for its sidebar. Set `GITHUB_TOKEN` so GitHub's limit of 60 requests an hour doesn't apply; without an answer, the site shows no count.

Upload `apps/docs/dist` and `apps/showcase/dist` as they are. They hold every page in every language, `robots.txt`, `sitemap.xml` and a `404.html` per language. The host has to answer `/console` with `console.html`, and an unknown address with the `404.html` of its language.

### Content Security Policy

Each build writes its site's policy into every page as a `<meta>` tag, and into `csp.txt` and `_headers`. Also send it as the `Content-Security-Policy` header, because only the header can add `frame-ancestors 'none'`. The documentation's header never changes:

```text
default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self' data:; font-src 'self'; connect-src 'self'; object-src 'none'; base-uri 'self'; form-action 'self'; frame-ancestors 'none'
```

The showcase's policy lists a hash for each of its inline scripts and styles, which change with them. Take its header from the `csp.txt` of the build you deploy.
