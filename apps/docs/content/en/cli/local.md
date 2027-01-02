---
title: Run Kaeso on your machine
nav: Local installs
description: Install, start, update and delete a Kaeso on your own machine with kaeso up and Docker, several side by side.
order: 1
---

`kaeso up` installs Kaeso on your machine and starts it in Docker. One command gives you a running instance to try Kaeso or to develop against, and `kaeso` manages it from then on.

```bash
kaeso up
```

For a server that others reach under a domain, use [the installer](../self-hosting/installation.md) instead. The Kaeso app for [Mac](../console/desktop-app.md#set-up-kaeso-on-this-mac) and the one for [Windows and Linux](../console/desktop-app-windows-linux.md#run-kaeso-on-this-computer) do the same without a terminal, and show the installs you make here.

## Before you begin

- The `kaeso` command ([install the command](index.md#install-the-command)).
- Docker with Compose 2.24 or newer: Docker Desktop, OrbStack or Colima on macOS, Docker Desktop on Windows, and Docker Engine 28 or newer, or Docker Desktop, on Linux. An older Docker Engine lets other machines on your network reach the install.
- 4 GB of memory and 5 GB of free disk for Docker, on a 64-bit Intel, AMD or Arm machine.

## Check Docker

```bash
kaeso local check
```

The command says which Docker the machine has, whether Kaeso can run in it, and what to do when it can't. It starts and changes nothing.

## Start Kaeso

1. Run `kaeso up`. When Docker isn't running, the command starts it: the one your Docker context names, otherwise the one it finds. On Linux, the system may ask for your password. The first run then downloads Kaeso's images and takes a few minutes. On a terminal you see how much of the download is done. When the start takes longer, the command says what it waits for, such as the databases or the gateway, and how long the start has taken so far.
2. The command prints `Kaeso "local" runs at http://localhost:8080.` and opens the setup link in your browser.
3. Create the first user on the page that opens.

The install is named `local` and is now the current instance in your [instance list](instance-list.md). It answers only on your machine, on the first free port from 8080; `--port` chooses another one. `--no-open` prints the setup link without opening it.

Kaeso doesn't send email from a local install. The person who should get an invitation or a sign-in link never does, and the links appear nowhere else. To send email, [add your SMTP server](../self-hosting/email.md#set-up-smtp) to the `.env` in the install's folder.

## Stop and start it

```bash
kaeso down
kaeso up
kaeso restart gateway
```

`kaeso down` stops the install and keeps its data, and `kaeso up` starts it again. `kaeso restart` restarts every service, or only the ones you name.

## See what it does

`kaeso status` shows whether the install runs, its address, version and folder, and the state of each service:

```bash
kaeso status
kaeso logs gateway --follow
```

`kaeso logs` prints the last 100 lines of every service, or of the ones you name. `--follow` keeps printing new lines until you press Ctrl+C. `kaeso down` removes the containers and their logs with them, so the command then says that the install isn't running.

## Run several installs

Give `kaeso up` a name to install another Kaeso beside the first. Each install has its own port, data and entry in the instance list:

```bash
kaeso up work --port 9000
kaeso local list
kaeso status --instance work
```

A name has 1 to 32 lowercase letters, digits and hyphens. The other commands act on the install you name with `--instance`, otherwise on the current instance's install, or on the only one.

## Reach servers on your computer

A new install can't reach the servers on your computer, such as LM Studio or Ollama. At the first start, `kaeso up` asks on a terminal whether it may; without an answer, without a terminal and with `--json` it stays off. `--local-servers` says yes in advance. An install you have already changes with:

```bash
kaeso local servers on
```

Enter `host.docker.internal` as the host then, such as `http://host.docker.internal:1234` for LM Studio. `kaeso local servers off` ends the access. Both restart the gateway when the install runs.

The access is for the install's custom providers and MCP servers. Its admins can then reach every server on your computer, also those that listen only on `127.0.0.1`; with Docker Engine on Linux, those stay out of reach. Kaeso allows the computer's one address and no other. Docker can change that address, so every `kaeso up`, `restart` and `update` looks it up again. When you changed the install's `compose.override.yaml` yourself, the command leaves it alone and prints the lines to add.

### Rootless Docker

A [rootless Docker](https://docs.docker.com/engine/security/rootless/) on Linux keeps its containers in a network of its own, and the address it names for your computer leads back into that network. The command tries that address first. When nothing answers there, `kaeso local servers on` says so and changes nothing, and `kaeso up --local-servers` goes on without the access.

Two of Docker's own settings open the way:

1. Look up which network driver this Docker uses. `docker version` names it under `rootlesskit`, as `NetworkDriver`. Each has its own address for your computer:

   | `NetworkDriver` | Address |
   | --- | --- |
   | `gvisor-tap-vsock` | `10.0.2.1` |
   | `slirp4netns`, `pasta` | `10.0.2.2` |

   Name that address in `~/.config/docker/daemon.json`:

   ```json
   { "host-gateway-ips": ["10.0.2.1"] }
   ```

2. Let it lead there. Run `systemctl --user edit docker` and add:

   ```ini
   [Service]
   Environment="DOCKERD_ROOTLESS_ROOTLESSKIT_DISABLE_HOST_LOOPBACK=false"
   ```

3. Restart Docker and allow the access again:

   ```bash
   systemctl --user restart docker
   kaeso local servers on
   ```

> [!WARNING]
> With these settings every container of this Docker, not only Kaeso's, can reach all servers on your computer, also those that listen only on `127.0.0.1`. Docker keeps that way closed by default.

## Update it

```bash
kaeso update
```

The command moves the install to the newest stable release, or to the one `--version` names, and restarts it. It checks the release against its manifest and lets the new release check your settings before anything changes. When a release's notes list steps by hand, the command asks first; `--yes` answers for you.

On Linux with Docker Engine, a new install also runs Kaeso's [updater](../self-hosting/upgrades.md#the-updater), so instance admins can update from the console. `kaeso up --no-updater` leaves it out.

An install without the updater, as on a Mac or Windows, updates from its console inside the [Kaeso app](../console/desktop-app.md#manage-the-kaeso-on-this-mac): **Update now** under **Settings** › **Instance** › **Updates** has the app install the newest release. In a browser, that page names `kaeso update`.

While the updater installs a release, `kaeso update`, `up`, `down`, `restart`, `local servers` and `local remove` wait until it is done and show its progress. When it installed the release you asked for, `kaeso update` has nothing left to do. The updater stands still while one of these commands works. It runs again when the command ends, also after an error or Ctrl+C, unless the command stopped or deleted the install.

## Run the install's Kaeso commands

`kaeso admin` runs a command of the install's `kaeso-instance` binary, such as a new setup link or removing a user's two-factor authentication ([run Kaeso's commands](../self-hosting/installation.md#run-kaesos-commands)):

```bash
kaeso admin setup-link
kaeso admin user reset-2fa owner@example.com
```

`kaeso admin help` lists the commands. Options of `kaeso` itself, such as `--instance`, go before `admin`.

## Delete an install

```bash
kaeso local remove work
```

> [!WARNING]
> This deletes the install's users, keys, settings and request logs for good. No command brings them back.

On a terminal the command asks you to type the install's name. With `--json` or without a terminal it deletes only with `--yes`. The install also leaves your instance list.

## When something fails

| The command says | Do this |
| --- | --- |
| Docker isn't installed | Install Docker Desktop or Docker Engine |
| Docker isn't running | Start Docker Desktop, or the Docker service. `kaeso up` couldn't do it |
| The data is in another Docker | Start the Docker the install was made in, or choose it with `docker context use` |
| Docker was started and didn't answer | Look whether Docker Desktop asks for something, such as accepting its terms |
| The port is taken | Pass another `--port`, or stop the other program |
| Docker's disk is full | Free space with `docker system prune`, or enlarge Docker Desktop's disk |
| The install didn't start | Read `kaeso logs`, fix the cause, run `kaeso up` again |
| A service is missing, or an update left containers behind | Run `kaeso up`. It clears those containers away, keeps the data and starts what is missing |
| A service isn't healthy | Read its log with `kaeso logs <service>`, fix the cause, run `kaeso restart <service>` |

## Next steps

- [Commands](reference.md#local-installs): Look up every option of the commands for local installs.
- [Instance list and sign-ins](instance-list.md#local-installs): See where the files of a local install are.
- [Kaeso CLI](index.md#sign-in-to-an-instance): Sign in to the install to manage it from the terminal.
