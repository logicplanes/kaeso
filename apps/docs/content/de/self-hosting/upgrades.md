---
title: Upgrades
description: Ob Kaeso neue Releases selbst installiert oder auf Sie wartet, wann Sie von Hand aktualisieren und was während des Updates passiert.
order: 11
---

Halten Sie Ihre Installation auf dem neuesten Release. Mit dem [Updater](#der-updater), den das Installationsskript einschaltet, installieren sich neue Releases im [Update-Fenster](#das-update-fenster) selbst oder, wenn Sie [Updates von Hand wählen](#wie-updates-installiert-werden), erst wenn Sie auf **Jetzt aktualisieren** klicken. Von Hand aktualisieren Sie nur, wenn ein Release auf Sie wartet. Jedes Release gibt allen Teilen von Kaeso eine Versionsnummer und folgt Semantic Versioning, und seine `compose.yaml` legt jedes Image auf eine Version und einen Digest fest.

## Neue Releases

Das Gateway sucht alle 5 Minuten unter `update.kaeso.app` nach neuen Releases, nach einem Fehler 15 Minuten später. Bittet der Feed, länger zu warten, wartet es höchstens eine Stunde. Die Anfrage verrät nichts über Ihre Installation, nicht einmal ihre Version: Sie sagt nur `User-Agent: kaeso-gateway`. Eine unveränderte Liste kostet nur eine kurze Antwort `304`. Hat ein Instanz-Admin zugestimmt, folgt einmal am Tag auf eine Suche der anonyme [Nutzungsbericht](usage-report.md). Nach einer Suche fragt das Gateway auch nach [Ankündigungen von Kaeso](announcements.md), mit einer Anfrage, die ebenso wenig verrät, solange sie nicht ausgeschaltet sind.

Instanz-Admins sehen das Ergebnis unter **Einstellungen** › **Instanz** › **Updates**. Die Seite beginnt mit der laufenden Version, ob sie aktuell ist und wann das Gateway zuletzt gesucht hat. Ist ein Release erschienen, zeigt sie, was es bringt und wann es sich installiert, mit den Release-Notizen aller Releases seither. **Jetzt prüfen** sucht sofort, und **Jetzt aktualisieren** installiert das neueste Release, das der Updater übernehmen kann, in beiden Modi.

**Jetzt prüfen** und `instance/updates/check` der Platform API suchen sofort, auch wenn die Suche abgeschaltet ist oder der Feed das Gateway warten lässt. Den Feed fragen sie höchstens einmal pro Minute. Instanz-Admins erhalten zu jedem neuen Release eine E-Mail, die sagt, wann es sich installiert, sofern sie sie nicht abgeschaltet haben ([E-Mails wählen](../console/account.md#e-mails-wählen)). Die Markierung **Neu** neben **Updates** zeigt ein Release, das auf Sie wartet: bei Updates von Hand jedes neue Release, in beiden Modi eine neue Hauptversion. Banner zu Releases zeigt Kaeso nicht.

| Einstellung | Standard | Was sie bewirkt |
| --- | --- | --- |
| **Auch Vorabversionen** | Aus | Bietet auch Release Candidates an. Eine Installation, die eine Vorabversion ausführt, erhält das stabile Release angeboten, das darauf folgt. |
| **Wie Updates installiert werden** | **Automatisch** | **Von Hand** installiert nichts, bis ein Instanz-Admin auf **Jetzt aktualisieren** klickt ([Wie Updates installiert werden](#wie-updates-installiert-werden)). |
| **Update-Fenster** | **Jeden Tag** um 03:00 | Wann sich neue Releases selbst installieren, solange Updates automatisch installiert werden ([Das Update-Fenster](#das-update-fenster)). |

Auf einer neuen Installation beginnen **Auch Vorabversionen** und **Wie Updates installiert werden** mit `KAESO_UPDATES_CHANNEL` und `KAESO_UPDATES_MODE` ([Konfiguration](configuration.md#updates)). Danach ändern Instanz-Admins die Einstellungen auf der Seite, und das Audit-Log der Instanz hält jede Änderung fest. Nur `KAESO_UPDATES_CHECK` hält das Gateway von der Suche ab, für Installationen ohne Internetzugang.

Um Installationen mit Prometheus zu beobachten, hat `/metrics` die Metrik `kaeso_update_available` ([Metriken](monitoring.md#metriken)): 1 mit dem neueren Release als `version`, solange auf dem Kanal der Installation eines angeboten wird, 0 mit der laufenden Version, solange die Installation aktuell ist, und keine Reihe, solange `KAESO_UPDATES_CHECK` aus ist. Alarmieren Sie bei `kaeso_update_available == 1`. Nur das Gateway, das die Prüfung ausführt, aktualisiert sie danach; nutzen Sie bei mehreren Gateways daher `max()` über alle.

### Installationen ohne Internetzugang

Schalten Sie vor dem ersten Start die ausgehenden Abfragen des Gateways in der `compose.override.yaml` ab:

```yaml title="compose.override.yaml"
services:
  gateway:
    environment:
      KAESO_UPDATES_CHECK: "false"
      KAESO_KPMR_SYNC: "false"
```

Das Gateway verwendet dann die Modelldaten, die im Release enthalten sind, die Seite **Updates** zeigt die laufende Version, und Sie aktualisieren von Hand. Betreiben Sie einen Spiegel, der wie `update.kaeso.app` oder die Releases-API von GitHub antwortet, richten Sie stattdessen `KAESO_UPDATES_RELEASES_URL` darauf, und einen Spiegel des KPMR-Katalogs tragen Sie in `KAESO_KPMR_URL` ein ([KPMR](../kpmr/sync.md#ohne-internetzugang)).

## Der Updater

Der Updater ist ein optionaler Dienst in der `compose.yaml`, mit einem eigenen Proxy für den Docker-Socket. Er ist der einzige Teil von Kaeso, der mit Docker spricht, und installiert neue Releases, selbst oder mit **Jetzt aktualisieren**. Das Installationsskript schaltet ihn ein, eine Installation von Hand schaltet ihn in `.env` ein.

### Updater einschalten

Der Updater braucht Docker Engine 25 oder neuer. Das Installationsskript schaltet ihn ein, außer Sie geben `--no-updater` an, und behält diese Wahl bei späteren Aufrufen bei. Um ihn für eine Installation ohne Updater einzuschalten, führen Sie das Skript im Ordner der Installation erneut mit `--updater` aus:

```bash
curl -fsSL https://kaeso.app/install.sh | sh -s -- --updater
```

Um ihn auszuschalten, führen Sie das Skript stattdessen mit `--no-updater` aus. Es entfernt die Container des Updaters, und Kaeso wird dann nur noch [von Hand](#von-hand-aktualisieren) aktualisiert.

So schalten Sie ihn stattdessen von Hand ein:

1. Geben Sie im Ordner der Installation Gateway und Updater ein gemeinsames Token, schalten Sie das Profil `updater` ein und nennen Sie den Ordner der Installation:

```bash
echo "KAESO_UPDATER_TOKEN=$(openssl rand -hex 32)" >> .env
echo "COMPOSE_PROFILES=updater" >> .env
echo "KAESO_DIR=$PWD" >> .env
docker compose up -d --wait
```

2. Neue Releases installieren sich jetzt im [Update-Fenster](#das-update-fenster) selbst oder, bei Updates von Hand, mit **Jetzt aktualisieren**. **Einstellungen** › **Instanz** › **Updates** zeigt, wann sich das nächste Fenster öffnet.

Die Seite sagt, wenn der Updater nicht installiert ist, nicht antwortet oder für ein Release zu alt ist. Liegt der Docker-Socket nicht unter `/var/run/docker.sock`, etwa bei rootless Docker, setzen Sie `DOCKER_SOCKET` in der `.env`. Startet `docker-proxy` nicht und verlangt sein Log `KAESO_DIR`, ergänzen Sie es wie in Schritt 1.

Um das Token aus der `.env` herauszuhalten, legen Sie es in eine Datei und geben es beiden Diensten als [Compose-Secret](https://docs.docker.com/compose/how-tos/use-secrets/). Beide lesen `KAESO_UPDATER_TOKEN_FILE`:

```yaml title="compose.override.yaml"
services:
  gateway:
    environment:
      KAESO_UPDATER_TOKEN_FILE: /run/secrets/updater_token
    secrets: [updater_token]
  updater:
    environment:
      KAESO_UPDATER_TOKEN_FILE: /run/secrets/updater_token
    secrets: [updater_token]
secrets:
  updater_token:
    file: ./updater-token
```

### Welche Releases der Updater installiert

Der Updater installiert ein Release, im Update-Fenster oder mit **Jetzt aktualisieren**, wenn alles hier zutrifft. Sonst wartet das Release auf Sie: Die Konsole zeigt seine Release-Notizen und den Befehl des Installationsskripts, der darauf aktualisiert.

- Es ist keine neue Hauptversion. Eine Migration, die einen Schritt von Hand braucht, führt immer zu einer neuen Hauptversion, daher wartet eine Hauptversion, bis Sie ihre Release-Notizen gelesen haben.
- Kein Release auf dem Weg verlangt Schritte von Hand. Das tut ein Release, wenn es `docker-proxy`, `docker-filter` oder deren Netzwerk ändert oder wenn die Maintainer es so kennzeichnen.
- Es bringt `release.json` mit, das signierte Manifest, das der Updater liest.
- Der Updater ist neu genug dafür. Ist er es nicht, aktualisiert ihn der Befehl des Installationsskripts einmal.

> [!NOTE]
> Installationen von vor {{version}}, deren Konsole nach dem Installationsskript fragt, haben einen Updater, der für neuere Releases zu alt ist. Führen Sie das Installationsskript einmal im Ordner der Installation aus; danach installiert der Updater neue Releases wieder:

```bash
curl -fsSL https://kaeso.app/install.sh | sh -s -- --update --version {{version}}
```

Die meisten Releases ändern in der `compose.yaml` nur die Image-Versionen. Ein Release, das mehr ändert, etwa eine neue Einstellung oder einen neuen Dienst, wird genauso eingespielt, wenn zwei weitere Dinge zutreffen:

- Die `compose.yaml` der Installation ist die des laufenden Release. Halten Sie Ihre Änderungen in der `compose.override.yaml`.
- Jedes Image in der `compose.override.yaml` ist per Digest festgelegt, etwa `postgres:18.6-alpine@sha256:…`.

### Wie Updates installiert werden

Unter **Einstellungen** › **Instanz** › **Updates** wählt **Wie Updates installiert werden** einen von zwei Modi:

- **Automatisch**, die Voreinstellung: Neue Releases installieren sich im [Update-Fenster](#das-update-fenster) selbst.
- **Von Hand**: Nichts wird installiert, bis ein Instanz-Admin auf **Jetzt aktualisieren** klickt. Die Markierung **Neu** neben **Updates** zeigt jedes neue Release, und die E-Mail dazu sagt, dass Sie es über die Update-Seite installieren.

**Jetzt aktualisieren** funktioniert in beiden Modi. Es bittet um Bestätigung; liegt Ihre letzte Anmeldung länger zurück, bittet Kaeso Sie zuerst, sich erneut anzumelden. Danach begleitet die Seite jeden Schritt, [bis Kaeso wieder läuft](#so-läuft-ein-update-ab).

**Automatisch** zu wählen und bei **Automatisch** **Auch Vorabversionen**, das Update-Fenster oder die Zeitzone der Installation zu ändern, verlangt `instance.updates.apply` und eine Anmeldung innerhalb der letzten 15 Minuten. **Von Hand** zu wählen und die Einstellungen zu ändern, solange Updates von Hand installiert werden, verlangt nur `instance.updates.manage` ([Rechte](../concepts/rights.md)). Auf einer neuen Installation beginnt der Modus mit `KAESO_UPDATES_MODE`.

### Das Update-Fenster

Solange Updates automatisch installiert werden, installieren sich neue Releases im Update-Fenster: **Jeden Tag** oder an einem Tag der Woche, zu einer Stunde; zu Beginn **Jeden Tag** um 03:00. Ändern Sie es unter **Einstellungen** › **Instanz** › **Updates** mit einer Anmeldung innerhalb der letzten 15 Minuten. Die Stunde gilt in der Zeitzone der Installation, die Sie unter **Allgemein** festlegen, Sommerzeit eingeschlossen. Das Fenster bleibt eine Stunde offen, und solange ein Release darauf wartet, sagt die Seite, wann es sich installiert.

Im Fenster sucht das Gateway nach Releases, wenn es das in der letzten Stunde nicht getan hat. Dann aktualisiert es auf das neueste Release, das der Updater installiert. Eine neue Hauptversion oder ein Release mit Schritten von Hand wartet auf Sie. Das gilt auch für ein Release, dessen letztes Update mit **Zurückgesetzt**, **Zurücksetzen fehlgeschlagen** oder **Prüfung nötig** endete: Das Fenster überspringt es und installiert das nächste Release.

Bis ein Update startet, versucht es das Gateway jede Minute erneut, solange das Fenster offen ist. Eine Release-Liste, die sich nicht abrufen lässt, oder ein Updater, der noch nicht bereit ist, verzögert das Update also nur. Ein Fenster, das ohne Update schließt, verstreicht, ebenso eines, in dem das Gateway nicht läuft, und das nächste zählt. Verlauf und Audit-Log halten jedes automatische Update ohne Person fest.

Um ein Release außerhalb des Fensters zu installieren, etwa ein übersprungenes, nachdem Sie die Ursache gefunden haben, klicken Sie auf **Jetzt aktualisieren** oder rufen aus einem Skript `POST /platform/v1/instance/updates/apply` der Platform API auf. Das verlangt `instance.updates.apply` und eine kürzliche Anmeldung ([Rechte](../concepts/rights.md)) und nimmt das neueste Release, das der Updater installiert.

### So läuft ein Update ab

Ein Update dauert etwa eine Minute, und bis zu 10 Minuten länger, wenn das alte Gateway noch offene Anfragen zu Ende bringt. **Einstellungen** › **Instanz** › **Updates** begleitet jeden Schritt, solange es läuft, auch wenn Sie die Seite verlassen haben und zurückkommen:

1. **Signaturen des Release prüfen.** Der Updater prüft, dass das Release und jedes Image vom Release-Workflow von Kaeso gebaut wurden. Scheitert eine Prüfung, wird nichts eingespielt, und Kaeso läuft weiter. GitHub beantwortet 60 Anfragen pro Stunde von einer Adresse, und die Prüfung braucht etwa fünf. Haben andere Programme hinter derselben Adresse sie aufgebraucht, endet das Update mit **Nicht eingespielt** und sagt, wann GitHub wieder antwortet; aktualisieren Sie danach. Ein automatisches Update versucht es in seinem nächsten Fenster erneut.
2. **Images herunterladen.** Er lädt die neuen Images von Gateway, Konsole und Updater. Ändert das Release die `compose.yaml`, schreibt er die neue Datei, behält die alte und lässt Docker Compose die übrigen Images des Release laden. Vorher prüft er, ob das neue Gateway die Einstellungen der Installation annimmt, in der `.env`, der `compose.override.yaml` und der Datei, die `KAESO_CONFIG` nennt. Würde das neue Gateway eine Einstellung beim Start ablehnen, oder kann der Updater diese Datei nicht aus dem Ordner der Installation lesen, hält das Update hier mit dem Grund an, legt die alte `compose.yaml` zurück und endet mit **Nicht eingespielt**.
3. **Auf die neue Version umstellen.** Er ersetzt erst die Konsole, dann das Gateway durch Container aus den neuen Images, mit denselben Einstellungen. Ändert das Release die `compose.yaml`, stoppt stattdessen Docker Compose beide und startet dann jeden Dienst der neuen Datei, Caddy zuletzt. Bis dahin antwortet Caddy an ihrer Stelle ([Während Kaeso aktualisiert wird](#während-kaeso-aktualisiert-wird)).
4. **Datenbank migrieren.** Das neue Gateway migriert beim Start die Datenbanken. Der Updater gibt ihm bis zu 10 Minuten, um gesund zu werden.
5. **Wieder erreichbar.** Der Updater schreibt die neuen Versionen in die `compose.yaml`, sodass ein späteres `docker compose up -d --wait` dieselben Images startet.

Bei den meisten Updates laufen Anfragen die ganze Zeit weiter. Das neue Gateway startet neben dem alten. Sobald es gesund ist, nimmt das alte keine neuen Anfragen mehr an und bringt die offenen zu Ende, auch Streams und Realtime-Sitzungen, bis zu 10 Minuten lang; die Seite sagt das so lange. Startet das neue Gateway nicht, hat das alte nie angehalten. Nur die Konsole ist einige Sekunden nicht erreichbar.

Zuerst stoppt das alte Gateway, wenn das Release die `compose.yaml` ändert oder die Datenbanken in eine Form migriert, mit der Ihre Version nicht arbeiten kann, und wenn das Gateway einen Port auf dem Server veröffentlicht oder eine feste Adresse hat. Jedes Release wird neben den drei vorherigen erprobt; ein Update von einer älteren Version, das die Datenbanken migriert, stoppt das alte Gateway deshalb auch. Seine offenen Anfragen haben 30 Sekunden, und Caddy antwortet, bis das neue läuft.

Ist das Update gelungen, ersetzt der Updater sich selbst und jeden weiteren Dienst, der ein Image von Kaeso nutzt. Caddy zu ersetzen schließt für einige Sekunden die Ports von Kaeso und bricht offene Streams ab. Deshalb lässt der Updater ihn weiterlaufen, wenn das Release weder einen anderen Caddy enthält noch die `compose.yaml` ändert. Caddy läuft dann mit dem Image des früheren Releases weiter, bis zum nächsten `docker compose up -d --wait` oder `kaeso up` oder bis ein Release ihn ändert. Der neue Updater meldet, wie das Update ausgegangen ist. Es läuft immer nur ein Update, und das Audit-Log der Instanz hält jedes fest.

[Updates](../development/architecture/updates.md) erklärt, wie der Updater ein Release prüft und Container umstellt.

### Docker Compose von Hand während eines Updates

Führen Sie im Ordner der Installation kein `docker compose up` aus, während ein Update läuft. Docker Compose weiß nichts vom Update und macht Teile davon rückgängig. Um Kaeso zu starten, führen Sie das Installationsskript erneut aus oder bei einer [lokalen Installation](../cli/local.md) `kaeso up`: Beide warten auf den Updater.

Ist es doch passiert, stellt der Updater seine neuen Container bis zu dreimal wieder her, und das Update geht weiter. Docker entfernt das neue Gateway womöglich erst mehr als eine Minute später, wenn das Update schon beendet ist. Darauf achtet der Updater gut zwei Minuten lang und startet es erneut; bis es läuft, antwortet Kaeso nicht. Halten Sie Kaeso in dieser Zeit an, bleibt es angehalten; ein Container, den Sie von Hand entfernen oder mit `docker kill` beenden, kommt aber zurück. Läuft Kaeso danach nicht vollständig, führen Sie das Installationsskript erneut aus oder `kaeso up`. Beide räumen die zurückgelassenen Container auf und starten, was fehlt. Hat das neue Release die Datenbanken schon umgestellt, machen sie mit diesem Release weiter. Die Daten bleiben.

### Ergebnisse

Jedes Update endet mit einem von fünf Ergebnissen, je nachdem, wo es aufhört:

```mermaid
flowchart TD
  accTitle: Wie ein Update endet
  accDescr: Der Updater prüft die Signaturen und lädt die Images herunter. Scheitert das, endet das Update mit Nicht eingespielt, und nichts ändert sich. Dann stellt er die Container um, und das neue Gateway migriert die Datenbanken. Ist es wieder erreichbar, endet das Update mit Aktualisiert. Scheitert es, startet der Updater die vorherige Version wieder und endet mit Zurückgesetzt, oder mit Zurücksetzen fehlgeschlagen, wenn diese nicht startet. Kann das neue Gateway die Datenbanken schon migriert haben, endet das Update stattdessen mit Prüfung nötig.
  before[Signaturen prüfen,<br>dann herunterladen]
  after[Container umstellen, migrieren,<br>wieder erreichbar]
  before --> after --> updated[Aktualisiert]:::accent
  before -. scheitert, nichts geändert .-> notinstalled([Nicht eingespielt])
  after -. scheitert .-> migrated[Kann das neue Gateway die<br>Datenbanken migriert haben?]
  migrated -. ja .-> attention([Prüfung nötig])
  migrated -. nein .-> restore[Vorherige Version<br>wieder starten]
  restore --> rolled([Zurückgesetzt])
  restore -. scheitert .-> rfailed([Zurücksetzen<br>fehlgeschlagen])
```

Der Verlauf der Seite zeigt, wie jedes Update ausgegangen ist:

| Ergebnis | Bedeutung |
| --- | --- |
| **Aktualisiert** | Die neue Version läuft. Meldet das Ergebnis, dass der Updater die `compose.yaml` nicht schreiben konnte, laden Sie die `compose.yaml` des neuen Releases darüber, wie unter [von Hand aktualisieren](#von-hand-aktualisieren). |
| **Nicht eingespielt** | Nichts hat sich geändert. |
| **Zurückgesetzt** | Die neue Version startete nicht, und die vorherige läuft wieder. |
| **Zurücksetzen fehlgeschlagen** | Die neue Version startete nicht, die vorherige auch nicht. |
| **Prüfung nötig** | Jemand muss nachsehen. Die Details sagen, was passiert ist und was zu tun ist. |

Der Updater setzt selbst zurück, wann immer das sicher geht, und legt die vorherige `compose.yaml` zurück, wenn das Release sie geändert hat. Zurücksetzen geht nicht, wenn das neue Gateway scheitert, nachdem es die Datenbanken womöglich migriert hat, denn das vorherige Gateway kann nicht mit ihnen starten. Dann endet das Update mit **Prüfung nötig**, und das neue Gateway und die neue Konsole bleiben. Die vorherigen bleiben angehalten als `kaeso-gateway-1-previous` und `kaeso-console-1-previous`; liefen beide Gateways nebeneinander, hält der Updater das neue an, und das vorherige antwortet unter diesem Namen weiter, bis es neu startet, oder, bei einem Release, das die `compose.yaml` geändert hat, bleibt die neue Datei. Wählen Sie einen Weg:

- Finden Sie mit `docker compose logs gateway` heraus, warum das neue Gateway nicht startet, beheben Sie es und laden Sie die `compose.yaml` des neuen Releases, wie unter [von Hand aktualisieren](#von-hand-aktualisieren).
- Oder stellen Sie das Backup wieder her und führen Sie die alte Version aus, wie unter [Downgrade](#downgrade) beschrieben.

Entfernen Sie danach jeden `…-previous`-Container mit `docker rm`, oder führen Sie das Installationsskript erneut aus: Es räumt die Container auf, die ein Update zurückgelassen hat, und startet, was fehlt, und zwar mit dem neuen Release, wenn es die Datenbanken bereits umgestellt hat. Solange einer existiert, startet der Updater kein weiteres Update.

### Was der Updater darf

Der Updater kann Container anlegen und braucht dafür Docker, was root auf dem Server nahekommt. Zwei Dienste stehen zwischen ihm und dem Docker-Socket. `docker-proxy` prüft bei jedem Aufruf Methode und Pfad und woher Bind-Mounts kommen. `docker-filter`, der als einziger den Socket einbindet, prüft, was jeder Aufruf verlangt. Wer `docker-filter` kontrolliert, kontrolliert den Server. Der Updater ist so gebaut, dass seine eigene Befugnis möglichst begrenzt bleibt:

- Er antwortet nur dem Gateway, in einem internen Netzwerk und nur mit dem gemeinsamen Token. Das Gateway übergibt ihm eine Versionsnummer und sonst nichts.
- Er erreicht Docker nur über `docker-proxy`, der nur die Aufrufe durchlässt, die ein Update und Docker Compose brauchen. Bind-Mounts erlaubt er nur aus `KAESO_DIR`, dem Ordner der Installation; ändern Sie `KAESO_DIR` also, wenn Sie den Ordner verschieben.
- Hinter dem Proxy lehnt `docker-filter` einen Container ab, der privilegiert ist, eine Capability über Dockers Standardsatz hinaus hinzufügt, ein Gerät einbindet oder einen Namespace mit dem Host teilt. Ebenso lehnt er einen beschreibbaren Mount aus dem Ordner der Installation außer der `compose.yaml` ab, einen Pull, der nicht per Digest festgelegt ist, und eine Kopie in einen laufenden Container. Er startet einen Container oder kopiert Dateien hinein nur, wenn er diesen Container selbst hätte anlegen können. Ein neuer Container tritt nur den Netzwerken der Installation bei, oder einem von Ihnen von Hand angelegten Netzwerk neben den Containern der Installation dort und unter ihren Namen, und bindet nur ihre eigenen benannten Volumes ein, nie eines mit Treiberoptionen oder das mit dem Socket des Filters. Er inspiziert, startet, stoppt und entfernt nur die Container der Installation, nie die eines anderen Stacks. Auf einem Host, dessen Docker standardmäßig eine andere Runtime als runc oder crun nutzt, aktualisieren Sie mit dem Installer. Diese Grenzen gelten auch dann, wenn der Updater oder sein Runner sie nicht einhält.
- Bei einem Release, das nur Images ändert, ersetzt er nur die Gateway- und Konsolen-Container seines eigenen Compose-Projekts, mit Images, die er geprüft hat. Er legt keinen Container an, dessen Rechte, Capabilities, Geräte, Namespaces, Netzwerk, Mounts, Ports, Namensauflösung, Gruppen oder Limits von denen des ersetzten abweichen.
- Bei einem Release, das die `compose.yaml` ändert, führt er Docker Compose in einem kurzlebigen Container aus dem geprüften Updater-Image des Release aus. Dieser Container läuft als root mit einer einzigen Capability, dem Übergehen von Dateirechten, die das Lesen von `.env` und `compose.override.yaml` braucht. Er hat ein schreibgeschütztes Dateisystem, den Ordner der Installation schreibgeschützt eingebunden und erreicht nichts außer `docker-proxy`. Docker Compose tut dann, was `docker compose up -d --wait` täte: Es legt die Dienste der Installation an, legt sie neu an und entfernt sie, legt ihre Netzwerke und Volumes an und kopiert Konfigurationsdateien in Container.
- Er schreibt nur eine `compose.yaml`, deren Hash die signierte `release.json` des Release nennt, und nur über eine Datei, die die des laufenden Release ist oder nur in den Image-Versionen von ihr abweicht.
- Außer wenn alte und neue Gateways nebeneinander laufen können, stoppen alle, bevor ein neues startet, auch bei [mehreren Gateways](scaling.md), damit kein altes Gateway gegen eine Datenbank läuft, die das neue gerade migriert.
- Er ersetzt sich selbst nur nach einem gelungenen Update und legt `docker-proxy` und `docker-filter` nie neu an: Ein Release, das sie ändert, verlangt Schritte von Hand. Bis dahin behält `docker-filter` die Version, die der Installer gestartet hat.

Der Updater kann die Einstellungen der Container der Installation lesen, auch die Datenbankpasswörter in ihrer Umgebung, aber nicht die eines anderen Stacks. Ein Release, das die `compose.yaml` ändert, kann jeden Teil der Konfiguration der Installation innerhalb der Grenzen von `docker-filter` festlegen. Dem vertrauen Sie, wenn Sie einem vom Release-Workflow von Kaeso signierten Release vertrauen. Ein eigener Dienst in `compose.override.yaml` bleibt in denselben Grenzen, wenn der Updater ihn anwendet; aktualisieren Sie eine Installation, deren Dienste mehr brauchen, mit dem Installer. Ohne das Profil `updater` hat nichts in Kaeso Zugriff auf Docker.

## Von Hand aktualisieren

Aktualisieren Sie von Hand für eine neue Hauptversion, ein Release mit Schritten von Hand oder eine Installation ohne Updater. Auf Kubernetes aktualisiert das Helm-Chart stattdessen mit `helm upgrade` ([Kubernetes](platforms/kubernetes.md#upgrade)).

1. Lesen Sie die Release-Notizen auf Schritte, die etwas von Ihnen verlangen. Sie stehen auf der [Release-Seite](https://github.com/logicplanes/kaeso/releases) und unter **Einstellungen** › **Instanz** › **Updates**. Mit einem eigenen Reverse Proxy prüfen Sie, dass er jeden Pfad des Gateways weiterleitet, wie [Eigenen Reverse Proxy verwenden](domains-and-tls.md#eigenen-reverse-proxy-verwenden) sie auflistet; ein Release, das einen Pfad hinzufügt, etwa `/v1beta/` und `/v2/`, nennt ihn in seinen Notizen.
2. [Sichern](backups.md) Sie PostgreSQL, und ClickHouse, solange es Anfrageprotokolle speichert, damit Sie bei Bedarf [zurückgehen](#downgrade) können.
3. Führen Sie im Ordner der Installation das Installationsskript mit `--update` und dem Release aus, auf das Sie aktualisieren. Es lädt `compose.yaml` und `release.json` dieses Releases und ersetzt die `compose.yaml` der Installation nur, wenn ihr Hash dem entspricht, den `release.json` nennt. Es behält die alte Datei als `compose.yaml.previous`, geht nie auf ein älteres Release zurück und lädt und startet dann die Images. Ohne `--version` installiert es das neueste stabile Release. Installiert der Updater gerade ein Release, wartet das Skript, bis er fertig ist, und während das Skript arbeitet, steht der Updater still.

```bash
curl -fsSL https://kaeso.app/install.sh | sh -s -- --update --version {{version}}
```

4. Um zusätzlich die Signatur des Release-Workflows von Kaeso selbst zu prüfen, nutzen Sie statt des Installationsskripts diese Befehle. Setzen Sie `version` auf das Release, auf das Sie aktualisieren, und laden, prüfen und starten Sie es dann. Die Befehle laden `compose.yaml` und `release.json` in einen temporären Ordner und prüfen sie, mit der angemeldeten [GitHub CLI](https://cli.github.com) und `jq`:
   - die Signatur des Release-Workflows von Kaeso auf `release.json`;
   - den Hash der `compose.yaml`, den `release.json` nennt, und damit den Digest jedes Kaeso-Images;
   - die Version, die `release.json` nennt.

   Erst dann verschieben sie beide Dateien in den Ordner der Installation, laden die Images, halten den Updater an und starten alles. Anders als das Installationsskript warten sie nicht auf den Updater; prüfen Sie daher vorher unter **Einstellungen** › **Instanz** › **Updates**, dass kein Update läuft. `.env`, `master-keys` und `compose.override.yaml` bleiben, wie sie sind.

```bash
version={{version}}
(
  set -euo pipefail
  dir="$(mktemp -d)"
  url="https://github.com/logicplanes/kaeso/releases/download/v$version"
  curl -fsSL -o "$dir/compose.yaml" "$url/compose.yaml"
  curl -fsSL -o "$dir/release.json" "$url/release.json"
  gh attestation verify "$dir/release.json" --repo logicplanes/kaeso \
    --signer-workflow logicplanes/kaeso/.github/workflows/release.yml \
    --source-ref refs/heads/prod
  sum="$(jq -r .compose.sha256 "$dir/release.json")"
  echo "$sum  $dir/compose.yaml" | sha256sum -c -
  jq -e --arg version "$version" '.version == $version' "$dir/release.json"
  mv "$dir/compose.yaml" "$dir/release.json" .
  rmdir "$dir"
  docker compose pull
  docker compose --profile updater stop updater
  docker compose up -d --wait
)
```

Die Befehle halten beim ersten an, der scheitert, und lassen die Installation, wie sie war. Docker prüft jedes geladene Image gegen den Digest in der `compose.yaml`. Der letzte Befehl kehrt zurück, sobald das neue Gateway und die neue Konsole gesund sind, und scheitert, wenn eines von beiden es nicht ist.

Mit der `compose.yaml` eines älteren Releases kann der letzte Befehl mit `dependency docker-proxy failed to start` enden, wenn währenddessen eine Anfrage länger als eine halbe Minute lief. Kaeso selbst läuft dann mit dem neuen Release, nur der Updater ist nicht gestartet. Führen Sie `docker compose up -d --wait` noch einmal aus.

Das Gateway migriert die Datenbanken beim Start. Migrationen laufen nur vorwärts und der Reihe nach, sodass Sie Versionen überspringen können.

Wenn der Updater ein Release nicht installieren kann, zeigt die Konsole den Befehl des Installationsskripts mit der genauen Version.

## Während Kaeso aktualisiert wird

Während der Updater die Version umstellt oder wann immer Gateway oder Konsole nicht antworten, antwortet Caddy an ihrer Stelle:

| Anfrage | Antwort |
| --- | --- |
| Eine Konsolenseite | 503 mit einer Seite in der Sprache des Browsers, die sagt, was gerade passiert, alle 5 Sekunden prüft und zurückkehrt, sobald Kaeso wieder da ist |
| `/platform/v1/*`, `/mcp`, `/mcp/*`, `/oauth/*`, `/ingest/*` und `/.well-known/oauth-*` | 503 mit dem Fehler der Platform API, Typ `unavailable` |
| `/v1/messages` und andere `/v1/*` mit einem `anthropic-version`-Header, außer `/v1/chat/completions`, `/v1/responses`, `/v1/responses/*`, `/v1/embeddings`, `/v1/decisions` und `/v1/systemone` | 529 mit Anthropics `overloaded_error` |
| `/v1beta` und `/v1beta/*`, die Methoden von Gemini unter `/v1/models/*`, und `/v1/models`, `/v1/models/*` und `/v1/decisions` mit einem Header `x-goog-api-key` oder einem Query-Parameter `key` und ohne Header `Authorization` | 503 mit Geminis Fehler `UNAVAILABLE` |
| `/v1/systemone` | 529 mit `detail` von System One |
| `/v2` und `/v2/*` sowie andere Anfragen mit einem `xi-api-key`-Header | 503 mit ElevenLabs' Fehler `service_unavailable` |
| Andere `/v1/*` | 503 mit OpenAIs `service_unavailable_error` |

Jede Antwort trägt `Retry-After: 30`, das die SDKs von OpenAI und Anthropic bei Wiederholungen beachten.

## Downgrade

Migrationen lassen sich nicht rückgängig machen. Ein Gateway startet nicht mit einer PostgreSQL-Datenbank, die ein neueres Release migriert hat, und sagt das. Mit einer ClickHouse-Datenbank, die ein neueres Release migriert hat, startet es, schreibt aber keine Anfrageprotokolle und protokolliert `ClickHouse migrations failed; request logs are not written`.

So gehen Sie zu einem älteren Release zurück:

1. Stellen Sie das PostgreSQL-Backup von vor dem Upgrade in einer leeren Datenbank wieder her, wie unter [PostgreSQL wiederherstellen](backups.md#postgresql-wiederherstellen), und lassen Sie das Gateway angehalten. Alles seit diesem Backup ist verloren ([was eine Wiederherstellung ändert](backups.md#was-eine-wiederherstellung-ändert)).
2. Hat das neuere Release ClickHouse migriert, [setzen Sie auch ClickHouse zurück](backups.md#clickhouse-zurücksetzen).
3. Laden Sie die `compose.yaml` des älteren Releases und starten Sie sie mit `docker compose up -d --wait`.
4. [Wählen Sie **Von Hand**](#wie-updates-installiert-werden), sobald das ältere Release läuft. Mit automatischen Updates, die nach der Wiederherstellung wieder eingeschaltet sein können, installiert das nächste Update-Fenster das neueste Release.

Liegt keine Migration zwischen den beiden Releases, genügen die Schritte 3 und 4. Finden das Installationsskript und `kaeso up` eine ältere `compose.yaml` neben einem neueren Gateway, fragen sie die Datenbanken. Sie starten das ältere Release, wenn die Daten noch dazu passen, und machen sonst mit dem neueren weiter.

Einstellungen, die das ältere Release nicht kennt, müssen vorher weg, denn mit einer unbekannten in seiner [Konfigurationsdatei](configuration.md#wie-das-gateway-einstellungen-liest) startet es nicht. Von 0.11.2 zu 0.11.1 entfernen Sie dort `idle_timeout` und in der Konsole jeden **Preis für gecachte Audioeingabe**, den ein Projekt gesetzt hat: Mit einem solchen Preis kann 0.11.1 die Modelle dieses Projekts nicht laden.

Releases nach 0.11.2 lassen ein Feld, das ein neueres gespeichert hat und sie nicht kennen, weg und behalten es, wenn jemand den Rest ändert; nach dem nächsten Upgrade gilt es wieder. Ein Alias, dessen Route eine Regel oder einen Schritt hat, den sie nicht kennen, lehnt bis dahin Anfragen ab, auch wenn er wie ein Modell heißt, und die Modelle, die er nutzt, lassen sich nicht entfernen. Releases nach 0.11.4 führen ihn in der Konsole mit **Braucht ein neueres Kaeso** auf; dort können Sie ihn löschen. Auch ein Projekt, dessen Guardrail einen Detektor hat, den sie nicht kennen, lehnt Anfragen ab, denn beides lässt sich nicht zum Teil anwenden. Ein bereitgestellter Schlüssel, der mehr verlangt, als sie kennen, lässt sich nicht abholen, und eine Eval mit einem solchen Scorer wartet.

## Upgrade auf 0.9.0

Mit eingeschaltetem Updater installieren Sie dieses Release einmal von Hand. Es fügt `docker-filter` hinzu, den der Updater nie neu anlegt ([was der Updater darf](#was-der-updater-darf)). Der Updater wartet daher, und die Konsole zeigt den Befehl des Installers. Führen Sie ihn im Ordner der Installation aus:

```bash
curl -fsSL https://kaeso.app/install.sh | sh -s -- --update --version 0.9.0
```

Um direkt auf ein neueres Release zu gehen, nennen Sie stattdessen dieses. Lesen Sie dann, was sich in jedem Release dazwischen geändert hat, auf dieser Seite und in den Release Notes.

- **Was sich ändert.** `docker-filter` bindet den Socket von Docker an Stelle von `docker-proxy` ein, der Docker jetzt nur noch über ihn erreicht. Er lehnt ab, was kein Dienst von Kaeso braucht: privilegierte Container, Capabilities über die Standardmenge von Docker hinaus, Geräte und Namespaces des Hosts, beschreibbare Mounts aus dem Ordner der Installation außer `compose.yaml`, Pulls ohne festen Digest, neue Netzwerke über einem anderen Adressbereich als `EDGE_SUBNET` und jeden Aufruf auf Container eines anderen Stacks.
- **Capabilities.** `caddy-init`, `updater-init` und der Compose-Runner bekommen `DAC_OVERRIDE` an Stelle von `DAC_READ_SEARCH`, mit dem sich Dateien des Hosts über ein Handle öffnen lassen.
- **Eigene Dienste.** Einen Dienst in `compose.override.yaml`, der mehr braucht, als diese Grenzen erlauben, kann der Updater nicht mehr einspielen. Aktualisieren Sie eine solche Installation mit dem Installer. Der Updater hält Kaeso in einem von Ihnen von Hand angelegten Netzwerk, etwa einem, das es mit Ihrem Proxy teilt, tritt aber keinem bei, in dem noch kein Dienst von Kaeso ist: Führen Sie `docker compose up -d --wait` einmal selbst aus, nachdem Sie eines hinzugefügt haben.
- **Ohne Updater** ändert sich nichts: Aktualisieren Sie wie immer ([von Hand aktualisieren](#von-hand-aktualisieren)).

## Upgrade auf 0.8.0

Die früheren Namen der MCP-Tools funktionieren ab dieser Version nicht mehr. Aktualisieren Sie Skripte und Freigabelisten Ihrer Clients wie `permissions.allow` in Claude Code mit den aktuellen Namen aus der [Tool-Liste](../api/mcp.md#tools). Ersetzen Sie zum Beispiel `get_orgs_org_projects_project_logs` durch `get_project_logs`.

### Updates automatisch oder von Hand

Instanz-Admins wählen wieder, wie sich neue Releases installieren, unter **Einstellungen** › **Instanz** › **Updates** › **Wie Updates installiert werden** ([Wie Updates installiert werden](#wie-updates-installiert-werden)):

- **Automatisch** bleibt die Voreinstellung; für eine Installation, die sich in ihrem Fenster aktualisiert, ändert sich nichts.
- **Von Hand** kommt zurück: Nichts wird installiert, bis ein Instanz-Admin auf **Jetzt aktualisieren** klickt, das das Release, seine Notizen und eine Bestätigung zeigt. **Jetzt prüfen** sucht sofort nach Releases.
- **Installationen, die Updates früher von Hand installierten,** wurden auf automatische Updates umgestellt, als Kaeso die Wahl nicht mehr anbot, und bleiben automatisch. Soll eine solche Installation wieder auf Sie warten, wählen Sie nach dem Upgrade **Von Hand**.
- **Die Einstellungen.** `KAESO_UPDATES_MODE` und `updates.mode` nehmen wieder `automatic` oder `manual`, ohne Warnung, und legen fest, wie eine neue Installation Updates erhält; Standard ist `automatic`. Die Releases 0.7.8 bis 0.8.0 übergingen jeden Wert; jetzt hält jeder andere Wert das Gateway beim Start an, und über den Updater endet das Update mit **Nicht eingespielt**, also prüfen Sie den Wert vor dem Upgrade.
- **Die Platform API.** `PATCH /platform/v1/instance/updates/settings` nimmt wieder `mode: manual`, und `GET /platform/v1/instance/updates` nennt den Modus. `next_auto_update_at` ist `null`, solange Updates von Hand installiert werden.
- **Rechte.** Automatische Updates zu wählen und den Release-Kanal, das Update-Fenster oder die Zeitzone zu ändern, solange Updates automatisch installiert werden, verlangt `instance.updates.apply` und eine kürzliche Anmeldung. Updates von Hand zu wählen und die Einstellungen zu ändern, solange Updates von Hand installiert werden, verlangt nur `instance.updates.manage`.

## Der Befehl des Gateways heißt `kaeso-instance`

Der Befehl des Gateways in seinem Image heißt `kaeso-instance` und liegt unter `/usr/local/bin/kaeso-instance`. Befehle, die Sie in seinem Container ausführen, beginnen damit:

```bash
docker compose exec gateway kaeso-instance setup-link
```

Es ist der einzige Name. Die früheren Namen `kaeso-gateway` und `kaeso` gibt es im Image nicht mehr, und nichts reagiert auf sie. Das Image selbst behält seinen Namen `ghcr.io/logicplanes/kaeso-gateway`, ebenso der Dienst `gateway`, sein Container und sein Kubernetes-Deployment.

- **Nichts zu ändern** für Kaesos `compose.yaml`, das Helm-Chart, die Plattformvorlagen und den Updater, auch wenn ein Update zum vorherigen Release zurückkehrt. Sie starten den Befehl des Images.
- **Eigene Skripte**, Cronjobs und Runbooks, die `kaeso-gateway` oder `kaeso` im Container des Gateways ausführen, funktionieren nicht mehr. Stellen Sie sie beim Upgrade auf `kaeso-instance` um.
- **Ein eigener Health-Check oder Entrypoint**, der `/usr/local/bin/kaeso-gateway` oder `/usr/local/bin/kaeso` nennt, etwa in einer `compose.override.yaml` oder einer Task-Definition, schlägt mit dem neuen Image fehl. Ändern Sie ihn im selben Schritt wie das Upgrade auf `/usr/local/bin/kaeso-instance`, oder entfernen Sie ihn, dann gilt der des Images.
- **Ein Befehl ist umgezogen.** `instance admin-sso` heißt jetzt `kaeso-instance sso instance-admins`.
- **Ein älteres Release** hat `kaeso-gateway` oder nur `kaeso`. Verwenden Sie diesen Namen in den Befehlen dieser Seiten.

## Upgrade auf 0.7.5

> [!IMPORTANT]
> **Bevor Sie aktualisieren**, prüfen Sie vier Dinge: Ein Gateway, das Sie ohne Kaesos Compose-Paket oder Helm-Chart betreiben, braucht einen Ordner für seinen Nutzungs-Spool, ein eigener Reverse Proxy muss WebSocket-Upgrades durchlassen und `/platform/` ungepuffert streamen, Budgets einer Instanz außerhalb von UTC wechseln in deren Zeitzone, und erlaubte Netzwerke gelten jetzt auch für Agenten und Anmeldungen am MCP-Portal, sodass Claude im Web dort nicht mehr funktioniert, wo eine Liste seine Adressen nicht enthält.

Was sich für die Installation ändert:

- **Nutzungs-Spool.** Jedes Gateway protokolliert die Nutzung, die es noch nicht nach PostgreSQL geschrieben hat, in `/var/lib/kaeso/spool`, sodass Nutzung, die PostgreSQL nicht annimmt, während ein Gateway anhält, und die Nutzung eines Gateways, das abgebrochen wird oder dem der Speicher ausgeht, dort wartet, und das nächste Gateway zählt sie einmal ([Nutzungs-Spool](configuration.md#nutzungs-spool)). Bei einem Abbruch kann die Nutzung verloren gehen, die noch auf die Synchronisierung des Journals wartet. Mit der Einstellung `off` ist die gesamte Nutzung seit dem letzten erfolgreichen Schreiben nach PostgreSQL gefährdet. Das Compose-Paket, Coolify, Dokploy und CapRover legen ihn auf das neue Volume `kaeso_gateway_spool`, das Helm-Chart in einen eigenen Ordner des Pods, und die übrigen Plattform-Vorlagen schalten ihn mit `off` ab. Ein Gateway, das Sie anders betreiben, schreibt den Spool in seinen Container, den ein neuer Container nicht behält: Hängen Sie dort ein Volume ein, oder setzen Sie `KAESO_USAGE_SPOOL_DIR` auf `off`.
- **Ihr eigener Reverse Proxy.** OpenAIs Realtime API unter `/v1/realtime` ist ein WebSocket, und das Anfrageprotokoll zeigt laufende Anfragen aus einem Event-Stream unter `/platform/`. Lassen Sie WebSocket-Upgrades auf `/v1/` durch, und schalten Sie die Pufferung von Antworten für jeden Pfad ab, den Sie an das Gateway leiten ([eigenen Reverse Proxy verwenden](domains-and-tls.md#eigenen-reverse-proxy-verwenden)). Caddy im Compose-Paket tut beides.
- **Budgets in einer Zeitzone.** Stündliche, tägliche, wöchentliche und monatliche Budgets folgen der Zeitzone der Organisation, die die der Instanz ist, bis ein Admin eine andere wählt ([Fenster](../console/limits-and-budgets.md#fenster)). Auf einer Instanz in UTC ändert sich nichts. Anderswo setzen sich bestehende tägliche und monatliche Budgets jetzt um Mitternacht und am 1. in dieser Zone zurück statt in UTC.
- **PostgreSQL-Failover.** Eine Verbindung aus dem Pool zu einem verschwundenen Server, wie nach einem Failover, kostet keine Anfrage der Konsole mehr eine 503: Das Gateway prüft jede Verbindung vor der Nutzung höchstens 2 Sekunden lang und ersetzt die vor ihr geöffneten, und Verbindungen werden nach 30 Minuten ersetzt. Es behält auch keine Verbindung zu einem alten Primary, der als Standby zurückkam. Für PostgreSQL mit Failover schalten Sie die neuen Einstellungen `KAESO_POSTGRES_TCP_KEEPALIVE` und `KAESO_POSTGRES_TCP_USER_TIMEOUT` ein, damit eine Anweisung, deren Server verschwand, nach 30 Sekunden scheitert, statt dauerhaft zu warten. Sie kosten jede Anweisung etwas Zeit und sind standardmäßig aus ([mehrere Gateways](scaling.md#bei-einem-postgresql-failover)).
- **Guardrails prüfen jede Anfrage mit Text.** Die Anfrage-Guardrails eines Projekts prüfen jetzt auch Embeddings, Reranking, Entscheidungen, Prompts für Bilder, Videos, Sprache, Geräusche und Musik, Token-Zählungen und Batch-Dateien ([Was Kaeso prüft](../console/guardrails.md#was-kaeso-prüft)). Ein Guardrail-Dienst sieht diese Anfragen, unterscheidet sie am neuen Feld `endpoint`, und sie warten auf seine Antwort.
- **Batches und Guardrails.** Ein Projekt mit einer Antwort-Guardrail kann keine Batch-Dateien mehr hochladen und keine Batches mehr anlegen. In einem Projekt mit Anfrage-Guardrails nimmt ein Batch nur eine Datei, die sie beim Hochladen geprüft haben; laden Sie eine Datei von vor dem Upgrade daher erneut hoch ([Batches](../api/batches.md#was-kaeso-prüft)).
- **Der Befehl des Gateways** heißt inzwischen `kaeso-instance`, und das ist der einzige Name ([Der Befehl des Gateways](#der-befehl-des-gateways-heißt-kaeso-instance)).
- **Post-Quanten-TLS.** Jede TLS-Verbindung, die das Gateway und der Updater öffnen, bietet zuerst `X25519MLKEM768` an und fällt bei einer Gegenstelle ohne es auf eine klassische Gruppe zurück. Caddy im Compose-Paket nimmt auch Clients an, die nur P-384 anbieten, und der Load Balancer der AWS-Vorlage wechselt auf eine Post-Quanten-Richtlinie. `kaeso-instance tls check` zeigt, worauf sich jede Adresse einigt ([Post-Quanten-Kryptografie](post-quantum.md#eine-installation-prüfen)).
- **Suchmaschinen.** Die Konsole und das Gateway bitten Suchmaschinen und KI-Crawler mit `robots.txt` und `X-Robots-Tag`, fernzubleiben. Damit sie die Anmeldeseite indexieren dürfen, setzen Sie `KAESO_SEARCH_ENGINES` ([Suchmaschinen](domains-and-tls.md#suchmaschinen)).
- **Anonymer Nutzungsbericht.** Einmal am Tag teilt das Gateway `update.kaeso.app` seine Version, seinen Update-Kanal, wie es läuft, seine CPU-Architektur und Replikazahl sowie die Modellanfragen des Vortags als Bereich mit, ohne jede Kennung; nie Namen, Adressen oder Inhalte. Er ist aus, bis Sie zustimmen: Die Konsole fragt einen Instanz-Admin einmal, mit dem genauen Bericht und zwei gleichwertigen Antworten, und vor einem Ja wird nichts gesendet. Installationen, bei denen sich niemand anmeldet, senden ihn nur mit `KAESO_USAGE_REPORT=on` in der `.env`; `off` sendet ihn nie und fragt nicht ([Was Kaeso nach Hause sendet](usage-report.md)).
- **Feedback senden.** Alle, die in der Konsole angemeldet sind, finden **Feedback senden** im Kontomenü. Das Gateway leitet weiter, was sie schreiben, signiert mit einem Schlüssel, den es beim ersten Feedback erzeugt, an `update.kaeso.app`; ein ausgeschalteter Nutzungsbericht lässt es an. Um es auszublenden, ergänzen Sie `KAESO_FEEDBACK=off` in der `.env` oder schalten es unter **Einstellungen** › **Instanz** › **Updates** aus ([Feedback aus der Konsole](feedback.md)).
- **Keine Version in Anfragen an Kaesos Dienste.** Die Release-Suche, der Abruf der [Modelldaten](../kpmr/sync.md), der Nutzungsbericht und Feedback senden `User-Agent: kaeso-gateway` ohne die Version des Gateways. Die Version erreicht `update.kaeso.app` nur im Nutzungsbericht, dem ein Instanz-Admin zugestimmt hat, und in Feedback, dem die sendende Person die technischen Details anhängt.

Was sich für Apps ändert:

- **Videos und Bilderzeugungen, die nie enden.** Ein Video oder eine ElevenLabs-Bilderzeugung, die einen Tag nach dem Start nicht geendet hat, endet als `failed`, mit dem Fehlercode `expired` oder ElevenLabs' `failure_reason` `timeout`, abgerechnet nach dem, was ihr Anbieter zuletzt sagte, und gibt frei, was sie vom Budget hielt ([Videos](../api/videos.md#kosten-und-logs)). Solche, nach denen eine frühere Version nicht mehr gefragt hat, enden, sobald das Gateway nach dem Update zum ersten Mal nach seinen Jobs sieht, und das Anfrage-Log zeigt jedes Ende als `videos/expired` oder `flows/image/expired`.
- **Kosten in Antworten.** Das Nutzungsobjekt einer Antwort trägt `cost` für den Playground und für Schlüssel, deren Inhaber `costs.view` hat, standardmäßig eingeschaltet ([Kosten in Antworten](../api/replies.md#kosten-in-antworten)). Ein Projekt, dessen Apps Felder ablehnen, die sie nicht kennen, schaltet **Kosten in Antworten** in seinen Einstellungen aus.
- **Wiederholungen.** Ein Fehler, den ein weiterer Versuch nicht behebt, trägt `x-should-retry: false`. Ein aufgebrauchtes Budget sendet `Retry-After` mit den Sekunden bis zu seinem Zurücksetzen und ist in den Formaten von OpenAI 429 `insufficient_quota` statt eines Rate-Limits ([Wiederholungen](../api/errors.md#wiederholungen)).
- **Ablehnungen durch Guardrails** an den neu geprüften Endpunkten sind 400 im Format der App und 498 im Rerank-Format von Cohere; Apps von ElevenLabs und Deepgram erhalten 400, wo eine Ablehnung bisher 500 war.
- **Nutzung in Chat-Completions-Streams.** Mit `stream_options.include_usage` kommt die Nutzung einmal, in einem letzten Chunk mit `choices: []`, und jeder Chunk davor hat `usage: null`, wie OpenAI sie sendet.
- **Token-Zählungen** für ein Modell, dessen Anbieter nicht zählen kann, erhalten Kaesos Schätzung, gekennzeichnet mit `kaeso-adapted: count_estimated`, statt einer 400.
- **Alias-Namen.** Einen Alias anzulegen oder umzubenennen, dessen Name sich von einem anderen Alias nur in Groß- und Kleinschreibung, `_` oder `-` unterscheidet, wird abgelehnt. Bestehende Paare funktionieren mit ihren genauen Namen weiter, und die Konsole kennzeichnet sie mit **Namenskonflikt** ([Namen, wie Apps sie zeigen](../console/aliases.md#namen-wie-apps-sie-zeigen)).
- **Routen nur für die Konsole.** Projekt-Routen, die für Konsolensitzungen gedacht sind, etwa die des Playgrounds, lehnen Projektschlüssel mit Plattformzugriff, Plattform-Schlüssel der Organisation und Agents mit 403 `permission_denied` ab.
- **Erlaubte Netzwerke gelten für Agenten und Portal-Anmeldungen.** Das kann Agenten aussperren, die heute funktionieren. In einer Organisation oder einem Projekt mit [erlaubten Netzwerken](../console/api-keys.md#erlaubte-netzwerke) funktionieren Agenten, die mit Kaesos MCP-Server verbunden sind, und an einem MCP-Portal angemeldete Clients nur von innerhalb dieser Netzwerke, wie API-Schlüssel. Claude im Web und jeder andere Client, der Kaeso von den Servern seines Herstellers aus erreicht, funktioniert dort nicht mehr, wenn die Listen die Adressen dieser Server nicht enthalten. Konsolensitzungen sind nicht betroffen.
- **Namen der MCP-Tools.** Kaesos MCP-Server benennt ein Tool nach seiner Route ohne die IDs, die der Pfad wiederholt: `get_orgs_org_projects_project_logs` heißt jetzt `get_project_logs`, und kein Name ist länger als 48 Zeichen, sodass Gemini CLI keinen mehr kürzt. Die früheren Namen sind veraltet: Ein Aufruf mit einem von ihnen funktioniert in 0.7.x weiter und ab dem nächsten Minor-Release nicht mehr. Tool-Listen zeigen nur die neuen Namen, daher brauchen Client-Einstellungen, die Tools namentlich erlauben, etwa `permissions.allow` in Claude Code, schon jetzt die neuen Namen ([Tools](../api/mcp.md#tools)).
- **MCP-Toolsets.** Ein Agent, der mit Kaesos MCP-Server verbunden ist, beginnt mit den Kern-Tools: Organisationen und Projekte, Nutzung, das Anfrageprotokoll und die laufenden Anfragen sowie die Modelle, Aliase und Schlüssel eines Projekts. Clients, die jedes gelistete Tool mit jedem Modellaufruf senden, etwa Codex und Gemini CLI, senden dann etwa ein Zehntel dessen, was sie vorher sendeten. Alle übrigen Tools erreicht der Agent mit `search_tools`, `describe_tools` und `call_tool`, und mit `enable_toolsets` fügt er seiner Liste Toolsets hinzu. Um wie bisher alle Tools zu listen, hängen Sie `?toolsets=all` an die Adresse des Servers an ([Toolsets](../api/mcp.md#toolsets)).

Ein Gateway von 0.7.0 kann keine Nutzung mehr erfassen, sobald ein späteres Release die Datenbank migriert hat. Während eines Rolling Updates von 0.7.0, etwa auf Kubernetes oder einer Plattform, beantwortet es weiter Anfragen, aber deren Verbrauch fehlt in Nutzung und Budgets. Halten Sie die Gateways von 0.7.0 vor dem Update an; ab 0.7.1 zählen sie richtig, bis sie ersetzt sind. Compose hält das alte Gateway an, bevor es das neue startet, daher betrifft das eine Compose-Installation nicht.

## Upgrade auf 0.7.0

> [!IMPORTANT]
> **Bevor Sie aktualisieren**, prüfen Sie drei Einstellungen, die 0.6.0 annahm und 0.7.0 beim Start ablehnt. Sehen Sie in der `.env`, der `compose.override.yaml`, der Datei, die `KAESO_CONFIG` nennt, oder den Variablen Ihrer Plattform nach:
>
> - `KAESO_KPMR_INTERVAL` (`kpmr.interval`) unter `5m`: setzen Sie es auf `5m` oder länger, oder entfernen Sie es für `auto`.
> - `KAESO_MCP_SERVERS_SYNC_INTERVAL` (`mcp_servers.sync_interval`) unter `1m`: setzen Sie es auf `1m` oder länger, oder entfernen Sie es.
> - `KAESO_SMTP_USER` (`smtp.user`) ohne `KAESO_SMTP_PASSWORD` (`smtp.password`): ergänzen Sie das Passwort, oder entfernen Sie den Benutzer für einen Server ohne Anmeldung.

| Einstellung | 0.6.0 | 0.7.0 |
| --- | --- | --- |
| `KAESO_KPMR_INTERVAL` (`kpmr.interval`) | Nahm jede Dauer über null an und synchronisierte höchstens alle 5 Minuten | `auto` oder mindestens `5m` |
| `KAESO_MCP_SERVERS_SYNC_INTERVAL` (`mcp_servers.sync_interval`) | Hob ein kürzeres Intervall auf eine Minute an | Mindestens `1m` |
| `KAESO_SMTP_USER` (`smtp.user`) | Sendete E-Mails ohne Anmeldung, wenn kein Passwort gesetzt war | Braucht `KAESO_SMTP_PASSWORD`; für einen Server ohne Anmeldung entfernen Sie den Benutzer |

Ein Gateway mit einer dieser Einstellungen hält beim Start an, bevor es die Datenbanken berührt, und seine Fehlermeldung nennt die Einstellung, den Wert und die Abhilfe. `kaeso-instance config check` gibt denselben Fehler aus ([Das Gateway startet immer wieder neu](troubleshooting.md#das-gateway-startet-immer-wieder-neu)). So endet ein Update mit einer solchen Einstellung:

- **Über den Updater:** Das Update hält an, bevor es etwas umstellt, legt die `compose.yaml` zurück, und 0.6.0 läuft weiter. **Einstellungen** › **Instanz** › **Updates** führt das Update als **Nicht eingespielt**, mit dem Grund, dass Ihre Compose-Dateien Änderungen haben, die der Updater nicht übernehmen kann; `GET /platform/v1/instance/updates/jobs` und `docker compose logs updater` zeigen die Ablehnung, die die Einstellung nennt. Korrigieren Sie die Einstellung, übernehmen Sie sie mit `docker compose up -d --wait` und aktualisieren Sie erneut; ein automatisches Update versucht es im nächsten Fenster erneut. Nennt `KAESO_CONFIG` eine Datei, die der Updater nicht aus dem Ordner der Installation lesen kann, etwa eine in einem benannten Volume, hält das Update ebenso an: Aktualisieren Sie dann mit dem Installationsskript.
- **Mit dem Installationsskript:** Es prüft die Einstellungen mit dem neuen Gateway, bevor es das alte anhält, gibt den Fehler aus, legt die `compose.yaml` zurück und lässt 0.6.0 laufen. Führen Sie es nach einem Update erneut aus, das vor dem Start von 0.7.0 abbrach, etwa weil der Download der Images fehlschlug, prüft es die Einstellungen erneut, bevor es 0.7.0 startet.
- **Von Hand oder auf einer Plattform:** Das neue Gateway hält beim Start an. Korrigieren Sie die Einstellung und führen Sie `docker compose up -d --wait` aus, oder stellen Sie neu bereit.

In 0.7.0 gilt eine leere `KAESO_CONFIG` wie jede andere Variable als nicht gesetzt, wo 0.6.0 anhielt.

Auf einer Plattform, die das neue Gateway startet, bevor sie das alte anhält, etwa Render, Railway oder DigitalOcean App Platform, kann das alte Gateway seine letzten Anfragen nicht mehr zu den täglichen Nutzungssummen addieren, sobald das neue die Datenbank migriert hat. In **Analysen** und Ausgabenbudgets fehlen dann diese Anfragen; das Anfrageprotokoll behält sie.

## Nächste Schritte

- [Backups und Hauptschlüssel](backups.md): Sichern Sie vor jedem Upgrade.
- [So funktioniert eine Installation](how-it-works.md#namen-die-bleiben): Sehen Sie die Namen, die jedes Release behält, damit ein Upgrade Ihre Daten findet.
