---
title: Updates
description: Wie das Gateway nach Releases sucht, was ein Release mitbringt und wie der Updater eines prüft und anwendet.
order: 5
---

Das Gateway findet Releases und bittet den Updater, eines anzuwenden; der Updater prüft das Release und tauscht die Container aus. [Upgrades](../../self-hosting/upgrades.md) behandelt, was Betreiber sehen. Diese Seite behandelt das Protokoll zwischen den Teilen und die Prüfungen dahinter.

```mermaid
flowchart TD
  accTitle: Wie eine Installation von Releases erfährt und sich aktualisiert
  accDescr: Das Gateway holt die Liste der Releases von update.kaeso.app, hält seinen Update-Zustand in PostgreSQL und startet ein Update beim Updater mit einem Bearer-Token über das interne Netz updates. Der Updater holt release.json und compose.yaml von github.com, Attestierungen von api.github.com und Images von ghcr.io. Er erreicht Docker nur über docker-proxy im internen Netz docker, ebenso der Compose-Runner, den er startet, um Docker Compose mit dem schreibgeschützten Ordner der Installation auszuführen. docker-proxy erreicht den Docker-Socket nur über docker-filter, der prüft, was jeder Aufruf verlangt. Der Updater schreibt das Wartungs-Flag, das Caddy liest, um die Update-Seite und die JSON-503 auszuliefern.
  feed[update.kaeso.app]:::outside
  github[GitHub]:::outside
  subgraph server [Ihr Server]
    gateway[Gateway]:::accent
    postgres[(PostgreSQL)]
    updater[Updater]
    runner[Compose-Runner]
    folder[(Ordner der Installation)]
    proxy[docker-proxy]
    socket[Docker-Socket]
    flag[(Wartungs-Flag)]
    caddy[Caddy]
  end
  feed -- Releases --> gateway
  gateway --> postgres
  gateway -- startet ein Update --> updater
  github -- Release-Dateien,<br>Attestierungen, Images --> updater
  updater -- Netz docker --> proxy -- nur über docker-filter --> socket
  updater -- startet --> runner
  folder -- schreibgeschützt --> runner
  runner -- Netz docker --> proxy
  updater --> flag
  flag -- Update-Seite --> caddy
```

## Der Release-Feed

`update.kaeso.app` ist ein Dienst außerhalb dieses Repositorys, der die Releases auf GitHub liest. `v1/releases.json` listet die neuesten Releases in der Form der Releases-API von GitHub, immer mit dem neuesten stabilen. Der Dienst kürzt Notes nach 64 KiB und hält die ganze Datei unter 3 MiB, da das Gateway höchstens 4 MiB liest. Die `release.json` jedes Releases liegt Byte für Byte gespiegelt unter `download/v<version>/`, da das Gateway ein Manifest nur vom Origin seines eigenen Feeds annimmt.

Jeder Eintrag trägt außerdem `art`, das Artwork des Releases, das update.kaeso.app einmal gewählt hat und für immer behält. Es besteht aus einem Stil, einer Palette und einem Seed, die `ReleaseArt` der UI-Bibliothek zeichnet. Jedes neue Release wird im Stil `glow` gezeichnet: sein Name in Weiß auf dunklem Grund, beleuchtet von einem Lichtschein in einem von zwölf Lichtern, wie die Release-Artikel auf kaeso.app. Frühere Releases behalten das flache geometrische Artwork, das sie bekommen haben. Ein Gateway, das älter als `glow` ist, kennt den Stil nicht und speichert für ein solches Release kein Artwork; nach seinem Update liest seine erste Prüfung die ganze Liste und behält das Artwork von da an. Das Gateway speichert das erste `art`, das es für eine Version sieht, in `update_releases.art` und ersetzt es nie. `me/whats-new` gibt es zurück, und die Konsole zeichnet eines aus der Version, wenn ein Release keines hat.

Jede Antwort von `v1/releases.json`, auch ein `304`, trägt den Header `Kaeso-Stars` mit der Zahl der Sterne von logicplanes/kaeso auf GitHub. Das Gateway behält die Zahl seiner letzten erfolgreichen Prüfung im Speicher und gibt sie als `github_stars` in `instance/updates` zurück. Ohne den Header, etwa von einem Spiegel, ist sie `null`. Die Konsole zeigt sie nicht.

## Das Gateway

`services/updates.rs` und der Job `update_check` suchen nach Releases. Jede Minute fragt der Job, ob die nächste Prüfung fällig ist (`update_settings.next_check_at`).

