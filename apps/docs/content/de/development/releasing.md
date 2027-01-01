---
title: Releases
description: Wie Versionen und das Changelog funktionieren und wie der Maintainer ein Release erstellt, veröffentlicht und verteilt.
order: 11
---

Kaeso erscheint als Ganzes. Gateway, Konsole, die Crates von KPP und die Pakete der UI-Bibliothek teilen sich eine Version, und ein Lauf des Release-Workflows veröffentlicht sie alle. Nur der Maintainer erstellt Releases; Mitwirkende legen nie Tags oder Releases an.

Jede Woche, in der `dev` Änderungen für Nutzer und Betreiber von Kaeso hat und seine CI besteht, erscheint ein kleines Release: die nächste Vorabversion, solange eine läuft, sonst das nächste Patch-Release. Ein Release mit Breaking Change wartet auf den Maintainer.

## Versionen

Versionen folgen [Semantic Versioning](https://semver.org). Ein Release, das von Betreibern einen Schritt von Hand verlangt, etwa eine Migration, die nicht von selbst laufen kann, ist ein Major-Release. Eine Vorabversion hängt `-rc.` und ihre Nummer an, etwa `0.2.0-rc.1`. Die [App für den Mac](#die-app-für-den-mac) zählt ihre Builds aus der Version, daher lehnt **Validate** ein anderes Suffix, eine Minor- oder Patch-Version über 99 und einen Release Candidate über 98 ab. Der Git-Tag ist `v` plus Version, etwa `v0.2.0`.

Gateway und Konsole eines Releases gehören zusammen. Die `compose.yaml` des Releases legt beide Images auf diese Version und die Digests fest, die das Release gebaut hat, und die Konsole erwartet genau die Platform API ihres Gateways.

## Die Version im Repository

Die `package.json` im Wurzelverzeichnis enthält die Version, und nur ein Release ändert sie, mit `node scripts/version.mjs set <version>`. Dieser Befehl schreibt die Version in jede Datei, die sie nennen muss. Das sind die übrigen `package.json`-Dateien, die `Cargo.toml` im Wurzelverzeichnis, `Cargo.lock`, `fuzz/Cargo.lock`, die `Cargo.lock` der App für Windows und Linux, `openapi.json`, `deploy/compose.yaml`, die `Chart.yaml` des Helm-Charts, die Plattformvorlagen in `deploy/` und im Wurzelverzeichnis sowie die Manifeste der Plugins. Außerdem setzt er die Abhängigkeitszeilen in den READMEs von `kaeso-kpp` und `kaeso-codecs`. `node scripts/version.mjs files` listet sie auf.

Alles andere liest die Version, statt sie zu nennen. Eine Seite schreibt `\{{version}}`, das Gateway liest `env!("CARGO_PKG_VERSION")`, und erzeugte Dateien lesen ihre `package.json`. `node scripts/version.mjs check`, Teil von `pnpm test`, schlägt fehl, wenn die aktuelle Version irgendwo anders steht, und nennt Datei und Zeile.

## Branches

| Branch | Was er ist | Wer ihn ändert |
| --- | --- | --- |
| `dev` | Der Standard-Branch, auf dem alle Arbeit landet | Nur Pull Requests ([Pull Request mergen lassen](contributing.md#pull-request-mergen-lassen)) |
| `prod` | Der getaggte Commit des neuesten Releases oder der Commit, der gleich ein Release wird | Der Maintainer, immer als Fast-Forward |
| `hotfix/X.Y.Z` | Eine Korrektur für das neueste Release, von dessen Tag abgezweigt | Der Maintainer, der ihn nach `prod` pusht |
| `claude-plugin` | Der Commit des neuesten Releases, aus dem das Plugin-Verzeichnis von Claude das Claude-Code-Plugin liest | Der Job Tag des Release-Workflows, immer als Fast-Forward |

`dev` und `prod` lassen sich weder löschen noch per Force-Push überschreiben, nur der Maintainer kann nach `prod` pushen, und ein `v*`-Tag lässt sich weder verschieben noch löschen.

## Das Changelog

`CHANGELOG.md` folgt [Keep a Changelog](https://keepachangelog.com/de/1.1.0/), und Pull Requests ändern die Datei nie. Der Release-Workflow schreibt den Abschnitt jeder Version aus den Pull Requests, die seit dem letzten veröffentlichten Release gemergt wurden. Eine Version, die einen Tag bekam und nie veröffentlicht wurde ([Release zurückziehen](#release-zurückziehen)), gibt ihren Abschnitt an die nächste weiter, und auch ihre Schritte von Hand zählen dort. Der Titel jedes Pull Requests, wie er gemergt wurde, wird zu seiner Zeile, mit einem Link auf den Pull Request, und seine Labels bestimmen, wo die Zeile steht.

Dieser Titel ist der Betreff des Squash-Commits des Pull Requests auf `prod`, daher ändert eine Bearbeitung nach dem Merge nichts. Für einen auf andere Weise gemergten Pull Request ist es der Titel zum Zeitpunkt des Merges. Die Pull Requests eines gesperrten oder markierten Kontos liefert GitHub nicht mehr aus; die Zeile eines solchen Pull Requests entsteht dann allein aus seinem Squash-Commit, ohne Labels: Das erste Wort des Titels wählt den Abschnitt, und ein Thema hat sie nicht. Eine Zeile unter `[Unreleased]`, die ihn verlinkt, setzt ihn an die richtige Stelle; ohne sie hält ein Pull Request, den GitHub nicht per Squash gemergt hat oder dessen Nummer ein Issue ist, das Release an.

Pull Requests mit dem Label `internal` werden ausgelassen. Die Updates von Dependabot werden zu einer Zeile, „Dependencies updated“. Ein Pull Request mit dem Label `breaking` wird zusätzlich oben im Abschnitt genannt.

Um die Notizen selbst zu schreiben, setzen Sie Zeilen unter `[Unreleased]` in die `CHANGELOG.md` auf `dev`. Das Release stellt diese Zeilen an den Anfang und ergänzt eine Zeile für jeden Pull Request, den keine von ihnen als `[#42](…/pull/42)` verlinkt. Das eignet sich für ein Release, dessen Notizen mehr als Titel brauchen, und für einen Hotfix, dessen Commits keinen Pull Request haben. Eine Zeile, die eine Sicherheitsmeldung dieses Repositorys als `[GHSA-…](…/security/advisories/GHSA-…)` verlinkt, behält den Link an dem Eintrag, der aus ihr entsteht, wie den eines Pull Requests.

Hat die Umgebung `release` des Repositorys die Secrets `LOG_AI_KEY` und `RELEASE_NOTES_API_URL`, entwirft ein Modell den Abschnitt aus den gemergten Pull Requests. Der Workflow ruft es über die Kaeso-Installation des Maintainers unter dieser URL auf. Das Modell liest jeden Pull Request so, wie er gemergt wurde: Betreff und Text des Squash-Commits oder die Commits eines auf andere Weise gemergten Pull Requests, jeweils ohne HTML-Kommentare. Den Titel eines verknüpften Issues sieht es nur, wenn dessen Autor Schreibrechte im Repository hat.

Ihre Zeilen unter `[Unreleased]` übernimmt es wörtlich. Danach prüft das Modell seinen Entwurf einmal als Redakteur gegen die Pull Requests: Aussagen, die sie nicht machen, weggelassene oder zusammengelegte Bedingungen und als Breaking bezeichnete Änderungen, die von niemandem ein Handeln verlangen. Der geprüfte Entwurf gilt, wenn er jede Prüfung besteht; sonst bleibt der erste. Besteht der erste Entwurf eine Prüfung nicht oder schlägt die Anfrage fehl, greift das Release auf die Titel zurück. Um die Notizen des nächsten Releases zu sehen, ohne eine Datei zu ändern:

```bash
pnpm release:notes --dry-run --since v{{version}} --head origin/dev
```

Ein stabiles Release nach Vorabversionen seiner Version fasst deren Abschnitte zu einem zusammen, sodass seine Notizen alles seit dem letzten stabilen Release abdecken.

Das GitHub-Release beginnt mit einem Satz, zwei oder drei Highlights und den Breaking Changes. Danach listet es jeden Eintrag des Abschnitts unter seiner Überschrift, etwa **Added**, **Changed**, **Removed** oder **Fixed**. Jeder Eintrag ist eine Zeile mit seinem Thema, seinen Pull Requests und Sicherheitsmeldungen. Am Ende stehen die Mitwirkenden und Links zum vollständigen Changelog und zum Vergleich.

Den Anfang schreibt das Modell zusammen mit dem Abschnitt; ohne Modell hat das Release keine Highlights, und seine Breaking Changes sind auf ihren ersten Satz gekürzt. Die Vorschau oben gibt nach den Notizen auch das GitHub-Release aus.

### Was die Notizen enthalten dürfen

Jede Zeile der Notizen, vom Modell oder aus einem Titel, besteht diese Prüfungen:

- Keine Adressen: keine URLs, E-Mail-Adressen oder IP-Adressen.
- Keine Hostnamen außer `kaeso.app` und seinen Subdomains, `github.com/logicplanes/kaeso` und Kaesos Images unter `ghcr.io/logicplanes`. `crates.io` darf ohne Pfad vorkommen. Ein Name, der auf eine gängige Top-Level-Domain wie `.com` oder `.example` endet, zählt als Hostname, auch in Code-Spans.
- Keine Image-Referenzen außerhalb von `ghcr.io/logicplanes/`. Ein Name zählt als Image, wenn er mit einer Registry beginnt, etwa `docker.io/example/kaeso-gateway:1.4.0`, einen Digest hat, etwa `example/kaeso-gateway@sha256:…`, oder auf `FROM` oder `image:` folgt. Eine Modell-ID wie `google/gemma-4-31b-it:free` ist erlaubt.
- Keine Shell-Pipelines wie `| sh` oder `curl … | jq` und keine Download-Befehle wie `curl -fsSL` oder `wget`.
- Keine Befehle, die etwas laden, installieren oder ausführen: `docker run`, `docker pull`, `npx`, `pnpm dlx`, `npm install`, `npm i` oder `pip install`.
- Keine Anweisungen, eine Umgebungsvariable zu setzen, etwa `set KAESO_…`, `export KAESO_…` oder `KAESO_…=…`. Eine Einstellung zu nennen ist erlaubt.

Ein Entwurf, der nach einer Korrektur noch scheitert, fällt auf die Titel zurück. Ein Titel, der scheitert, hält den Job **Prepare** an und nennt den Pull Request. Schreiben Sie dafür eine Zeile unter `[Unreleased]` auf `dev`, die den Pull Request verlinkt, und starten Sie Release erneut.

### Prüfung vor dem Tag

Jeder Job, der ein Secret nutzt, ins Repository schreibt oder veröffentlicht, läuft in der Umgebung `release`, für die [App für den Mac](#die-app-für-den-mac) in `release-macos` und für die [App für Windows und Linux](#die-app-für-windows-und-linux) in `release-desktop`, und wartet daher auf die Freigabe des Maintainers. Die Freigabe von **Release notes** lässt das Modell entwerfen. **Prepare** schreibt danach das Changelog und die [MCP-Ansicht](#die-mcp-ansicht), die das Gateway enthält, [datiert die Seiten](architecture/docs-site.md#änderungsdaten) der Dokumentation und des Showcase, die sich seit dem letzten Release geändert haben, und zeigt den Abschnitt und das GitHub-Release in seiner Zusammenfassung, genau so, wie das Release sie veröffentlicht.

**Tag** wartet danach auf Ihre Freigabe, lesen Sie also zuerst die Zusammenfassung. Stimmt darin etwas nicht, lehnen Sie **Tag** ab, beheben Sie die Ursache auf `dev` und starten Sie Release erneut.

### Labels

| Label | Im Changelog |
| --- | --- |
| `added`, `changed`, `deprecated`, `removed`, `fixed`, `security` | Der Abschnitt, etwa Added. Ohne Label entscheidet das erste Wort des Titels: Add, Fix, Remove und so weiter, sonst Changed |
| `breaking` | Zusätzlich oben genannt, als Breaking Change |
| `internal` | Ausgelassen |
| `area: gateway`, `area: kpp`, `area: console`, `area: cli`, `area: desktop`, `area: ui library`, `area: documentation`, `area: self-hosting` | Das Thema innerhalb des Abschnitts. Genau ein Bereichs-Label legt es fest |

Der Workflow **Labels** setzt die Bereichs-Labels und `internal` bei jedem Push anhand der geänderten Dateien, nach `.github/labeler.yml`. Für einen Pull Request aus einem Fork läuft er nicht; dessen Labels setzt der Maintainer. Ein von Hand gesetztes Label hält bis zum nächsten Push. Der Maintainer setzt das Typ-Label, wenn das erste Wort des Titels nicht den richtigen Abschnitt wählt, und `breaking`, wenn Betreiber für ein Upgrade etwas ändern müssen.

## Release erstellen

1. Prüfen Sie, dass `dev` bereit ist: CI ist grün, jeder gemergte Pull Request hat die Labels, die seine Zeile braucht, und die Prüfungen unter [Bevor eine Änderung fertig ist](testing.md#bevor-eine-änderung-fertig-ist) bestehen.
2. Aktualisieren Sie die Modelldaten, damit eine frische Installation mit aktuellen Modellen und Preisen startet, und mergen Sie das Ergebnis über einen Pull Request nach `dev`:

   ```bash
   cargo xtask kpmr
   ```

3. Pushen Sie `dev` als Fast-Forward nach `prod`:

   ```bash
   git switch dev
   git pull --ff-only
   git push origin dev:prod
   ```

4. Starten Sie den Release-Workflow auf `prod` mit der Version. Setzen Sie in den Eingaben des Workflows **manual**, wenn das Release Schritte von Hand braucht, damit der Updater es nie installiert. Eine Änderung am Dienst `docker-proxy` oder `docker-filter`, am Volume `docker_filter` oder am Netz `docker` macht ein Release von selbst manuell. Setzen Sie **manual** auch, wenn `docker-filter` mehr erlauben muss als bisher, da Installationen den Filter behalten, den der Installer gestartet hat:

   ```bash
   gh workflow run release.yml --repo logicplanes/kaeso --ref prod \
     -f version=0.2.0
   ```

   Geben Sie die Jobs des Laufs frei, sobald sie warten. Bevor Sie **Tag** freigeben, lesen Sie die Notizen in der Zusammenfassung von **Prepare** ([Prüfung vor dem Tag](#prüfung-vor-dem-tag)).

5. Bringen Sie das Release nach `dev` und `prod`. Der Job **Tag** des Laufs versucht, `prod` per Fast-Forward auf den Release-Commit zu bringen, und der Job **Sync dev** versucht, das Release nach `dev` zu mergen. Ihre Tokens kommen an den Regeln der beiden Branches nicht vorbei. Beide enden deshalb meist mit einer Warnung und zeigen den Befehl, den Sie ausführen. Pushen Sie von Hand, was Ihre Ausnahme von den Regeln erlaubt:

   ```bash
   git fetch origin --tags
   git push origin v0.2.0^{commit}:refs/heads/prod
   git switch dev
   git pull --ff-only
   git merge --no-ff -m "Merge release 0.2.0 into dev" v0.2.0
   git push origin dev
   ```

   Das Plugin-Verzeichnis auf claude.ai liest das Claude-Code-Plugin aus `claude-plugin`. Nur der Job Tag bewegt diesen Branch, jeweils auf den Release-Commit. Das Verzeichnis prüft deshalb jede Version einmal. Im Entwicklerportal des Verzeichnisses bleibt **Tracked branch or tag** des Plugins auf `claude-plugin`.

6. Verteilen Sie die Websites vom Tag des Releases ([Websites verteilen](#websites-verteilen)).

Bricht der Lauf ab, weil `prod` das letzte Release noch nicht hat, mergen Sie dessen Tag wie in Schritt 5 nach `dev` und wiederholen Sie Schritt 3. Schlägt ein Veröffentlichungs-Job fehl, starten Sie die fehlgeschlagenen Jobs des Laufs neu. Jeder überspringt, was schon veröffentlicht ist, und der Job für das GitHub-Release ersetzt Assets und Notizen eines Releases, das er schon angelegt hat.

Ein Release veröffentlicht:

| Wo | Was |
| --- | --- |
| GitHub-Releases | `vX.Y.Z` mit seinen Notizen, `compose.yaml`, `install.sh`, `kaeso.example.toml`, `env.example`, `release.json`, dem Helm-Chart, den npm-Tarballs, den `.crate`-Dateien, den [aufgezeichneten Profilen](#das-profil-des-gateways), mit denen die Images des Gateways gebaut sind, der [App für den Mac](#die-app-für-den-mac), der [App für Windows und Linux](#die-app-für-windows-und-linux) und dem [Befehl `kaeso`](#der-befehl-kaeso) |
| GitHub Container Registry | `kaeso-gateway`, `kaeso-console` und `kaeso-updater` für `linux/amd64` und `linux/arm64`, mit Build-Provenienz und einer Software-Stückliste (SBOM), und das Helm-Chart als `charts/kaeso` mit Build-Provenienz ([Kubernetes](../self-hosting/platforms/kubernetes.md)) |
| crates.io | `kaeso-kpp` und `kaeso-codecs` |
| npm | `@logicplanes/kaeso-ui` und `@logicplanes/kaeso-tokens` |
| Amazon S3 | `deploy/aws/quick-server.yaml` und `managed.yaml` unter `https://kaeso-cloudformation.s3.amazonaws.com/vX.Y.Z/` und, bei stabilen Releases, `latest/`, das der Knopf „Auf AWS starten“ öffnet ([AWS](../self-hosting/platforms/aws.md)) |

Nach der Veröffentlichung kann ein stabiles Release gegen das Release davor gemessen werden; die Ergebnisse erscheinen dann im Repository [kaeso-benchmarks](https://github.com/logicplanes/kaeso-benchmarks) ([Release-Benchmark](benchmark.md#release-benchmark)).

Images bekommen die Version als Tag und bei stabilen Releases außerdem `MAJOR.MINOR`, `latest` und ab 1.0.0 `MAJOR`.

### Saubere Builds

Release-Jobs stellen keinen Cache wieder her, den ein anderer Lauf geschrieben haben könnte. Die Images bauen mit `no-cache`, pnpm und Cargo beginnen mit einem leeren Speicher; die App für Windows und Linux baut die UI-Bibliothek selbst, statt sie wiederherzustellen. `scripts/release-caches.test.mjs` prüft das für jeden Release-Job. Die npm-Pakete werden aus einer Installation ohne Lifecycle-Skripte gepackt. Der Job **crates.io build** packt und kompiliert `kaeso-kpp` und `kaeso-codecs` ohne Veröffentlichungstoken. Erst der Job **crates.io** hält das Token und lädt sie mit `cargo publish --no-verify` hoch, sodass er kein Build-Skript ausführt.

### Das Profil des Gateways

Die Images `kaeso-gateway` eines Releases werden mit einem aufgezeichneten Profil gebaut (profilgesteuerte Optimierung): Der Compiler erfährt aus einem Lauf, welchen Code Anfragen durchlaufen, und legt ihn entsprechend im Programm ab. Was Kaeso tut, bleibt gleich. Jeder andere Build, etwa `docker build` aus einem Checkout oder die Images eines Pull Requests, kommt ohne Profil aus.

- **Für jedes Release aufgezeichnet.** Ein Profil passt nur zu dem Quellcode, der Version, dem Compiler und der Architektur, mit denen es aufgezeichnet wurde. Deshalb liegt keines im Repository. Die Jobs **Gateway profile** zeichnen je eines nativ auf amd64 und auf arm64 auf, neben **Checks**, und ohne sie wird nichts getaggt.
- **Die Aufzeichnung.** `scripts/record-gateway-profile.sh` baut ein Gateway, das mitzählt, was es ausführt, stellt es vor den Mock-Anbieter und schickt ihm die Anfragen aus `crates/kaeso-bench/src/workload.rs`: OpenAI Chat Completions, OpenAI Responses, Anthropic Messages und Gemini mit und ohne Streaming, Übersetzungen zwischen ihnen, Tool-Aufrufe, lange Sitzungen, Embeddings, Sprachausgabe, Alias-Routen, Limits, Guardrails und das MCP-Portal, mit Anfrageprotokollen und TLS zum Anbieter und noch einmal ohne beides. Sie bricht bei der ersten fehlgeschlagenen Anfrage ab, und auch dann, wenn ein Guardrail, die Maskierung, der MCP-Server oder das Anfrageprotokoll nichts davon gesehen hat. Einige Arten wie Reranking und Bilder fehlen mit Absicht: An ihnen prüft der nächtliche Probelauf, dass Anfragen, die in der Aufzeichnung nicht vorkamen, nicht langsamer werden. Die Jobs bekommen keine Secrets und dürfen nichts schreiben, und das Netzwerk des aufgezeichneten Gateways hat keinen Weg nach außen.
- **Ein Profil, das nicht passt, hält das Release an.** Der Compiler selbst warnt nur. `deploy/gateway-profile.sh` lehnt ein fehlendes oder leeres Profil ab, eines mit einer anderen Prüfsumme und eines, das für einen anderen Quellcode, Compiler, eine andere Architektur oder ein anderes Cargo-Profil aufgezeichnet wurde. Nach dem Build lehnt es das Gateway ab, wenn der Compiler nicht mindestens 95 % der Funktionen gefunden hat, die in der Aufzeichnung liefen.
- **Jede Nacht ausprobiert.** Der Workflow **Gateway trial** macht all das auf beiden Architekturen, ohne etwas zu veröffentlichen, vergleicht das Gateway mit einem ohne Profil gebauten und führt die End-to-End-Tests gegen sein Image aus. Er läuft auch bei Pull Requests, die die Aufzeichnung oder den Bau der Images ändern, und `gh workflow run gateway-trial.yml --ref dev` startet ihn von Hand.

Ein Release enthält beide Profile als `kaeso-gateway-profile-amd64.tar.zst` und `kaeso-gateway-profile-arm64.tar.zst`, jeweils mit einer `gateway-profile.txt`, die Quellcode, Compiler und SHA-256 nennt. Damit können Sie das Image des Releases selbst bauen:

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

### Commits und Attestierungen

Der Lauf beginnt auf dem Commit von `prod`. Ändert sich die Version, committet der Job Tag darauf `Release X.Y.Z` und taggt diesen Commit als `vX.Y.Z`. Der Release-Commit ändert nur `CHANGELOG.md`, die Daten der Seiten in `apps/docs/lastmod.json` und `apps/showcase/lastmod.json`, die [MCP-Ansicht](#die-mcp-ansicht) und die Dateien, die `node scripts/version.mjs files` auflistet. Vor dem Commit prüft der Job Tag, dass die Ansicht die ist, die ein anderer Job gebaut hat, und dass die übrigen Änderungen außer `CHANGELOG.md` und den Daten der Seiten dem entsprechen, was `node scripts/version.mjs set` in einem eigenen Job schreibt.

Der Job Tag pusht den Tag und bringt `prod` danach per Fast-Forward auf den Release-Commit, oder er überlässt Ihnen diesen Push in Schritt 5. Außerdem bringt er `claude-plugin` per Fast-Forward auf den Release-Commit oder zeigt in seiner Zusammenfassung den Befehl dafür. Jedes Image, jedes Paket und jedes Asset wird aus dem Tag gebaut.

`gh attestation verify` und der Updater prüfen die Attestierungen der Images und von `release.json`. Sie nennen den Commit, auf dem der Lauf begann, denn GitHub signiert sie für den Lauf, und `release.json` nennt denselben Commit. Die Build-Provenienz in jedem Image, die BuildKit schreibt, nennt den Commit des Tags als Quelle. Der Commit des Tags ist also der attestierte Commit oder ein Release-Commit direkt darauf, der nur Version und Changelog ändert.

### Releases signieren

Der Job für das GitHub-Release signiert `release.json` mit jedem Schlüssel in `crates/kaeso-update/data/release-keys.txt` und hängt die Signaturen als `release.json.sig` an (`scripts/release-signature.mjs`). Jede Zeile der Liste ist `<key id>:<base64 Ed25519 key>` oder `<key id>:ml-dsa-87:<base64 ML-DSA-87 key>`, und die privaten Schlüssel sind das Secret `KAESO_RELEASE_SIGNING_KEYS` der Umgebung release, in PEM. Der Job bricht ab, wenn dem Secret der private Schlüssel eines genannten Schlüssels fehlt, damit kein Release ohne eine Signatur erscheint, die Updater verlangen. Updater, in die ein Schlüssel der Liste eingebaut ist, lehnen ein `release.json` ohne gültige Signatur jedes Schlüssels ab; solange die Liste leer ist, signiert der Job nichts.

Erzeugen Sie ein Schlüsselpaar, halten Sie die private Datei aus dem Repository heraus und legen Sie sie ins Secret:

```bash
node scripts/release-signature.mjs keygen kaeso-release-1 ~/kaeso-release-1.pem
gh secret set KAESO_RELEASE_SIGNING_KEYS --env release --repo logicplanes/kaeso < ~/kaeso-release-1.pem
```

Der Befehl gibt die beiden Zeilen der öffentlichen Schlüssel für `release-keys.txt` aus. Fügen Sie sie per Pull Request hinzu und setzen Sie das Secret vor dem nächsten Release, das die ersten Updater mit den Schlüsseln dann prüfen.

## Die MCP-Ansicht

`crates/kaeso-server/assets/mcp-stats.html` ist die Seite, in der der MCP-Server von Kaeso seine Nutzungsstatistik zeigt: ein einziges Dokument, gebaut aus `apps/mcp-views` und der UI-Bibliothek. Das Gateway übernimmt sie, wie sie ist, daher braucht `cargo build` kein Node.js.

Nur ein Release schreibt sie. Fast jede Änderung an der UI-Bibliothek ergibt eine andere Seite; Pull Requests, die jeweils ihre eigene mitbrächten, gerieten daher immer in Konflikt. **Prepare** baut die Seite aus den Quellen des Release, und **Check the MCP view** tut es unabhängig davon noch einmal. **Tag** macht nur weiter, wenn beide Byte für Byte gleich sind; das Gateway eines Release, auch eines Vorab-Release, enthält also immer die Seite seiner eigenen Quellen.

Zwischen zwei Releases zeigt ein aus `dev` gebautes Gateway die Seite des letzten Release. CI baut und prüft die neue trotzdem für jeden Pull Request, sagt in der Zusammenfassung von **TypeScript build**, ob sich die beiden unterscheiden, und lehnt einen Pull Request ab, der die Datei ändert. Um Ihre Seite in einem Gateway auszuprobieren, führen Sie `pnpm --filter kaeso-mcp-views build` und `pnpm --filter kaeso-mcp-views embed` aus, und nehmen Sie die Datei vor dem Commit zurück.

## Die App für den Mac

Der Job **App for Mac** des Release-Workflows baut die [Kaeso-App für den Mac](../console/desktop-app.md) aus dem Tag auf einem macOS-Runner, mit `apps/desktop/scripts/package.sh`. Die App bringt den [Befehl `kaeso`](#der-befehl-kaeso) mit, daher wartet der Job auf die **CLI**-Jobs und legt ihre beiden Archive für macOS als eine Datei für beide Prozessoren hinein (`apps/desktop/scripts/command.sh`). Er signiert die App mit einer Developer ID und der gehärteten Laufzeitumgebung, lässt sie von Apple notarisieren und heftet das Ticket an die App und an `Kaeso-X.Y.Z.dmg`. Bei einem stabilen Release signiert `apps/desktop/scripts/appcast.sh` danach das Disk-Image für Sparkle, den Updater der App, und schreibt `appcast.xml` mit den Release-Notizen des GitHub-Releases, die die App allen zeigt, die vor einem Update gefragt werden möchten. **Attest the app for Mac** hält die Build-Provenienz des Disk-Images fest, und **GitHub release** wartet auf beide Jobs und legt das Disk-Image und `appcast.xml` mit allem anderen ins Release: Ein veröffentlichtes Release nimmt keine Dateien mehr an.

Installierte Apps lesen `appcast.xml` aus dem neuesten Release, und das ist nie eine Vorabversion. Eine Vorabversion bekommt ihr Disk-Image ohne `appcast.xml`, daher bietet keine App sie als Update an. Ein stabiles Release, das ohne die App erscheint, behält die `appcast.xml` des Releases davor. So finden installierte Apps immer ihren Feed.

Vorher läuft der Job **Signing secrets of the app for Mac** auf Ubuntu. Solange ein Secret oder die Variable unten fehlt, nennt er sie in seiner Zusammenfassung, **App for Mac** wird übersprungen, ohne auf einen macOS-Runner zu warten, und das Release erscheint ohne die App. Beide Jobs laufen in der Umgebung `release-macos`, daher fragt ein Release mit der App zweimal nach einer Freigabe. Scheitert der Build der App oder notarisiert Apple sie nicht, wird nichts veröffentlicht: Führen Sie die fehlgeschlagenen Jobs erneut aus.

Um eine anderswo signierte und notarisierte App auszuliefern, legen Sie `Kaeso-X.Y.Z.dmg` und ihre `appcast.xml` vor dem Release-Lauf in ein Entwurfs-Release `vX.Y.Z`. **GitHub release** fügt seine Dateien dem Entwurf hinzu, behält dessen `appcast.xml` und veröffentlicht ihn. Ein so hinzugefügtes Disk-Image hat keine Build-Provenienz des Workflows:

```bash
gh release create v0.2.0 --repo logicplanes/kaeso --draft --title "Kaeso 0.2.0" Kaeso-0.2.0.dmg appcast.xml
```

### Release der App einrichten

Das tun Sie einmal, auf einem Mac mit dem Zertifikat „Developer ID Application“ des Apple-Developer-Teams:

1. Legen Sie in den **Settings** › **Environments** des Repositorys `release-macos` an, mit Ihnen als nötigem Prüfer und `prod` als einzigem Deployment-Branch.
2. Exportieren Sie das Zertifikat mit seinem privaten Schlüssel aus der Schlüsselbundverwaltung als `.p12`-Datei mit Passwort. Speichern Sie Datei und Passwort und löschen Sie dann die Datei:

   ```bash
   base64 -i developer-id.p12 | gh secret set MACOS_CERTIFICATE_P12 --env release-macos --repo logicplanes/kaeso
   gh secret set MACOS_CERTIFICATE_PASSWORD --env release-macos --repo logicplanes/kaeso
   rm developer-id.p12
   ```

3. Legen Sie in App Store Connect unter **Benutzer und Zugriff** › **Integrationen** einen Team-API-Schlüssel mit der Rolle **Entwickler** an. Speichern Sie die heruntergeladene `.p8`-Datei, ihre Schlüssel-ID und die Aussteller-ID über der Liste der Schlüssel:

   ```bash
   base64 -i AuthKey_ABC123DEF4.p8 | gh secret set APPLE_API_KEY_P8 --env release-macos --repo logicplanes/kaeso
   gh secret set APPLE_API_KEY_ID --env release-macos --repo logicplanes/kaeso --body ABC123DEF4
   gh secret set APPLE_API_ISSUER_ID --env release-macos --repo logicplanes/kaeso
   ```

4. Laden Sie das Sparkle-Release, das `exactVersion` in `apps/desktop/project.yml` nennt, aus den [Releases von Sparkle](https://github.com/sparkle-project/Sparkle/releases) und entpacken Sie es. Erzeugen Sie in seinem Ordner das Schlüsselpaar für Updates. `generate_keys` behält den privaten Schlüssel in Ihrem Anmeldeschlüsselbund und gibt den öffentlichen Schlüssel aus:

   ```bash
   ./bin/generate_keys --account kaeso
   ```

5. Speichern Sie den privaten Schlüssel als Secret und den öffentlichen als Variable des Repositorys, der jede danach gebaute App vertraut:

   ```bash
   ./bin/generate_keys --account kaeso -x sparkle-private-key
   gh secret set SPARKLE_PRIVATE_KEY --env release-macos --repo logicplanes/kaeso < sparkle-private-key
   rm sparkle-private-key
   ./bin/generate_keys --account kaeso -p | gh variable set KAESO_SPARKLE_PUBLIC_KEY --repo logicplanes/kaeso
   ```

> [!IMPORTANT]
> Sichern Sie den privaten Schlüssel aus Ihrem Schlüsselbund. Installierte Apps nehmen nur Updates an, die mit ihm signiert sind: Ohne ihn bleibt jede Kopie auf ihrer Version, bis die Leute die App neu laden.

`appcast.sh` schreibt kein `appcast.xml`, wenn sich die Signatur nicht mit `KAESO_SPARKLE_PUBLIC_KEY` prüfen lässt. Ein Schlüsselpaar, das nicht zusammenpasst, stoppt also den Job, statt installierte Apps zu erreichen.

### Disk-Image eines Release prüfen

Laden Sie das Disk-Image herunter und prüfen Sie, dass Gatekeeper es annimmt, dass sein Notarisierungsticket angeheftet ist und dass dieser Workflow es gebaut hat:

```bash
gh release download v0.2.0 --repo logicplanes/kaeso --pattern 'Kaeso-*.dmg'
spctl -a -vv -t open --context context:primary-signature Kaeso-0.2.0.dmg
xcrun stapler validate Kaeso-0.2.0.dmg
gh attestation verify Kaeso-0.2.0.dmg --repo logicplanes/kaeso
```

`spctl` antwortet mit `accepted` und `source=Notarized Developer ID`. Öffnen Sie das Disk-Image und prüfen Sie die App darin auf dieselbe Weise:

```bash
spctl -a -vv /Volumes/Kaeso/Kaeso.app
xcrun stapler validate /Volumes/Kaeso/Kaeso.app
```

`apps/desktop/scripts/package.sh` ohne Einstellungen baut dasselbe Disk-Image auf Ihrem Mac, ad hoc signiert und nicht notarisiert. Den Befehl `kaeso` baut es aus dem Checkout, nur für den Prozessor dieses Macs; `KAESO_CLI` nennt stattdessen einen Ordner mit den Archiven eines Release. `--help` listet seine Einstellungen.

## Die App für Windows und Linux

Die Jobs **App for Linux** und **App for Windows** des Release-Workflows bauen die [Kaeso-App für Windows und Linux](../console/desktop-app-windows-linux.md) aus dem Tag: ein deb, ein rpm und ein AppImage für x86_64 und für aarch64 unter Ubuntu 22.04 und das Installationsprogramm für x86_64 unter Windows. Jedes Paket heißt `Kaeso-X.Y.Z-<System>-<Architektur>`, etwa `Kaeso-X.Y.Z-linux-x86_64.deb` oder `Kaeso-X.Y.Z-windows-x86_64-setup.exe`, und hat seine Signatur neben sich, in einer Datei gleichen Namens mit der Endung `.sig`.

Jedes Paket enthält den [Befehl `kaeso`](#der-befehl-kaeso) desselben Releases, mit dem die App Kaeso auf dem Computer installiert und startet. Diese Jobs warten deshalb auf die Jobs unter **CLI**, prüfen das dort gebaute Archiv gegen `kaeso-checksums.txt` und legen den Befehl daraus in das Paket (`scripts/desktop-command.mjs`): unter Linux die statische Fassung, damit er auch aus einem AppImage läuft.

**Attest the app for Windows and Linux** hält die Build-Herkunft jedes Pakets fest. Bei einem stabilen Release schreibt **GitHub release** die Datei `desktop-update.json`, die die Version und für jedes System, jede Architektur und jede Paketart Adresse und Signatur nennt und die Release-Notizen des GitHub-Releases enthält, die die App zeigt, bevor sie fragt, ob sie installieren soll (`scripts/desktop-update.mjs`). Der Job legt die Pakete, ihre Signaturen und diese Datei auf das Release.

Installierte Apps lesen `desktop-update.json` vom neuesten Release, und das ist eine Vorabversion nie. Eine Vorabversion bekommt ihre Pakete ohne die Datei, sodass keine App sie als Update anbietet. Ein stabiles Release ohne die App behält die `desktop-update.json` des Release davor.

Die Jobs laufen in der Umgebung `release-desktop`. Solange das Secret oder die Variable unten fehlt, nennen sie beide nur in ihrer Zusammenfassung, und das Release erscheint ohne die App. Das Windows-Installationsprogramm hat kein Codesignatur-Zertifikat, daher warnt SmartScreen womöglich, wenn jemand es öffnet.

Das AppImage enthält GTK und WebKitGTK, die unter der LGPL stehen ([Lizenzen](contributing.md#die-app-für-windows-und-linux)).

### Updates der App einrichten

Tun Sie dies einmal:

1. Legen Sie unter **Settings** › **Environments** des Repositorys `release-desktop` an, mit sich selbst als erforderlichem Reviewer und `prod` als einzigem Deployment-Branch.
2. Erzeugen Sie das Schlüsselpaar für Updates, mit einem Passwort. Der Befehl schreibt den privaten Schlüssel nach `kaeso-desktop.key` und den öffentlichen nach `kaeso-desktop.key.pub`:

   ```bash
   pnpm --filter kaeso-desktop app signer generate --write-keys kaeso-desktop.key
   ```

3. Speichern Sie den privaten Schlüssel und sein Passwort als Secrets und den öffentlichen Schlüssel als Repository-Variable, der jede von da an gebaute App vertraut. Entfernen Sie den privaten Schlüssel danach von diesem Computer:

   ```bash
   gh secret set TAURI_SIGNING_PRIVATE_KEY --env release-desktop --repo logicplanes/kaeso < kaeso-desktop.key
   gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD --env release-desktop --repo logicplanes/kaeso
   gh variable set KAESO_UPDATER_PUBLIC_KEY --repo logicplanes/kaeso < kaeso-desktop.key.pub
   ```

> [!IMPORTANT]
> Sichern Sie den privaten Schlüssel und sein Passwort. Installierte Apps nehmen nur Updates an, die damit signiert sind: Ohne ihn bleibt jede Kopie auf ihrer Version, bis die App neu heruntergeladen wird.

### Pakete eines Release prüfen

Laden Sie ein Paket herunter und prüfen Sie, dass dieser Workflow es gebaut hat:

```bash
gh release download v0.2.0 --repo logicplanes/kaeso --pattern 'Kaeso-*-linux-x86_64.deb'
gh attestation verify Kaeso-0.2.0-linux-x86_64.deb --repo logicplanes/kaeso
```

`pnpm --filter kaeso-desktop app build` baut dieselben Pakete auf Ihrem Computer, ohne den Update-Schlüssel, sodass sie sich nie selbst aktualisieren.

## Der Befehl kaeso

Die **CLI**-Jobs des Release-Workflows bauen den [Befehl `kaeso`](../cli/install.md) aus dem Tag für acht Ziele, jedes auf einem Runner mit dessen System und Prozessor: macOS und Windows für `aarch64` und `x86_64`, und Linux für beide mit glibc auf Ubuntu 22.04 und als statischen musl-Build. Jeder Job packt `kaeso-X.Y.Z-<Ziel>.tar.gz`, für Windows `.zip`, mit dem Befehl, seinen Vervollständigungen, seinen Handbuchseiten und der Lizenz (`scripts/cli-release.mjs`). Aus den statischen Builds entstehen außerdem `kaeso-cli-X.Y.Z-linux-<Architektur>.deb` und `.rpm`.

Bevor ein Job sein Archiv hochlädt, installiert er es mit dem Installationsprogramm und aktualisiert es mit `kaeso upgrade`, beides aus einer Kopie des Release auf dem Runner. CI führt dieselben Jobs für einen Pull Request aus, der den Befehl ändert; ein Release ist also nie der erste Build eines Ziels. Für jedes System baut CI ein Archiv; die für die anderen Prozessoren kommen dazu, wenn sich eine Abhängigkeit, der Build oder das Packen ändert, denn nur diese Teile können sich zwischen Prozessoren unterscheiden, und bei jedem Lauf auf `dev`. Das Archiv für Macs mit Apple-Prozessor wird dabei nur kompiliert; gebaut und ausgeführt wird es auf einem solchen Mac vom Workflow **Arm Macs** auf `dev`.

Ein Release wartet zweimal auf einen Mac mit Apple-Prozessor: in **Checks** für dieses Archiv und die Tests der [App für den Mac](#die-app-für-den-mac), und nach **Tag** für das Archiv und die App, die es veröffentlicht. Vor **Tag** ist noch nichts veröffentlicht. Danach sind die Images, die npm-Pakete und die Crates schon da, das GitHub-Release aber wartet, daher wird die neue Version noch keiner Installation angeboten. [Unstarted jobs](testing.md#continuous-integration) startet einen Job, der keine Maschine bekommen hat, erneut.

**kaeso downloads** schreibt danach `kaeso-checksums.txt`, die SHA-256 jedes Archivs und Pakets, und fügt die Installationsprogramme als `install-cli.sh` und `install-cli.ps1` hinzu. **Attest the CLI** hält die Build-Herkunft von allen fest. **GitHub release** signiert `kaeso-checksums.txt` wie `release.json` ([Releases signieren](#releases-signieren)) und legt alles auf das Release. Die Installationsprogramme und `kaeso upgrade` lesen `kaeso-checksums.txt` aus dem neuesten Release, was eine Vorabversion nie ist.

### Die Paketmanifeste veröffentlichen

Ein Release enthält `kaeso-cli-X.Y.Z-package-manifests.tar.gz`: eine Homebrew-Formel, ein Scoop-Manifest und die winget-Manifeste von `Logicplanes.KaesoCLI`, aus den Vorlagen in `crates/kaeso-cli/packaging` mit den Adressen und Prüfsummen des Release gefüllt. Der Workflow veröffentlicht keines davon. Um ein Release über einen Paketmanager anzubieten, laden Sie das Archiv herunter und legen Sie seine Dateien dorthin, wo dieser Manager sie liest:

```bash
gh release download v0.2.0 --repo logicplanes/kaeso --pattern 'kaeso-cli-*-package-manifests.tar.gz'
tar -xzf kaeso-cli-0.2.0-package-manifests.tar.gz
```

- `homebrew/kaeso.rb` gehört in den Ordner `Formula` eines Taps.
- `scoop/kaeso.json` gehört in den Ordner `bucket` eines Buckets.
- Die Dateien in `winget` gehören nach `manifests/l/Logicplanes/KaesoCLI/0.2.0` eines Pull Requests an `microsoft/winget-pkgs`.

`kaeso upgrade` rührt einen Befehl nicht an, den einer von ihnen installiert hat, und nennt die Aktualisierung des Managers.

### Den Befehl eines Release prüfen

Laden Sie ein Archiv herunter und prüfen Sie, dass dieser Workflow es gebaut hat:

```bash
gh release download v0.2.0 --repo logicplanes/kaeso --pattern 'kaeso-0.2.0-x86_64-unknown-linux-gnu.tar.gz'
gh attestation verify kaeso-0.2.0-x86_64-unknown-linux-gnu.tar.gz --repo logicplanes/kaeso
```

## Vorabversion erstellen

Starten Sie den Release-Workflow auf `prod` mit einer Version wie `0.2.0-rc.1`. Eine Vorabversion bekommt auf npm den Tag `next` und als Image-Tag nur ihre Version, und GitHub markiert sie nie als neuestes Release. Die Websites danach zu verteilen ist optional.

## Hotfix erstellen

Ein Hotfix korrigiert das neueste Release ohne das, was sich seitdem auf `dev` gesammelt hat. Er funktioniert, solange `prod` nicht über den Tag dieses Releases hinaus ist.

1. Zweigen Sie vom Tag des Releases ab:

   ```bash
   git fetch origin --tags
   git switch -c hotfix/0.2.1 v0.2.0
   ```

2. Beheben Sie den Fehler mit einem Test, der ihn zeigt, und setzen Sie eine Zeile unter `[Unreleased]` in die `CHANGELOG.md`. Diese Zeile ist das Changelog des Hotfixes.
3. Pushen Sie den Branch nach `prod`:

   ```bash
   git push origin hotfix/0.2.1:prod
   ```

4. Starten Sie den Release-Workflow auf `prod` mit der Version des Hotfixes.
5. Bringen Sie den Hotfix nach `dev`, wie unter [Release erstellen](#release-erstellen). Gibt es einen Konflikt in `CHANGELOG.md`, behalten Sie die Zeilen von `dev` unter `[Unreleased]` und den Abschnitt des Hotfixes darunter.

## Release zurückziehen

Zeigt sich ein Fehler, nachdem Sie ein Release gestartet haben, halten Sie den Lauf an: Brechen Sie ihn ab, oder lehnen Sie den Job ab, der wartet. Installationen, die Apps und die Installer erfahren von einer Version nur durch ihr GitHub-Release, und das veröffentlicht ein Lauf zuletzt. Ein Release, das vorher angehalten wurde, bekommt also keine von ihnen. Was schon öffentlich ist, bleibt, denn jemand kann es haben: Löschen oder verschieben Sie nie einen Tag, und ersetzen Sie nie ein Image oder ein Paket.

| Angehalten | Schon öffentlich | Nächste Nummer |
| --- | --- | --- |
| Bevor **Tag** lief | Nichts | Dieselbe |
| Nach **Tag** | Der Tag, mit dem Release-Commit auf `prod` und `claude-plugin` | Die nächste |
| Nach den Images, den Paketen oder den Vorlagen | Auch diese, und `latest` zeigt auf sie: bei den Images samt `MAJOR.MINOR`, auf npm und in den Vorlagen, die der Button „Launch on AWS“ öffnet | Die nächste |
| Nach **GitHub release** | Alles, und Installationen können damit laufen. Ziehen Sie es nicht zurück, sondern machen Sie einen [Hotfix](#hotfix-erstellen) | Die nächste |

Nach **Tag**:

1. Mergen Sie den Tag in `dev` wie in Schritt 5 von [Release erstellen](#release-erstellen). Sonst hält das nächste Release in **Validate** an.
2. Beheben Sie den Fehler auf `dev`, und machen Sie bald das nächste Release, denn nur das bewegt jedes `latest` weiter. Dauert es länger als einen Tag, stellen Sie die Images und npm auf die letzte veröffentlichte Version zurück, etwa 0.2.0:

   ```bash
   for image in gateway console updater; do
     docker buildx imagetools create -t "ghcr.io/logicplanes/kaeso-$image:latest" "ghcr.io/logicplanes/kaeso-$image:0.2.0"
   done
   npm dist-tag add @logicplanes/kaeso-tokens@0.2.0 latest
   npm dist-tag add @logicplanes/kaeso-ui@0.2.0 latest
   ```

3. Steckt der Fehler in einem Paket selbst, warnen Sie alle, die es haben: mit `npm deprecate` auf npm und mit `cargo yank` auf crates.io.

Den Rest macht das nächste Release: Seine Notizen enthalten alles seit dem letzten veröffentlichten Release, und ein Schritt von Hand aus dem zurückgezogenen zählt weiter. Um öffentlich zu sagen, dass eine Version zurückgezogen wurde, geben Sie ihrem Tag ein GitHub-Release, das als Vorabversion markiert ist, mit einem Satz zum Grund und ohne Dateien. Sie gilt weiter als zurückgezogen.

## Websites verteilen

Die Dokumentation unter docs.kaeso.app und der Showcase unter ui.kaeso.app sind statische Websites, gebaut vom Tag eines Releases:

```bash
git fetch origin --tags
git checkout v0.2.0
pnpm install --frozen-lockfile && pnpm build:packages
pnpm --filter kaeso-docs build
pnpm --filter kaeso-showcase build
```

Der Build der Dokumentation liest die Zahl der Sterne von logicplanes/kaeso für ihre Seitenleiste aus der API von GitHub. Setzen Sie `GITHUB_TOKEN`, damit das Limit von GitHub mit 60 Anfragen pro Stunde nicht gilt; ohne Antwort zeigt die Website keine Zahl.

Laden Sie `apps/docs/dist` und `apps/showcase/dist` unverändert hoch. Sie enthalten jede Seite in jeder Sprache, `robots.txt`, `sitemap.xml` und eine `404.html` pro Sprache. Der Host muss `/console` mit `console.html` beantworten und eine unbekannte Adresse mit der `404.html` ihrer Sprache.

### Content Security Policy

Jeder Build schreibt die Richtlinie seiner Website als `<meta>`-Tag in jede Seite sowie in `csp.txt` und `_headers`. Senden Sie sie außerdem als Header `Content-Security-Policy`, denn nur der Header kann `frame-ancestors 'none'` hinzufügen. Der Header der Dokumentation ändert sich nie:

```text
default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self' data:; font-src 'self'; connect-src 'self'; object-src 'none'; base-uri 'self'; form-action 'self'; frame-ancestors 'none'
```

Die Richtlinie des Showcases nennt einen Hash für jedes seiner Inline-Skripte und -Stile; die Hashes ändern sich mit ihnen. Nehmen Sie seinen Header aus der `csp.txt` des Builds, den Sie verteilen.
