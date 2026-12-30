---
title: Install and update the CLI
nav: Install and update
description: Install the kaeso command alone on macOS, Linux or Windows, without a server or Docker, keep it up to date, and remove it again.
order: 1
---

Install the `kaeso` command on your computer with one line. This is the command alone, for a Kaeso that already runs somewhere: it needs no server and no Docker. To set up a Kaeso server, follow the [quick start](../get-started/quick-start.md) instead.

```bash tab="macOS and Linux"
curl -fsSL https://kaeso.app/install-cli.sh | sh
```

```powershell tab="Windows"
irm https://kaeso.app/install-cli.ps1 | iex
```

```bash tab="Homebrew"
brew install logicplanes/tap/kaeso
```

Then sign in with `kaeso login` and the address of your Kaeso ([sign in to an instance](index.md#sign-in-to-an-instance)).

## Install with the installer

1. Run the command for your system from the top of this page. On Windows, run it in PowerShell.
2. The installer ends with `kaeso {{version}} is installed at` and the path. On macOS and Linux that is `~/.local/bin/kaeso`, on Windows `%LOCALAPPDATA%\Programs\Kaeso\bin\kaeso.exe`.
3. On macOS and Linux, add the folder to your `PATH` when the installer says it is missing, with the line it prints. On Windows the installer adds it; open a new terminal.
4. Run `kaeso version`. It prints `kaeso {{version}}` and what the command was built from.

The installer picks the download for your system and processor, and compares its SHA-256 with the release's `kaeso-checksums.txt`. It installs nothing when they differ or when the downloaded command doesn't start.

To install into another folder or to install an older release, pass options to the installer:

```bash tab="macOS and Linux"
curl -fsSL https://kaeso.app/install-cli.sh | sh -s -- --dir /usr/local/bin --version {{version}}
```

```powershell tab="Windows"
$env:KAESO_CLI_DIR = "C:\Tools"
$env:KAESO_CLI_VERSION = "{{version}}"
irm https://kaeso.app/install-cli.ps1 | iex
```

On Linux, `--static` installs the static build whatever the system's glibc is.

On a server that reaches only GitHub, run the same installer from the release:

```bash tab="macOS and Linux"
curl -fsSL https://github.com/logicplanes/kaeso/releases/latest/download/install-cli.sh | sh
```

```powershell tab="Windows"
irm https://github.com/logicplanes/kaeso/releases/latest/download/install-cli.ps1 | iex
```

## Install with Homebrew

On macOS and Linux, [Homebrew](https://brew.sh) installs the command from Kaeso's tap, which has every stable release:

```bash
brew install logicplanes/tap/kaeso
```

It also installs the manual pages and the completions for bash, zsh and fish. `brew upgrade kaeso` updates the command.

## Downloads

Every release has these files among the assets of [its page on GitHub](https://github.com/logicplanes/kaeso/releases/latest). The links are those of Kaeso {{version}}.

| System | Processor | Download |
| --- | --- | --- |
| macOS | Apple silicon | [kaeso-{{version}}-aarch64-apple-darwin.tar.gz](https://github.com/logicplanes/kaeso/releases/download/v{{version}}/kaeso-{{version}}-aarch64-apple-darwin.tar.gz) |
| macOS | Intel | [kaeso-{{version}}-x86_64-apple-darwin.tar.gz](https://github.com/logicplanes/kaeso/releases/download/v{{version}}/kaeso-{{version}}-x86_64-apple-darwin.tar.gz) |
| Linux | x86_64 | [kaeso-{{version}}-x86_64-unknown-linux-gnu.tar.gz](https://github.com/logicplanes/kaeso/releases/download/v{{version}}/kaeso-{{version}}-x86_64-unknown-linux-gnu.tar.gz) |
| Linux | ARM64 | [kaeso-{{version}}-aarch64-unknown-linux-gnu.tar.gz](https://github.com/logicplanes/kaeso/releases/download/v{{version}}/kaeso-{{version}}-aarch64-unknown-linux-gnu.tar.gz) |
| Linux, static | x86_64 | [kaeso-{{version}}-x86_64-unknown-linux-musl.tar.gz](https://github.com/logicplanes/kaeso/releases/download/v{{version}}/kaeso-{{version}}-x86_64-unknown-linux-musl.tar.gz) |
| Linux, static | ARM64 | [kaeso-{{version}}-aarch64-unknown-linux-musl.tar.gz](https://github.com/logicplanes/kaeso/releases/download/v{{version}}/kaeso-{{version}}-aarch64-unknown-linux-musl.tar.gz) |
| Windows | x86_64 | [kaeso-{{version}}-x86_64-pc-windows-msvc.zip](https://github.com/logicplanes/kaeso/releases/download/v{{version}}/kaeso-{{version}}-x86_64-pc-windows-msvc.zip) |
| Windows | ARM64 | [kaeso-{{version}}-aarch64-pc-windows-msvc.zip](https://github.com/logicplanes/kaeso/releases/download/v{{version}}/kaeso-{{version}}-aarch64-pc-windows-msvc.zip) |

The Linux downloads need glibc 2.35 or newer, as in Ubuntu 22.04 and Debian 12. The static ones need no library of the system and run on every distribution, Alpine included; the installer chooses them on an older glibc.

Each archive unpacks to one folder with `kaeso`, the completion scripts for five shells in `completions`, the manual pages in `man`, and the license.

### Install a download by hand

1. Download the archive for your system and `kaeso-checksums.txt` into one folder.
2. Check the archive. The command prints the archive's name and `OK`:

   ```bash tab="Linux"
   sha256sum --check --ignore-missing kaeso-checksums.txt
   ```

   ```bash tab="macOS"
   shasum -a 256 --check --ignore-missing kaeso-checksums.txt
   ```

   ```powershell tab="Windows"
   (Get-FileHash kaeso-{{version}}-x86_64-pc-windows-msvc.zip).Hash.ToLower()
   Select-String x86_64-pc-windows-msvc kaeso-checksums.txt
   ```

   On Windows, the two commands print the same hash.

3. Unpack the archive and move `kaeso` into a folder of your `PATH`.

To check where a download was built, verify its attestation with the GitHub CLI. It names the Release workflow and the commit:

```bash
gh attestation verify kaeso-{{version}}-x86_64-unknown-linux-gnu.tar.gz --repo logicplanes/kaeso
```

### Packages for Debian, Ubuntu, Fedora and RHEL

A release also has `kaeso-cli-{{version}}-linux-x86_64.deb` and `.rpm`, and both for `aarch64`. They hold the static build and install `/usr/bin/kaeso`, the manual pages, and the completions for bash, zsh and fish.

```bash tab="Debian and Ubuntu"
sudo apt install ./kaeso-cli-{{version}}-linux-x86_64.deb
```

```bash tab="Fedora and RHEL"
sudo dnf install ./kaeso-cli-{{version}}-linux-x86_64.rpm
```

### Build from source

With [rustup](https://rustup.rs), build the command from Kaeso's repository into Cargo's `bin` folder:

```bash
git clone --depth 1 --branch v{{version}} \
  https://github.com/logicplanes/kaeso.git
cargo install --locked --path kaeso/crates/kaeso-cli
```

## Update the command

`kaeso upgrade` installs the newest release over the command you run:

```bash
kaeso upgrade
```

It prints the change, such as `kaeso 1.4.0 is now 1.5.0.`, or `kaeso {{version}} is already installed.`

The command downloads the release's archive for your system, checks its SHA-256 against `kaeso-checksums.txt`, and starts the new command once before it replaces the old one. A failed or interrupted upgrade leaves the old command in place. On Windows, a file another program holds for a moment, such as a virus scanner checking the new command, is tried again for about two seconds. If it stays held, the error names that file.

- `kaeso upgrade --check` only says whether a newer release exists.
- `kaeso upgrade --to {{version}}` installs that release, also an older one.

`kaeso upgrade` changes the `kaeso` command only. An instance updates itself, or through its own install ([upgrades](../self-hosting/upgrades.md)).

> [!NOTE]
> When a package installed `kaeso`, with a `.deb`, an `.rpm`, Homebrew or another package manager, `kaeso upgrade` leaves the command alone and says how that package is updated.

On a server without access to GitHub, set `KAESO_DOWNLOAD_URL` to a copy of the releases, which the installers and `kaeso upgrade` then download from. The copy serves the same paths as `https://github.com/logicplanes/kaeso/releases`, over HTTPS.

## Read the manual and complete commands

`kaeso man` prints the manual page, and the archives and Linux packages carry one page per command. To read them with `man`, write them into a folder of your `MANPATH`:

```bash
kaeso man --dir ~/.local/share/man/man1
man kaeso-upgrade
```

`kaeso completions` prints the completion script for `bash`, `zsh`, `fish`, `powershell` or `elvish`; the same scripts are in the archive's `completions` folder. For zsh, write it into a folder of your `fpath`, here one that `~/.zshrc` adds with `fpath=(~/.zfunc $fpath)` before it calls `compinit`:

```bash
mkdir -p ~/.zfunc
kaeso completions zsh > ~/.zfunc/_kaeso
```

## Remove the command

Undo what the command set up first, since Claude Code and Codex ask it for their key:

1. Put your coding tools' settings back and archive their keys ([undo it](setup.md#undo-it)):

   ```bash
   kaeso setup --undo
   ```

2. Delete a Kaeso you run on this computer with `kaeso up`, if you no longer need it: that takes the command ([delete an install](local.md#delete-an-install)).

3. Sign out of each instance and take it off your list. `kaeso instance list` shows their names:

   ```bash
   kaeso instance remove Example
   ```

4. Remove the command the way you installed it. The first line is for the installer on macOS and Linux:

   ```bash tab="macOS and Linux"
   rm ~/.local/bin/kaeso
   ```

   ```powershell tab="Windows"
   Remove-Item -Recurse "$env:LOCALAPPDATA\Programs\Kaeso\bin"
   ```

   ```bash tab="Homebrew"
   brew uninstall kaeso
   ```

   ```bash tab="Debian and Ubuntu"
   sudo apt remove kaeso-cli
   ```

   ```bash tab="Fedora and RHEL"
   sudo dnf remove kaeso-cli
   ```

   On Windows, the installer also added that folder to your `Path`. Take it out under **Edit environment variables for your account**. If you installed into another folder, delete `kaeso` there.

What stays is Kaeso's settings folder with your instance list ([where the list is](instance-list.md#where-the-list-is)). Any sign-in you didn't end stays in your system's credential store, under `app.kaeso.cli`.

> [!WARNING]
> Delete the settings folder only when nothing else uses it. The Kaeso app for Windows and Linux reads the same list, and an install you made with `kaeso up` keeps its passwords and `master-keys` there.

## When something goes wrong

### `kaeso: command not found`

The folder the installer wrote to isn't on your `PATH`. Add the line the installer printed to your shell's startup file, such as `~/.zshrc` or `~/.bashrc`, and open a new terminal.

### The installer says the archive is not the one the release lists

The download broke on the way, or something between you and GitHub changed it. Run the installer again. When it stays, download from another network and report it.

### `kaeso upgrade` says you may not write to the folder

The command lies in a folder your account can't write to, such as `/usr/local/bin`. Run `sudo kaeso upgrade`, on Windows `kaeso upgrade` in a terminal started as administrator, or install into your home folder with the installer.

## Next steps

- [Kaeso CLI](index.md): Sign in to an instance and run your first commands.
- [Commands](reference.md): Look up `kaeso upgrade`, `kaeso version` and every other command.