- **Liste.** Eine Prüfung ruft `releases_url?per_page=50` mit `If-None-Match` ab und folgt den Links auf die nächste Seite, höchstens zehn Seiten, da ein Feed Releases nicht nach Version sortiert. Entwürfe lässt sie aus, ebenso Vorabversionen, deren Name auf `(withdrawn)` endet; `v1/releases.json` macht es genauso. Eine geänderte Liste ersetzt `update_releases` in einer Transaktion. Das ETag gilt nur für die Version, die die Liste gelesen hat (`update_settings.etag_version`): Die erste Prüfung einer anderen Version fragt ohne es, sodass ergänzt wird, was eine frühere Version nicht lesen konnte, etwa Artwork in einem neueren Stil.
- **Manifeste.** Für jedes Release, das neuer als die laufende Version ist, holt und speichert die Prüfung seine `release.json` oder den Grund, warum das nicht ging. Sie holt höchstens zwölf pro Prüfung, vier gleichzeitig, die neuesten zuerst. Ein Manifest kommt nur von `https://github.com/logicplanes/kaeso/releases/download/` oder, bei einem Spiegel, vom Origin von `updates.releases_url`, und der Client folgt nie einer Weiterleitung von HTTPS auf HTTP.
- **Zeitpunkt.** Der Job `update_check` läuft jede Minute, und die nächste Prüfung folgt 5 Minuten später plus einem zufälligen Teil einer Minute, damit Installationen nicht im Gleichschritt fragen. Nach einem Fehler folgt sie frühestens 15 Minuten später, oder später, wenn `Retry-After` des Feeds oder `x-ratelimit-reset` von GitHub das verlangen. Sie folgt nie mehr als eine Stunde später (`MAX_WAIT`), so lange, wie GitHubs stündliches Rate-Limit höchstens verlangt. Bis dahin hält `update_settings.blocked_until` die Prüfungen des Jobs zurück. Eine Prüfung, die ein Instanz-Admin über `instance/updates/check` startet, wartet darauf höchstens eine Minute nach der letzten Prüfung. So kann ein Feed sie nicht aufhalten, und erneute Aufrufe überlasten den Feed nicht. Auch eine Wartezeit, die eine frühere Version gespeichert hat, zählt höchstens eine Stunde. Ein Job, der in Panic gerät, gilt als fehlgeschlagen und läuft beim nächsten Durchgang wieder.
- **Automatische Updates.** Steht `update_settings.mode` auf `automatic`, der Voreinstellung, berechnet derselbe Job das Update-Fenster mit `kaeso_update::schedule`; bei `manual` startet er nichts, und nur `apply` installiert ein Release. Das Fenster ist die Stunde in der IANA-Zeitzone der Instanz, berechnet über `jiff` und dessen mitgelieferte Zeitzonendaten, sodass die Sommerzeit sie verschiebt. Innerhalb der Stunde des Fensters sucht der Job nach Releases, wenn der letzte Erfolg mehr als eine Stunde zurückliegt und die nächste Prüfung fällig ist. Er überspringt das Ziel des Plans, wenn der letzte Job zu dieser Version mit `rolled_back`, `rollback_failed` oder `needs_attention` endete. Sonst startet er das Ziel wie `apply`, mit gesetztem `update_jobs.automatic` und ohne Benutzer, und beansprucht das Fenster in derselben Transaktion in `update_settings.auto_window_at`, sodass ein Fenster höchstens ein Update startet. Bis dahin versucht es jeder Lauf innerhalb der Stunde erneut. Eine Änderung des Modus oder des Fensters, bei automatischen Updates auch der Zeitzone, setzt `auto_window_at` auf jetzt, sodass eine Änderung nie sofort ein Update startet.

`kaeso_update::policy::plan` wählt, was angeboten wird: das neueste Release im Kanal, das neuer als die laufende Version ist. Ein Release, das der Feed als Vorabversion markiert, zählt als solche, egal welche Version es hat. Das Angebot verlangt Schritte von Hand bei einer neuen Major-Version, bei `manual: true` im Manifest eines übersprungenen Releases oder wenn ein Manifest fehlt. Auch `manual_since` des Ziels zählt, sodass ein übersprungenes Release, das das Gateway nie gesehen hat, das Update trotzdem manuell macht. Der Plan braucht außerdem das höchste `updater_protocol` des Ziels und jedes übersprungenen Releases, denn die Änderungen eines übersprungenen Releases an der `compose.yaml` stecken auch in der des Ziels. Ein Updater, der weniger spricht oder weniger als das eigene Protokoll des Gateways, ist `outdated`, und die Konsole zeigt den Befehl des Installationsskripts.

`update_jobs` enthält jedes Update, und ein eindeutiger Index erlaubt nur eine Zeile `running` zugleich. `apply` committet die Zeile, bevor es den Updater aufruft:

- Lehnt der Updater ab (jede Antwort außer `202`) oder ist er nicht erreichbar, endet die Zeile sofort mit `failed`, mit `updater_refused` oder `updater_unreachable`.
- Ging die Anfrage hinaus, kam aber keine klare Antwort zurück, bleibt die Zeile `running`, und der eigene Eintrag des Updaters entscheidet.
- Solange eine Zeile läuft, fragt jedes Lesen den Updater nach seinem Zustand und hält das Ende einmal fest, meist vom neuen Gateway nach dem Austausch.
- Ein Job, den der Updater zwei Minuten nach dem Start noch nicht kennt, endet als `interrupted`. Einer, zu dem der Updater eine Stunde lang nicht antwortet, endet als `updater_unreachable`.

## Was ein Release mitbringt

Der Release-Workflow baut `kaeso-gateway`, `kaeso-console` und `kaeso-updater` und attestiert ihre Build-Provenienz. Danach schreibt er `release.json` (`scripts/release-manifest.mjs`), und ein Job, der nur diese Datei sieht, attestiert sie. Derselbe Schritt schreibt die `compose.yaml` des Releases: `deploy/compose.yaml`, in der jedes Kaeso-Image auf die Version und den Digest seines Index festgelegt ist, etwa `ghcr.io/logicplanes/kaeso-gateway:1.4.2@sha256:…`. `release.json` nennt den Hash dieser Datei.

Das Release entsteht nur, wenn `release.json` und jedes Image mit `gh attestation verify` gegen diesen Workflow auf `refs/heads/prod` und den Commit bestehen, den `release.json` nennt:

```json
{
  "schema": 1,
  "version": "1.4.2",
  "commit": "5388ad0b98aa3d957fea99e200259842bf746680",
  "manual": false,
  "manual_since": "1.3.0",
  "updater_protocol": 2,
  "images": {
    "gateway": {
      "name": "ghcr.io/logicplanes/kaeso-gateway",
      "digest": "sha256:…"
    },
    "console": {
      "name": "ghcr.io/logicplanes/kaeso-console",
      "digest": "sha256:…"
    },
    "updater": {
      "name": "ghcr.io/logicplanes/kaeso-updater",
      "digest": "sha256:…"
    }
  },
  "compose": { "name": "compose.yaml", "sha256": "…" },
  "migrations": {
    "postgres": "20261017140001_updates",
    "clickhouse": "0002_usage_rollups"
  },
  "runs_beside": "1.3.2"
}
```

