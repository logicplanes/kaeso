---
title: Kaeso auf Ihrem Rechner betreiben
nav: Lokale Installationen
description: Mit kaeso up und Docker ein Kaeso auf dem eigenen Rechner installieren, starten, aktualisieren und löschen, auch mehrere nebeneinander.
order: 1
---

`kaeso up` installiert Kaeso auf Ihrem Rechner und startet es in Docker. Ein Befehl gibt Ihnen eine laufende Instanz, um Kaeso auszuprobieren oder dagegen zu entwickeln. Danach verwaltet `kaeso` sie.

```bash
kaeso up
```

Für einen Server, den andere unter einer Domain erreichen, nutzen Sie stattdessen [das Installationsskript](../self-hosting/installation.md). Die Kaeso-App für den [Mac](../console/desktop-app.md#kaeso-auf-diesem-mac-einrichten) und die für [Windows und Linux](../console/desktop-app-windows-linux.md#kaeso-auf-diesem-computer-betreiben) können dasselbe ohne Terminal und zeigen auch die Installationen, die Sie hier anlegen.

## Bevor Sie beginnen

- Der Befehl `kaeso` ([den Befehl installieren](index.md#den-befehl-installieren)).
- Docker mit Compose 2.24 oder neuer: Docker Desktop, OrbStack oder Colima unter macOS, Docker Desktop unter Windows, Docker Engine 28 oder neuer oder Docker Desktop unter Linux. Eine ältere Docker Engine lässt andere Rechner in Ihrem Netz auf die Installation zugreifen.
- 4 GB Arbeitsspeicher und 5 GB freier Speicherplatz für Docker, auf einem 64-Bit-Rechner mit Intel-, AMD- oder Arm-Prozessor.

## Docker prüfen

```bash
kaeso local check
```

Der Befehl sagt, welches Docker der Rechner hat, ob Kaeso darin laufen kann und was zu tun ist, wenn nicht. Er startet und ändert nichts.

## Kaeso starten

1. Führen Sie `kaeso up` aus. Läuft Docker nicht, startet der Befehl es: das Docker, das Ihr Docker-Kontext nennt, sonst das gefundene. Unter Linux fragt das System möglicherweise nach Ihrem Passwort. Der erste Lauf lädt danach die Images von Kaeso herunter und dauert einige Minuten. In einem Terminal sehen Sie, wie viel davon geschafft ist. Dauert der Start länger, sagt der Befehl, worauf er wartet, etwa auf die Datenbanken oder das Gateway, und wie lange der Start schon dauert.
2. Der Befehl gibt `Kaeso „local“ läuft unter http://localhost:8080.` aus und öffnet den Einrichtungslink in Ihrem Browser.
3. Legen Sie auf der geöffneten Seite den ersten Benutzer an.

Die Installation heißt `local` und ist jetzt die aktuelle Instanz Ihrer [Instanzliste](instance-list.md). Sie antwortet nur auf Ihrem Rechner, auf dem ersten freien Port ab 8080; `--port` wählt einen anderen. `--no-open` gibt den Einrichtungslink aus, ohne ihn zu öffnen.

Eine lokale Installation versendet keine E-Mails. Eine Einladung oder ein Anmeldelink erreicht also niemanden, und die Links stehen auch sonst nirgends. Damit E-Mails ankommen, [tragen Sie Ihren SMTP-Server](../self-hosting/email.md#smtp-einrichten) in die `.env` im Ordner der Installation ein.

## Anhalten und starten

```bash
kaeso down
kaeso up
kaeso restart gateway
```

`kaeso down` hält die Installation an und behält ihre Daten, `kaeso up` startet sie wieder. `kaeso restart` startet alle Dienste neu oder nur die genannten.

## Sehen, was sie tut

`kaeso status` zeigt, ob die Installation läuft, ihre Adresse, ihre Version, ihren Ordner und den Zustand jedes Dienstes:

```bash
kaeso status
kaeso logs gateway --follow
```

`kaeso logs` gibt die letzten 100 Zeilen aller Dienste aus oder die der genannten. Mit `--follow` folgen neue Zeilen, bis Sie Strg+C drücken. `kaeso down` entfernt die Container und mit ihnen die Protokolle; der Befehl sagt dann, dass die Installation nicht läuft.

## Mehrere Installationen betreiben

Geben Sie `kaeso up` einen Namen, um ein weiteres Kaeso neben dem ersten zu installieren. Jede Installation hat ihren eigenen Port, ihre eigenen Daten und ihren Eintrag in der Instanzliste:

```bash
kaeso up work --port 9000
kaeso local list
kaeso status --instance work
```

Ein Name hat 1 bis 32 Kleinbuchstaben, Ziffern und Bindestriche. Die anderen Befehle wirken auf die Installation, die Sie mit `--instance` nennen, sonst auf die der aktuellen Instanz oder auf die einzige.

## Server auf Ihrem Computer erreichen

Eine neue Installation erreicht die Server auf Ihrem Computer nicht, etwa LM Studio oder Ollama. Beim ersten Start fragt `kaeso up` in einem Terminal, ob sie das darf; ohne Antwort, ohne Terminal und mit `--json` bleibt es aus. `--local-servers` sagt im Voraus Ja. Eine vorhandene Installation ändern Sie so:

```bash
kaeso local servers on
```

Geben Sie dann `host.docker.internal` als Host ein, etwa `http://host.docker.internal:1234` für LM Studio. `kaeso local servers off` beendet den Zugriff. Läuft die Installation, starten beide das Gateway neu.

Der Zugriff gilt für die eigenen Anbieter und MCP-Server der Installation. Ihre Admins können dann jeden Server auf Ihrem Computer erreichen, auch solche, die nur auf `127.0.0.1` lauschen; mit Docker Engine unter Linux bleiben diese unerreichbar. Kaeso erlaubt nur die eine Adresse des Computers. Docker kann sie ändern, daher sehen `kaeso up`, `restart` und `update` jedes Mal nach. Haben Sie die `compose.override.yaml` der Installation selbst geändert, lässt der Befehl sie unberührt und gibt die nötigen Zeilen aus.

### Rootless Docker

Ein [Rootless-Docker](https://docs.docker.com/engine/security/rootless/) unter Linux hält seine Container in einem eigenen Netz, und die Adresse, die es für Ihren Computer nennt, führt in dieses Netz zurück. Der Befehl probiert diese Adresse zuerst aus. Antwortet dort nichts, sagt `kaeso local servers on` das und ändert nichts, und `kaeso up --local-servers` macht ohne den Zugriff weiter.

Zwei Einstellungen von Docker selbst öffnen den Weg:

1. Sehen Sie nach, welchen Netzwerktreiber dieses Docker verwendet. `docker version` nennt ihn unter `rootlesskit` als `NetworkDriver`. Jeder hat eine eigene Adresse für Ihren Computer:

   | `NetworkDriver` | Adresse |
   | --- | --- |
   | `gvisor-tap-vsock` | `10.0.2.1` |
   | `slirp4netns`, `pasta` | `10.0.2.2` |

   Nennen Sie diese Adresse in `~/.config/docker/daemon.json`:

   ```json
   { "host-gateway-ips": ["10.0.2.1"] }
   ```

2. Lassen Sie sie dorthin führen. Führen Sie `systemctl --user edit docker` aus und ergänzen Sie:

   ```ini
   [Service]
   Environment="DOCKERD_ROOTLESS_ROOTLESSKIT_DISABLE_HOST_LOOPBACK=false"
   ```

3. Starten Sie Docker neu und erlauben Sie den Zugriff erneut:

   ```bash
   systemctl --user restart docker
   kaeso local servers on
   ```

> [!WARNING]
> Mit diesen Einstellungen kann jeder Container dieses Dockers, nicht nur die von Kaeso, alle Server auf Ihrem Computer erreichen, auch solche, die nur auf `127.0.0.1` lauschen. Docker hält diesen Weg sonst geschlossen.

## Aktualisieren

```bash
kaeso update
```

Der Befehl bringt die Installation auf das neueste stabile Release oder auf das mit `--version` genannte und startet sie neu. Er prüft das Release gegen sein Manifest und lässt das neue Release Ihre Einstellungen prüfen, bevor sich etwas ändert. Nennen die Hinweise eines Release Schritte von Hand, fragt der Befehl zuerst; `--yes` antwortet für Sie.

Unter Linux mit Docker Engine läuft in einer neuen Installation auch der [Updater](../self-hosting/upgrades.md#der-updater) von Kaeso, sodass Instanzadmins aus der Konsole aktualisieren können. `kaeso up --no-updater` lässt ihn weg.

Eine Installation ohne Updater, wie auf einem Mac oder unter Windows, aktualisieren Sie in ihrer Konsole in der [Kaeso-App](../console/desktop-app.md#kaeso-auf-diesem-mac-verwalten): Mit **Jetzt aktualisieren** unter **Einstellungen** › **Instanz** › **Updates** installiert die App das neueste Release. Im Browser nennt die Seite `kaeso update`.

Installiert der Updater gerade ein Release, warten `kaeso update`, `up`, `down`, `restart`, `local servers` und `local remove`, bis er fertig ist, und zeigen seinen Fortschritt. Hat er das gewünschte Release installiert, bleibt für `kaeso update` nichts mehr zu tun. Während einer dieser Befehle arbeitet, steht der Updater still. Endet der Befehl, läuft er wieder, auch nach einem Fehler oder Strg+C, außer der Befehl hat die Installation angehalten oder gelöscht.

## Kaeso-Befehle der Installation ausführen

`kaeso admin` führt einen Befehl des Programms `kaeso-instance` der Installation aus, etwa für einen neuen Einrichtungslink oder das Entfernen der Zwei-Faktor-Authentifizierung eines Benutzers ([Kaeso-Befehle ausführen](../self-hosting/installation.md#kaeso-befehle-ausführen)):

```bash
kaeso admin setup-link
kaeso admin user reset-2fa owner@example.com
```

`kaeso admin help` listet die Befehle auf. Optionen von `kaeso` selbst, etwa `--instance`, stehen vor `admin`.

## Eine Installation löschen

```bash
kaeso local remove work
```

> [!WARNING]
> Das löscht Benutzer, Schlüssel, Einstellungen und Anfrageprotokolle der Installation endgültig. Kein Befehl stellt sie wieder her.

In einem Terminal bittet der Befehl Sie, den Namen der Installation einzugeben. Mit `--json` oder ohne Terminal löscht er nur mit `--yes`. Die Installation verschwindet auch aus Ihrer Instanzliste.

## Wenn etwas fehlschlägt

| Der Befehl meldet | Das tun Sie |
| --- | --- |
| Docker ist nicht installiert | Docker Desktop oder Docker Engine installieren |
| Docker läuft nicht | Docker Desktop oder den Docker-Dienst starten. `kaeso up` konnte es nicht |
| Die Daten liegen in einem anderen Docker | Das Docker starten, in dem die Installation entstanden ist, oder es mit `docker context use` wählen |
| Docker wurde gestartet und hat nicht geantwortet | Nachsehen, ob Docker Desktop etwas verlangt, etwa die Zustimmung zu seinen Bedingungen |
| Der Port ist belegt | Einen anderen `--port` angeben oder das andere Programm beenden |
| Dockers Speicherplatz ist voll | Mit `docker system prune` Platz schaffen oder Docker Desktops Datenträger vergrößern |
| Die Installation ist nicht gestartet | `kaeso logs` lesen, die Ursache beheben, `kaeso up` erneut ausführen |
| Ein Dienst fehlt, oder ein Update hat Container zurückgelassen | `kaeso up` ausführen. Der Befehl räumt diese Container auf, behält die Daten und startet, was fehlt |
| Ein Dienst ist gestört | Sein Protokoll mit `kaeso logs <Dienst>` lesen, die Ursache beheben, `kaeso restart <Dienst>` ausführen |

## Nächste Schritte

- [Befehle](reference.md#lokale-installationen): Schlagen Sie jede Option der Befehle für lokale Installationen nach.
- [Instanzliste und Anmeldungen](instance-list.md#lokale-installationen): Sehen Sie, wo die Dateien einer lokalen Installation liegen.
- [Kaeso CLI](index.md#bei-einer-instanz-anmelden): Melden Sie sich bei der Installation an, um sie im Terminal zu verwalten.