| Feld | Bedeutung |
| --- | --- |
| `commit` | Der Commit, auf dem der Release-Workflow lief und den die Attestierungen nennen, nicht der Release-Commit darüber ([Commits und Attestierungen](../releasing.md#commits-und-attestierungen)) |
| `manual` | Wahr, wenn die Eingabe **manual** des Workflows es sagt oder wenn sich der Dienst `docker-proxy` oder `docker-filter`, abgesehen von seinem Image und davon, wovon er abhängt, das Volume `docker_filter` oder das Netz `docker` von denen des vorigen Releases unterscheiden, so wie das Paket `yaml` beide Dateien liest |
| `updater_protocol` | Das Updater-Protokoll, das das Release braucht. Es ist 2 für jedes Release, seit der Updater die `compose.yaml` einspielt und sich selbst ersetzt |
| `manual_since` | Das neueste Release bis zu diesem mit `manual: true`, übernommen aus der `release.json` des vorigen Releases |
| `migrations` | Die neueste PostgreSQL- und ClickHouse-Migration des Releases |
| `runs_beside` | Das älteste Release, dessen Gateway [neben dem dieses Releases antwortet](#gateways-nebeneinander), auf den Datenbanken, die dieses migriert hat. Fehlt, wenn das des letzten Releases es nicht kann oder es sich nicht feststellen ließ. Updater, die das Feld nicht kennen, übergehen es |

`kaeso_update::manifest` parst die Datei, lehnt ein anderes Schema ab und prüft jeden Namen, Digest, jede Migration, `manual_since`, `runs_beside` und den Commit.

## Der Updater

`crates/kaeso-updater` ist ein kleiner Server auf Port 8081. `GET /healthz` braucht kein Token; `GET /v1/status`, `POST /v1/updates` (`{ "id", "version" }`) und `GET /v1/updates/{id}` brauchen `Authorization: Bearer` mit dem gemeinsamen Token. Er führt jeweils nur ein Update aus und hält es in `/state/job.json`, das nach jeder Änderung atomar geschrieben wird. Ein Update durchläuft diese Schritte (`engine.rs`):

1. **Prüfen.** Er lädt `release.json` herunter und prüft sie vor allem anderen, dann prüft er die laufende Installation dagegen ([die Prüfungen](#was-der-updater-prüft)). Er legt eine Kopie der lokalen `compose.yaml` in `/state` ab. Gleicht diese Datei mit den neuen Image-Versionen und Digests Byte für Byte der des Releases, tauscht das Update Container aus. Sonst spielt es die Datei des Releases ein: Er prüft die `release.json` des laufenden Releases, prüft dessen `compose.yaml` dagegen und verlangt, dass die lokale Datei ihr gleicht, mit oder ohne die Digests.
2. **Herunterladen.** Er zieht die drei Images per Digest, und das Versions-Label jedes Images muss dem Release entsprechen. Die `release.json` des laufenden Releases prüft er genauso und vergleicht die Migrationen. Unterscheiden sie sich oder lässt sich dieses Manifest nicht beschaffen, gilt das Update als Migration der Datenbank. Ein Pull darf so lange dauern, wie die Images brauchen, und endet, wenn Docker 2 Minuten lang keinen Fortschritt meldet. Um eine Datei einzuspielen, schreibt er dann die neue `compose.yaml` und führt die Aufgabe `pull` aus.
3. **Austauschen.** Er schreibt das Wartungs-Flag. Dann stoppt er für die Konsole und danach für das Gateway den Container, benennt ihn in `…-previous` um und legt den neuen mit den Einstellungen des alten an (`clone.rs`). Alles, was das alte Image mitbrachte, fällt weg, sodass Umgebung, Befehl und Healthcheck des neuen Images gelten. Um eine Datei einzuspielen, stoppt stattdessen die Aufgabe `stop` jeden Gateway- und Konsolen-Container.
4. **Migrieren.** Er wartet auf jeden Healthcheck: 2 Minuten für die Konsole und 10 für die Migrationen des Gateways, einschließlich eines Docker-Aufrufs, der am Ende noch wartet. Ein Absturz, ein Neustart oder ein gestoppter Container schlägt sofort fehl. Um eine Datei einzuspielen, startet die Aufgabe `up` die neue Konfiguration und wartet bis zu 10 Minuten darauf.
5. **Online.** Er schreibt die neuen Versionen und Digests in `compose.yaml`, wenn die Datei noch die geprüfte ist, taggt die Images, entfernt die vorigen Container und löscht das Flag. Ist das Ende des Updates gespeichert, startet er die Aufgabe `replace` und wartet nicht auf sie.

Ein Fehler vor dem Austausch ändert nichts (`failed`) und legt die alte `compose.yaml` zurück, wenn das Update die neue schon geschrieben hatte. Ein Fehler danach startet die vorigen Container wieder und wartet auf sie (`rolled_back` oder `rollback_failed`). Hat das Update eine Datei eingespielt, schreibt das Zurücksetzen die alte Datei zurück und führt mit ihr `stop` und `up` aus.

Kann das neue Gateway die Datenbank schon migriert haben, wird nichts wiederhergestellt: Das neue Gateway und die neue Konsole bleiben, und das Update endet mit `needs_attention`. Dasselbe gilt, wenn sich das Wartungs-Flag oder ein Container `…-previous` nicht entfernen lässt. Lässt sich `compose.yaml` nicht schreiben oder hat sich die Datei während des Updates geändert, endet das Update trotzdem mit `succeeded`, mit `compose_unwritable` oder `compose_changed` als Grund.

Jeder andere Docker-Aufruf hat ein eigenes Limit: 30 Sekunden, um die Version zu melden, aufzulisten, zu inspizieren, zu starten oder umzubenennen, die Wartezeit des Stopps plus 15 Sekunden zum Stoppen und 10 Minuten zum Erstellen, Taggen oder Entfernen.

Beim Start wartet der Updater bis zu zwei Minuten auf Docker. Dann wartet er, bis jeder übrig gebliebene Compose-Runner endet, und entfernt ihn. Er schließt ein Update ab, das `online` war, schließt eines ab, dessen neues Gateway gesund wird, und rollt jedes andere zurück. Ein Update, das eine Datei eingespielt hat, schließt er ab, wenn dessen Aufgabe `up` gut endete, führt `up` erneut aus, wenn das neue Gateway die Datenbank womöglich migriert hat, und rollt es sonst zurück.

### Gateways nebeneinander

Für das Gateway läuft der Austausch anders, wenn das Release nur Images ändert, seine Migrationen die des laufenden Releases sind oder sein `runs_beside` dieses einschließt und jeder Gateway-Container zweimal laufen kann: ohne veröffentlichten Port, ohne feste Adresse und ohne das Netzwerk des Hosts oder eines anderen Containers (`clone.rs`). Das Protokoll hält es in `beside` fest.

1. Das Wartungs-Flag bleibt aus, sodass Caddy weiter Anfragen an die Gateways schickt. Die Konsole wird wie oben ausgetauscht.
2. Der Updater benennt jedes laufende Gateway in `…-previous` um und startet dann seinen Nachfolger unter dessen Namen. Caddy findet beide über den Netzwerk-Alias `gateway` und nimmt das andere, solange eine Verbindung abgelehnt wird.
3. Ist jedes neue Gateway gesund und die `compose.yaml` geschrieben, stoppt der Updater die vorherigen mit `SIGUSR1`, das einem Gateway sagt, dass es [übergeben](../../self-hosting/configuration.md#kaeso_shutdown_grace) soll. Das Label `app.kaeso.hands-over` am Image des Gateways sagt, wie viele Sekunden das dauern darf. Ein Gateway ohne das Label erhält sein übliches Signal und seine übliche Zeit. Der Schritt ist so lange `online`.

Ein neues Gateway, das nicht gesund wird, wird entfernt, und das vorherige, das nie angehalten hat, erhält seinen Namen zurück. Hat das neue die Datenbanken womöglich schon migriert, wird es angehalten und bleibt, und das Update endet mit `needs_attention`: Das vorherige antwortet weiter, könnte aber nicht noch einmal starten. Nach einem Neustart mittendrin schließt der Updater das Update ab oder rollt es zurück wie sonst auch.

Aufgaben, die nur einmal laufen dürfen, etwa Berichte, Webhooks und Aufräumarbeiten, laufen nicht in beiden: Jede nimmt eine PostgreSQL-Advisory-Sperre, deren Nummer in jedem Release dieselbe ist (`crates/kaeso-server/src/jobs/mod.rs`).

Der Release-Workflow ermittelt `runs_beside` (`scripts/side-by-side.mjs`). Für jedes der letzten drei Releases, das neueste zuerst, startet er dessen eigenes Compose-Paket, benutzt es und startet das neue Gateway neben dem laufenden. Unter stetigen Anfragen ändert er dann etwas über jedes Gateway und sucht es an beiden: ein Schlüssel, angelegt und archiviert, ein Mitglied, eingeladen und entfernt, was protokolliert wird, ein Guardrail, ein Alias und ein Budget, das beide teilen. Ein Stream aus der Zeit vor der Migration muss vollständig enden, keine Anfrage darf scheitern, und die Nutzung des Projekts muss jede Anfrage einmal enthalten. Das erste Release, das scheitert, beendet die Suche, und die Zusammenfassung des Laufs sagt, warum. Der Job darf scheitern, ohne das Release aufzuhalten.

Bevor das neue Gateway startet, öffnet er außerdem die Seiten der neuen Konsole in Chromium, mit dem alten Gateway allein dahinter (`scripts/side-by-side/pages.mjs`), so wie ein Update sie zeigt, bis das neue Gateway gesund ist. Die Zusammenfassung nennt jede Seite, die dabei scheitert, und der Lauf warnt, wenn es mit dem Gateway des letzten Releases geschieht. `runs_beside` ändert das nicht: Ein Update, das deshalb das alte Gateway stoppt, würde jede Anfrage unterbrechen, um eine Seite zu retten. [Womit eine Seite zurechtkommen muss](console.md#regeln), ist eine Regel der Konsole.

### Befehle von Hand

Von Hand gestartet würde Docker Compose die Container ersetzen, die der Updater gerade umstellt. Deshalb sehen `kaeso update`, `up`, `down`, `restart` und `local remove` nach, bevor sie eine lokale Installation ändern (`crates/kaeso-cli/src/local/updater.rs`):

1. Sie lesen `/state/job.json` mit `docker cp`, was mit jedem Release funktioniert und weder Gateway noch PostgreSQL braucht, und suchen nach einem Compose-Runner dieses Updates, der den Updater ersetzt, nachdem die Datei das Ende des Updates nennt. Solange eines von beiden arbeitet, warten sie.
2. Sie halten den Container des Updaters an und lesen die Datei erneut. Hat inzwischen ein Update begonnen, starten sie den Updater, der dieses Update selbst beendet, und warten wieder.
3. Sie arbeiten bei angehaltenem Updater. Compose startet zuerst alle anderen Dienste und den Updater zuletzt. Nach einem Fehler, Strg+C oder einem Signal starten sie seinen Container wieder.

Ist ein Update nicht zu Ende, sein Updater läuft aber nicht, starten sie den Updater, der das Update abschließt oder zurückrollt, und warten auf ihn. Sie verwerfen das Update, wenn das nicht gelingt, wenn der Updater nicht innerhalb von zwei Minuten gesund wird oder wenn ein Schritt länger als anderthalb Stunden dauert: Sie halten den Updater und seinen Runner an, vermerken das Update in der Datei als gescheitert und mit `set_aside` und entfernen das Wartungs-Flag. Der Vermerk sagt dem nächsten Start, dass das neue Gateway gelaufen sein kann; er fragt dann die Datenbanken, bevor er ein älteres Release startet. Hatte das Update die neue `compose.yaml` geschrieben, ihre Dienste aber noch nicht gestartet, kommt auch die alte Datei zurück. Sonst würde der Updater das Update beim nächsten Start fortsetzen.

Nennt die `compose.yaml` ein älteres Release als das laufende Gateway, vergleichen `kaeso up`, `kaeso restart` und das Installationsskript die letzten Migrationen in PostgreSQL und ClickHouse mit denen in der `release.json` des älteren Releases. Sind die Datenbanken weiter, machen sie mit dem neueren Release weiter. Das tun sie auch, wenn eine Migration dazwischenliegt, die in den Datenbanken noch nicht steht, denn ClickHouse wird erst migriert, wenn das Gateway gesund ist. Ebenso, wenn sie es nicht herausfinden können oder wenn der Updater das neuere Release laut seinem Protokoll installiert, die `compose.yaml` aber nie geschrieben hat. Sonst starten sie das ältere (`crates/kaeso-cli/src/local/forward.rs`).

Das Installationsskript macht dasselbe (`deploy/install.sh`). Bevor eines von beiden die Dienste startet, räumt es die Container auf, die ein abgebrochenes Update zurückgelassen hat: die neuen von Compose unter ihrem Zwischennamen, etwa `499506a0bbcd_kaeso-console-1`, und die `…-previous` des Updaters. Beide tragen die Labels des Dienstes; Compose hielte sie sonst für den Dienst und würde scheitern. Hat der Dienst einen weiteren Container unter dem richtigen Namen, wird der zurückgelassene entfernt; ist er der einzige, wird er stattdessen umbenannt, weil er Daten in einem Volume ohne Namen halten kann. Es hält auch einen `docker-proxy` an, der nicht gesund ist oder `docker-filter` verloren hat, damit er nach `docker-filter` neu startet. Kein Volume wird angerührt.

### `docker compose up` während eines Updates

In einem einfachen `docker compose up` läuft nichts von Kaeso, es kann also nicht warten. Es liest die vorhandene `compose.yaml` und vergleicht sie mit den Containern des Dienstes:

| Schritt | Was Compose tut | Was dann geschieht |
| --- | --- | --- |
| **Prüfen**, **Herunterladen** | Nichts, oder es erstellt Container nach einer Änderung in der `.env` neu | Der Updater liest die Container eines Dienstes erst, unmittelbar bevor er sie anhält, und tauscht so die neuen aus. Er bricht ab, wenn sie inzwischen auf einem anderen Release laufen |
| **Austauschen**, **Migrieren** | Behält `…-previous`, das zur Datei passt, und entfernt den neuen Container. Bis Compose 5.5 startet es den vorigen auch. Nach einer Änderung in der `.env` passt keiner, daher erstellt es einen weiteren des früheren Releases | Der Updater stellt den neuen Container wieder her, bis zu dreimal |
| Anwenden einer neuen Datei | Startet das neue Release neben dem Compose-Runner; einer von beiden scheitert am Namen eines Containers | Das Update endet mit `needs_attention`, `rollback_failed` oder `failed`, und das Installationsskript oder `kaeso up` repariert die Installation |

Während ein neuer Container startet, prüft der Updater bei jeder Abfrage, ob ein anderer Container der ausgetauschten Dienste läuft, und hält ihn an. Länger arbeitet also kein früheres Gateway auf einer Datenbank, die gerade migriert wird. Was fehlt, stellt er wieder her, bevor er `online` geht, noch einmal, nachdem er die `…-previous`-Container entfernt hat, und auch, wenn er dazwischen neu gestartet ist. Wird das neue Gateway immer wieder entfernt und hat es die Datenbank möglicherweise migriert, endet das Update mit `needs_attention`. Andernfalls kommen die vorigen Container zurück oder die, die Compose an ihrer Stelle erstellt hat.

Compose kann einen neuen Container auch erst entfernen, nachdem das Update geendet hat. Ein Gateway, das angehalten wird, schließt erst seine laufenden PostgreSQL-Migrationen oder Anfragen ab, und Docker beendet es erst nach Ablauf seiner Stoppfrist von 75 Sekunden. Bis dahin kann das Update schon mit `succeeded` geendet haben. Deshalb sieht der Updater 60 Sekunden länger nach, als die Stoppfrist dauert. Hat Docker den letzten Container eines Dienstes auf dem neuen Release beendet oder entfernt oder steht an seiner Stelle einer des früheren Releases, geht das Update zurück auf `running` bei `online` und endet erneut, sobald der Container wieder da ist. Bis dahin antwortet Kaeso nicht.

Meist hat sich der Updater bis dahin selbst ersetzt. Der neue liest das Protokoll und sieht weiter nach. Ihm bleibt kein voriger Container, den er kopieren könnte, daher lässt er Compose das Gateway und die Konsole aus der neuen `compose.yaml` starten.

Was jemand in dieser Zeit entscheidet, bleibt:

- Ein Dienst, der angehalten wurde und sich selbst beendet hat, bleibt angehalten.
- Solange ein anderer Container des Dienstes läuft, etwa nachdem die Zahl der Gateways verringert wurde, kommt keiner hinzu.
- Einen Container, den ein anderer Befehl erstellt und noch nicht gestartet hat, überlässt der Updater diesem Befehl.
- Der Updater hört auf nachzusehen, wenn er selbst angehalten wird, was `docker compose stop` und `docker compose down` vor dem Gateway tun, wenn die `compose.yaml` ein anderes Release nennt und wenn das nächste Update beginnt.

Ein Container, den jemand von Hand entfernt oder mit `docker kill` beendet, sieht genauso aus wie einer, den Compose entfernt hat, und kommt daher zurück.

Ein abgebrochenes Update kann laut seinem Protokoll enden, bevor sein Gateway lief. Deshalb übernehmen `kaeso up` und das Installationsskript das Release auch dann aus dem Protokoll, wenn das Update bis zum Austauschen kam und das übrige Gateway meldet, dass eine neuere Version seine Datenbank migriert hat; entscheiden müssen weiterhin die Datenbanken.

Eine Sperre in der `compose.yaml`, etwa ein Dienst, von dem das Gateway abhängt und der während eines Updates scheitert, würde nicht helfen. Compose erstellt und entfernt Container, bevor es einen startet; die Sperre liefe also zu spät.

### Der Compose-Runner

Docker Compose kann nicht im Container des Updaters laufen: Den Updater neu anzulegen, würde es beenden. Für ein Release, das die `compose.yaml` ändert, und um sich selbst zu ersetzen, legt der Updater über den Proxy einen Container an, der `kaeso-updater compose <task>` aus dem geprüften Updater-Image des Releases ausführt (`runner.rs`). Das Image enthält ein festgelegtes, statisches Docker-Compose-Programm.

- Er läuft als `0:0` ohne jede Capability außer `DAC_OVERRIDE`, damit er `.env` und `compose.override.yaml` des installierenden Benutzers liest, mit `no-new-privileges`, schreibgeschütztem Root-Dateisystem, 256 MiB und 128 Prozessen.
- Er bindet `KAESO_DIR` schreibgeschützt unter demselben Pfad ein und arbeitet dort, damit relative Pfade in der `compose.yaml` die Host-Pfade ergeben, die der Proxy prüft. Wie `docker compose` in diesem Ordner liest er die `.env`, aber keine Variable, die nur Ihre Shell exportiert. Der Updater startet keinen, wenn `KAESO_DIR` nicht gesetzt ist oder nicht der Ordner ist, aus dem seine eigene `compose.yaml` kommt (`install_unknown`).
- Er tritt nur dem Netz `docker` bei, mit dem Alias `updater-runner`, den `-allowfrom` des Proxys nennt, und erreicht Docker unter `tcp://docker-proxy:2375`. Er legt keine API-Version fest, damit Compose sich auf dieselbe einigt wie ein von Hand ausgeführtes `docker compose`, und die Image-Labels, die es schreibt, übereinstimmen.
- `guard.rs` lehnt alle anderen Einstellungen für ihn ab, und ein Label nennt sein Update.

Der Updater fragt den Runner ab, bis er endet, behält die letzten Zeilen seines Logs als Details des Fehlers und entfernt ihn. Ein Runner, der länger als sein Limit läuft, wird entfernt, und seine Aufgabe schlägt fehl. Die Aufgaben führen Docker Compose mit ausdrücklich genannten Diensten aus (`compose_cli.rs`):

| Aufgabe | Führt aus | Dienste |
| --- | --- | --- |
| `pull` | `pull --quiet --policy missing` | Jeder Dienst außer `updater`, `updater-init`, `docker-proxy` und `docker-filter`; ein Image, das nicht per Digest festgelegt ist, lehnt es ab, da der Proxy Compose es nicht inspizieren ließe, und ebenso eine Gateway-Einstellung, die das neue Gateway beim Start ablehnen würde (`gateway_settings.rs`), gelesen aus der aufgelösten Umgebung und der Datei, die `KAESO_CONFIG` nennt, weil ein migrierendes Release nicht zurücksetzen kann, sobald sein Gateway gestartet ist. `up` prüft die Einstellungen nicht, damit ein Zurücksetzen das vorherige Release startet |
| `stop` | `stop gateway console` | Jedes Gateway-Replikat und die Konsole |
| `up` | `up --detach --wait --wait-timeout 600`, dann `up --detach --no-deps --wait --wait-timeout 600` | Dieselben wie bei `pull` ohne `caddy` und `caddy-init`, dann diese beiden: Compose entfernt jeden Container, den es ersetzt, bevor es den ersten neuen startet. Zusammen mit den anderen fehlte Caddy, bis das neue Gateway migriert hat |
| `replace` | `up --detach --no-deps --wait` | Jeder Dienst mit einem Image von Kaeso außer Gateway und Konsole, etwa der Updater. `caddy` und `caddy-init` nur, wenn das Release einen anderen Caddy enthält |

`replace` lässt Gateway und Konsole aus, weil sie schon laufen: Ein Update, das sie ausgetauscht hat, hat ihre Container selbst angelegt, mit dem alten Konfigurations-Hash in ihren Labels, sodass ein späteres `docker compose up -d --wait` im Ordner der Installation sie einmal neu anlegt. Auch Container, die eine andere Version von Docker Compose angelegt hat, können einen anderen Konfigurations-Hash tragen, sodass das erste `up` Dienste neu anlegen kann, deren Definition sich nicht geändert hat.

Caddy vergleicht `replace` über das Label `app.kaeso.caddy` am Image der Konsole: eine Prüfsumme über Caddy, sein Basis-Image und die Konfiguration von `kaeso-edge` (`scripts/caddy-sources.mjs`). Die Pakete von Alpine haben keine feste Version, daher ändern neuere Zertifikate allein sie nicht. Trägt der laufende Container dasselbe Label wie das neue Image, läuft Caddy mit dem Image des früheren Releases weiter. Fehlt ein Label oder ist Caddy nicht gesund, wird er ersetzt. Das nächste `docker compose up -d --wait` von Hand stellt ihn auf das Image um, das die `compose.yaml` nennt.

Der Updater erreicht Docker nur unter `http://docker-proxy:2375/`, dessen Allow-List in `compose.yaml` jeden Pfad nennt, den er und der Runner nutzen, für jede API-Version ab 1.44:

- `HEAD` erreicht `/_ping`.
- `GET` erreicht die Version, die Container-Liste, einen Container per kurzer oder voller ID, das Log eines Containers per voller ID, ein Image per ID oder per Name mit festgelegtem Digest sowie die Netzwerke und Volumes, als Liste oder per Name.
- `POST` erreicht `images/create`, das Taggen eines Kaeso-Images per Digest, `containers/create`, Start, Stopp und Umbenennen eines Containers per voller ID sowie `networks/create` und `volumes/create`.
- `PUT` erreicht das `archive` eines Containers per voller ID, mit dem Compose `configs` in einen Container kopiert.
- `DELETE` entfernt einen Container per voller ID.

Außerdem erlaubt der Proxy Bind-Mounts nur aus `KAESO_DIR`, dem Ordner der Installation, den die `.env` nennt, und lehnt `VolumesFrom` ab. Ohne `KAESO_DIR` startet er nicht, weil ein leerer Wert jeden Bind-Mount erlauben würde.

Der Proxy erreicht Docker nur über `docker-filter`, der das Updater-Image als `kaeso-updater docker-filter` ausführt (`docker_filter.rs`). Nur er bindet den Docker-Socket ein, hat kein Netz und stellt dem Proxy einen Socket im Volume `docker_filter` bereit. Er liest, was der Proxy nicht lesen kann, Body und Query jedes Aufrufs, und wendet die Grenzen aus `guard.rs` an, gleich, wer den Aufruf schickt:

- Ein neuer Container muss sein Image per Digest nennen, und ein Image aus `ghcr.io/logicplanes` muss eines der drei von Kaeso sein. Er darf weder privilegiert sein noch eine Capability über Dockers Standardsatz hinaus hinzufügen, Geräte einbinden oder den PID-, IPC-, UTS- oder Netz-Namespace des Hosts oder eines anderen Containers teilen.
- Er darf `SecurityOpt`, `MaskedPaths` und `ReadonlyPaths` nicht lockern, keine Volumes eines anderen Containers übernehmen und weder Runtime noch Volume-Treiber oder Cgroup-Parent wählen. Ein Feld, das Docker außerhalb von `HostConfig` liest oder das der Filter nicht kennt, muss leer sein.
- Bind-Mounts müssen aus `KAESO_DIR` kommen, nur dessen `compose.yaml` darf beschreibbar sein, und ein schreibgeschützter Bind-Mount muss es bis in jede Ebene darunter sein. Ein Volume-Mount bekommt keine Treiberoptionen und keinen Unterpfad.
- Ein Container, der als `updater-runner` beitritt, per Name oder Alias, muss die Prüfungen des Compose-Runners bestehen.
- Ein Pull muss sein Image per Digest nennen, und ein Tag gibt einem per Digest geladenen Kaeso-Image eine Version unter seinem eigenen Namen.
- `networks/create` nimmt nur den Bridge-Treiber ohne Optionen und keinen Adressbereich außer dem des Netzwerks `edge`, `EDGE_SUBNET`: Docker prüft einen gewählten Bereich gegen keine Route des Hosts, ein Netzwerk über dem eigenen Bereich des Servers würde also dessen Verkehr übernehmen. `volumes/create` nimmt nur den lokalen Treiber ohne Optionen.
- Ein Container tritt nur den Netzwerken der Installation bei oder einem Netzwerk, dem die Installation beitritt, das ihr aber nicht gehört, etwa einem von Hand angelegten für einen Reverse Proxy, und dort nur neben den Containern der Installation. In einem solchen Netzwerk braucht er einen Namen der Installation, `<project>-…`, und übernimmt nur die Aliase, Adressen und anderen Einstellungen, die die Container der Installation dort haben, denn Docker löst den Namen und die Aliase eines Containers in jedem Netzwerk auf, dem er beitritt. Beim Umbenennen behält ein Container in einem solchen Netzwerk einen Namen der Installation.
- Inspizieren, Logs lesen, Starten, Stoppen, Umbenennen und Entfernen erreichen nur die Container der Installation und ihre Compose-Runner, nie die eines anderen Stacks: Deren Umgebung enthält die Secrets dieses Stacks.
- `PUT archive` kopiert nur in einen Container, der nicht läuft, und ein Start wartet, bis die Kopie fertig ist.
- Jeden anderen Aufruf lehnt er ab, ebenso einen Body, den Docker anders lesen könnte: einen Feldnamen in anderer Schreibweise, doppelt oder außerhalb von ASCII.

Ein abgelehnter Aufruf bekommt ein `403` im Fehlerformat von Docker, und der Filter protokolliert ihn. Die Inspektion eines Containers der Installation zeigt weiterhin seine Umgebung, sodass der Updater die Passwörter der Installation lesen kann. Deshalb muss der Updater weiterhin ausdrücklich aktiviert werden. Ein Release, das die `compose.yaml` ändert, kann die Installation innerhalb der Grenzen des Filters beliebig konfigurieren, sodass das Einspielen der Signatur des Releases vertraut.

`docker-proxy` und `docker-filter` lassen sich nicht über den Proxy neu anlegen, deshalb kennzeichnet `scripts/release-manifest.mjs` ein Release als manuell, wenn sich einer der beiden Dienste, das Volume `docker_filter` oder das Netz `docker` ändert. Ein neuer Tag des Updater-Images allein zählt nicht, ebenso wenig die Reihenfolge, in der die beiden starten, denn sie ist kein Teil eines Containers. `docker-filter` behält also die Version, die der Installer zuletzt gestartet hat.

`guard.rs` prüft jeden Body, bevor er hinausgeht. Ein neuer Container muss seinen Namen und jedes `HostConfig`-Feld, das einen Container erweitern kann, vom ersetzten übernehmen. Diese Felder umfassen:

- Rechte und Capabilities
- Geräte, Namespaces und das Netzwerk
- Mounts, `ReadonlyRootfs`, `Tmpfs`, `MaskedPaths` und `ReadonlyPaths`
- Veröffentlichte Ports und die Namensauflösung (`ExtraHosts`, `Dns`, `Links`)
- `GroupAdd` und `CgroupParent`
- Die Limits (`Memory`, `PidsLimit`, `Ulimits`)
- `Init` und `LogConfig`

Ein Pull muss ein Kaeso-Image per Digest nennen, und ein Compose-Runner muss genau die Einstellungen oben bekommen. Diese Prüfungen fangen einen Fehler im Updater ab; `docker-filter` hält die Grenzen oben auch gegen jemanden, der ihn kontrolliert.

### Was der Updater prüft

`verify.rs` lehnt das Update ab, wenn nicht alle diese Bedingungen gelten:

- Der Updater spricht das `updater_protocol` des Releases.
- Bei einem Release, das die `compose.yaml` ändert, ist die lokale Datei die des laufenden Releases, deren Hash dessen geprüfte `release.json` nennt, und `KAESO_DIR` ist der Ordner, aus dem sie kommt.
- Er findet die Container von Gateway und Konsole seines eigenen Compose-Projekts anhand der Labels seines eigenen Containers, und kein Container `…-previous` ist von einem früheren Update übrig.
- Die laufende Version, aus `org.opencontainers.image.version` des Gateway-Images, ist älter als das Release, und das Release ist keine neue Major-Version.
- Weder `manual` noch `manual_since` verlangen nach der laufenden Version Schritte von Hand.
- Sobald `crates/kaeso-update/data/release-keys.txt` Schlüssel nennt, enthält `release.json.sig` des Releases eine gültige Signatur jedes genannten Schlüssels über die Bytes von `release.json`, etwa Ed25519 und ML-DSA-87 unter einer Schlüssel-ID ([Releases signieren](../releasing.md#releases-signieren)). Die Attestierungen von GitHub sind mit klassischen Schlüsseln signiert, daher ist das der Teil, der auch gegen einen Quantencomputer hält. Solange die Liste leer ist, braucht es keine Signaturdatei.
- Jede Attestierung, aufgelistet von `api.github.com/repos/logicplanes/kaeso/attestations/sha256:…` und geholt von der Adresse, die die Liste nennt (`source.rs`), ist ein Sigstore-Bundle, das [sigstore-rs](https://github.com/sigstore/sigstore-rs) gegen den Trust Root in `data/trusted_root.json` prüft. Das umfasst die Zertifikatskette zu Fulcio, den SCT, die DSSE-Signatur und den Eintrag im Transparenzlog.
- Das Zertifikat nennt `https://github.com/logicplanes/kaeso/.github/workflows/release.yml@refs/heads/prod`, ausgestellt von `https://token.actions.githubusercontent.com`.
- Der signierte Eintragszeitstempel des Logs besteht die Prüfung mit dem Rekor-Schlüssel, die der Updater selbst vornimmt. Ein Bundle ohne ihn, wie Rekor v2 sie schreibt, wird mit einer Meldung abgelehnt, die das sagt.
- Jede Fulcio-Zertifizierungsstelle, jedes CT-Log und jeder Rekor-Schlüssel zählt nur innerhalb seines `validFor` im Trust Root, zum Integrationszeitpunkt des Eintrags.
- Die In-toto-Aussage ist SLSA-Provenienz v1 für Namen und Digest des Gegenstands, aus dem Workflow und dem Commit, den `release.json` nennt. Bei einem Image ist der Gegenstand sein Index, per Digest von `ghcr.io` geholt.

## Der Edge-Proxy

Caddy liest das Wartungs-Flag aus dem Volume `maintenance`. Solange es existiert, bekommt jede Anfrage sofort die Wartungsantwort; sonst bekommt sie ein `502`, `503` oder `504` des Gateways oder der Konsole.

`/kaeso-maintenance.json` liefert das Flag aus, etwa `{"state":"updating","step":"migrating"}`, sodass die Seite den Schritt nennen kann. Die Seite steht inline in `compose.yaml`, mit einer Content Security Policy, die ihren eigenen Stil und ihr eigenes Skript per Hash erlaubt. `crates/kaeso-server/tests/server/edge.rs` prüft, dass die JSON-Antworten dem entsprechen, was `ApiError` und `kaeso_codecs::dispatch::encode_error` erzeugen, und dass die Hashes stimmen.

## Tests

| Wo | Was |
| --- | --- |
| `crates/kaeso-update` | Versions-Tags, Kanäle, der Plan mit Major-Versionen, Schritten von Hand, Vorabversionen und dem Protokoll, das er braucht, das Manifest und das Protokoll |
| `crates/kaeso-server/tests/server/updates.rs` | Das Gateway gegen ein Mock-GitHub und einen Mock-Updater: bedingte Anfragen, Backoff und seine Obergrenze von einer Stunde, Manifeste, Rechte, das Audit-Log, die Sperre für ein Update und jedes Ende |
| `crates/kaeso-updater/tests/verify.rs` | Die echten Attestierungen von Kaeso 0.1.0 bestehen; ein anderes Image, ein anderer Commit, Workflow, eine andere Signatur oder ein anderer Logeintrag nicht |
| `crates/kaeso-updater/src/guard.rs` | Container, die in einem erweiternden `HostConfig`-Feld vom ersetzten abweichen, andere Namen und andere Images werden abgelehnt, ebenso ein Compose-Runner mit weiteren Einstellungen |
| `crates/kaeso-updater/tests/docker_filter.rs` | Der Filter gegen eine nachgebildete Docker-API: Jeder Aufruf eines Updates kommt unverändert durch, jeder weitere Container, Pull, jedes Netz, Volume und jede Kopie wird abgelehnt, bevor Docker ihn sieht, und Logs kommen als Strom durch |
| `crates/kaeso-updater/src/compose_cli.rs` | Der Docker-Compose-Befehl jeder Aufgabe gegen ein nachgebildetes Programm und abgelehnte Images ohne Digest |
| `crates/kaeso-updater/tests/compose_cli.rs` | Welche Dienste der letzte Schritt ersetzt: Caddy nur, wenn ein anderer läuft oder einer, der sich nicht vergleichen lässt |
| `crates/kaeso-updater/tests/engine.rs`, `server.rs` | Der Updater gegen eine nachgebildete Docker-API mit nachgebildeten Compose-Runnern: ein vollständiges Update, eine eingespielte `compose.yaml`, jede Ablehnung, Rollbacks, Runner, die nie enden, Neustarts bei jedem Schritt, das Selbstersetzen, die Zustandsdatei und die API |
| `crates/kaeso-updater/tests/beside.rs` | Der Austausch mit zwei Gateways nebeneinander: wann das alte übergibt, wie lange es Zeit hat, ein neues, das scheitert, Replikate und Neustarts mittendrin |
| `scripts/release-manifest.test.mjs` | Das Manifest, die festgelegte `compose.yaml`, ein geänderter `docker-proxy` oder `docker-filter`, `manual_since`, die neuesten Migrationen und der Commit |
| `scripts/side-by-side.test.mjs` | Welches Release `runs_beside` nennt, wenn welche gescheitert sind, und dass die geöffneten Seiten die der Konsole sind; das Skript selbst braucht Docker und läuft im Release-Workflow |
| `scripts/caddy-sources.test.mjs` | Die Prüfsumme von Caddy ändert sich mit seinen Quellen und seinem System und bleibt, wenn sich nur die Konsole ändert |
| `e2e/install` | Die Installation mit dem Profil des Updaters, der Proxy und seine Allow-List, ein Compose-Runner, der darüber eine geänderte `compose.yaml` einspielt und Gateway-Einstellungen ablehnt, die das Release ablehnt, ein abgelehnter Bind-Mount außerhalb der Installation, ein Container, der mehr verlangt als die Dienste von Kaeso, und ein Netzwerk über einem anderen Adressbereich, die `docker-filter` beide ablehnt, die Konsole, die in einem mit einem Proxy geteilten Netzwerk ersetzt wird, während Namen und Netzwerke, die die Installation dort nicht hat, abgelehnt werden, und die Antworten von Caddy in jedem Format, solange Kaeso nicht erreichbar ist |
| `apps/console` | Die Seite Updates in jedem Zustand und die Update-Seite in drei Sprachen |
