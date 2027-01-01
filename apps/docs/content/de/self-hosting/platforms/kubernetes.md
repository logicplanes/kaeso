---
title: Kubernetes
description: Kaeso mit seinem Helm-Chart auf Kubernetes, mit eigenem PostgreSQL, ClickHouse und Valkey oder mitgelieferten zum Ausprobieren.
order: 11
---

Das Helm-Chart in `deploy/helm/kaeso` betreibt Gateway und Konsole auf einem Kubernetes-Cluster. Jedes Release veröffentlicht es neben den Images als `oci://ghcr.io/logicplanes/charts/kaeso`, mit derselben signierten Herkunft, und pinnt es auf die Images dieses Releases.

```mermaid
flowchart LR
  accTitle: Kaeso auf Kubernetes
  accDescr: Apps und Browser erreichen das Ingress oder Gateway des Clusters über TLS. Es schickt die APIs, den MCP-Server und dessen Anmeldung an das Gateway-Deployment und jeden anderen Pfad an das Konsolen-Deployment. Ein Migrations-Job läuft, bevor eine Installation oder ein Upgrade die Gateways erreicht, oder danach, wenn sie ein mitgeliefertes PostgreSQL oder ClickHouse startet. Die Gateways nutzen PostgreSQL, Valkey und ClickHouse, die Sie mitbringen oder das Chart mitliefert, rufen die Modellanbieter auf, und Prometheus liest ihren Metrik-Service.
  clients[Apps und Browser]:::outside
  subgraph cluster [Der Cluster]
    edge[Ingress oder HTTPRoute<br>TLS]
    gateway[Gateway-Deployment]:::accent
    console[Konsolen-Deployment]
    migrate[Migrations-Job]
    metrics[Metrik-Service]
  end
  stores[(PostgreSQL, Valkey,<br>ClickHouse)]
  providers[Modellanbieter]:::outside
  prometheus[Prometheus]:::outside
  clients -- HTTPS --> edge
  edge -- /v1, /platform, /mcp und OAuth --> gateway
  edge -- jeder andere Pfad --> console
  migrate --> stores
  gateway --> stores
  gateway -- HTTPS --> providers
  prometheus --> metrics --> gateway
```

## Was das Chart anlegt

| Ressource | Was sie ist |
| --- | --- |
| Gateway-Deployment und -Service | Das Image `kaeso-gateway`, 2 Replikate, bereit über `/readyz` und lebendig über `/healthz` auf Port 8080. Es läuft als Nicht-Root-Benutzer mit schreibgeschütztem Root-Dateisystem, ohne Capabilities und ohne Rechteausweitung, wie das Compose-Paket es betreibt |
| Metrik-Service | Nur Port 9100, sodass kein Ingress und keine Route je die Metriken erreicht. Ein `ServiceMonitor` für den Prometheus Operator ist optional |
| Konsolen-Deployment und -Service | Das Image `kaeso-console` auf Port 3000, schreibgeschützt, mit Arbeitsverzeichnissen für Caddy |
| Edge-Deployment und -Service | Optional, für einen Tunnel oder Load Balancer, der keine Pfade kennt: eine Adresse auf Port 8080, die jeden Pfad zum Gateway oder zur Konsole schickt ([ohne Ingress](#ohne-ingress)) |
| Migrations-Job | `kaeso-instance migrate` als Helm-Hook, bevor eine Installation oder ein Upgrade die Gateways erreicht, damit sie nie nebeneinander migrieren, oder danach, wenn sie ein mitgeliefertes PostgreSQL oder ClickHouse startet. Er wartet bis zu einer Minute auf den Start von jedem |
| Ingress oder HTTPRoute | Die APIs zum Gateway und jeder andere Pfad zur Konsole, auf einem Host; mit `apiUrl` ein zweites für [den eigenen Hostnamen der Modell-API](../domains-and-tls.md#mit-dem-helm-chart) |
| PodDisruptionBudgets, HorizontalPodAutoscaler | Höchstens ein Gateway, eine Konsole und ein Edge gleichzeitig nicht verfügbar; Gateways nach CPU zu skalieren ist optional |
| Secret `<release>-generated` | Die Master-Keys, die das Chart erzeugt hat, und die Passwörter der mitgelieferten Datenspeicher |
| Mitgelieferte Datenspeicher | Optional je ein StatefulSet für PostgreSQL, ClickHouse und Valkey, jeder für sich, mit den Images, die das Compose-Paket pinnt |
| NetworkPolicies | Optional, eine für jeden mitgelieferten Datenspeicher: Nur das Gateway und bei PostgreSQL und ClickHouse der Migrations-Job erreichen ihn, und er selbst baut keine Verbindung auf. Die des Edge lässt ihn nur das Gateway, die Konsole und DNS erreichen |

Der [Updater](../upgrades.md#der-updater) steuert Docker und gehört nicht zum Chart; eine Helm-Installation aktualisiert mit `helm upgrade`.

## Bevor Sie beginnen

- Ein Cluster mit Kubernetes 1.30 oder neuer und Helm 3.14 oder neuer.
- Ein Ingress-Controller, eine Implementierung der Gateway API oder [ein Tunnel oder Load Balancer](#ohne-ingress) und ein Zertifikat für die Domain, etwa eines von cert-manager.
- PostgreSQL, Valkey oder Redis mit `maxmemory-policy noeviction` und ClickHouse, wenn Sie [Anfrageprotokolle](../installation.md#festlegen-wie-anfrageprotokolle-gespeichert-werden) behalten. Produktive Cluster nutzen verwaltete Dienste oder Operatoren; die mitgelieferten Datenspeicher sind zum Ausprobieren.
- Einen SMTP-Server ([E-Mail](../email.md)).

## Installieren

1. Legen Sie die Verbindungs-URL jedes Datenspeichers in ein Secret. Das Gateway liest sie von dort, nie aus den Werten des Charts.

   ```bash
   kubectl create namespace kaeso
   kubectl --namespace kaeso create secret generic kaeso-stores \
     --from-literal=postgres='postgres://kaeso:<password>@postgres.example.com:5432/kaeso' \
     --from-literal=clickhouse='https://kaeso:<password>@clickhouse.example.com:8443' \
     --from-literal=valkey='rediss://:<password>@valkey.example.com:6380'
   kubectl --namespace kaeso create secret generic kaeso-smtp --from-literal=password='<password>'
   ```

2. Schreiben Sie die Werte:

   ```yaml
   publicUrl: https://kaeso.example.com
   postgres: { existingSecret: kaeso-stores, key: postgres }
   clickhouse: { existingSecret: kaeso-stores, key: clickhouse }
   valkey: { existingSecret: kaeso-stores, key: valkey }
   mail:
     smtp:
       host: smtp.example.com
       user: kaeso@example.com
       from: Kaeso <kaeso@example.com>
       password: { existingSecret: kaeso-smtp, key: password }
   ingress:
     className: nginx
     tls:
       certManager: { issuer: letsencrypt }
   ```

3. Installieren Sie das Chart:

   ```bash
   helm install kaeso oci://ghcr.io/logicplanes/charts/kaeso --version {{version}} \
     --namespace kaeso --values values.yaml --wait
   ```

4. Geben Sie den einmaligen Einrichtungslink aus und öffnen Sie ihn. Helm gibt diese Befehle ebenfalls aus.

   ```bash
   kubectl --namespace kaeso exec deployment/kaeso-gateway -- kaeso-instance setup-link
   ```

`helm show values oci://ghcr.io/logicplanes/charts/kaeso` listet jeden Wert mit seiner Wirkung. Das Chart prüft Werte gegen sein Schema, sodass ein falsch geschriebener die Installation scheitern lässt, statt übergangen zu werden.

### Kaeso ausprobieren

`--set bundled.enabled=true` betreibt je eine Kopie von PostgreSQL, ClickHouse und Valkey im Release, mit Passwörtern, die das Chart erzeugt. Sie haben keine Replikate und keine Sicherungen. Mit ihnen und `mail.transport=log` braucht Kaeso außerhalb des Clusters nur das Ingress, das `publicUrl` erreicht.

Das mitgelieferte PostgreSQL und das mitgelieferte ClickHouse laufen als root mit den Capabilities, die das Compose-Paket ihnen gibt. Ein Namespace, der den Pod Security Standard „restricted“ durchsetzt, lehnt deshalb jeden der beiden ab, solange er keine Ausnahme macht. Das mitgelieferte Valkey läuft als eigener Benutzer seines Images und erfüllt den Standard, wie der Rest des Charts. Weniger mitgelieferte Datenspeicher bedeuten weniger Ausnahmen.

`networkPolicy.enabled: true` gibt jedem mitgelieferten Datenspeicher eine NetworkPolicy. PostgreSQL und ClickHouse nehmen Verbindungen auf ihrem Port nur vom Gateway und vom Migrations-Job an, Valkey nur vom Gateway, sodass kein anderer Pod im Cluster sie erreicht, weder in diesem Namespace noch in einem anderen. Kein Datenspeicher baut selbst eine Verbindung auf. Weitere Gegenstellen, die die Datenspeicher erreichen dürfen, etwa einen Sicherungs-Job, tragen Sie in `networkPolicy.storeClients` ein. Die NetworkPolicies brauchen ein Netzwerk-Plugin, das sie durchsetzt, und lassen eigene Datenspeicher, das Gateway und die Konsole, wie sie sind.

### Einzelne Datenspeicher mitliefern

`bundled.postgres.enabled`, `bundled.clickhouse.enabled` und `bundled.valkey.enabled` liefern je einen Datenspeicher mit. Ein Datenspeicher ohne eigenen Schalter folgt `bundled.enabled`: `bundled.enabled: true` liefert also weiter alle drei mit, und `bundled.clickhouse.enabled: false` daneben die anderen beiden. Jeder Datenspeicher, den das Chart nicht mitliefert, nimmt seine URL aus `<store>.existingSecret`, wie in Schritt 2. ClickHouse darf keines von beiden haben; dann behält Kaeso keine Anfrageprotokolle. Ein Datenspeicher, der mitgeliefert wird und zugleich ein Secret hat, lässt die Installation mit einer Meldung scheitern, die beide Werte nennt.

Eigenes PostgreSQL und Valkey, etwa verwaltete Dienste, mit einem mitgelieferten ClickHouse für die Anfrageprotokolle:

```yaml title="values.yaml"
bundled:
  clickhouse:
    enabled: true
postgres: { existingSecret: kaeso-stores, key: postgres }
valkey: { existingSecret: kaeso-stores, key: valkey }
```

Eigenes PostgreSQL und Valkey und kein ClickHouse, also keine Anfrageprotokolle:

```yaml title="values.yaml"
postgres: { existingSecret: kaeso-stores, key: postgres }
valkey: { existingSecret: kaeso-stores, key: valkey }
```

Ein Upgrade, das einen mitgelieferten Datenspeicher auf einen eigenen umstellt, lässt die anderen Datenspeicher, ihre Daten und ihre Passwörter, wie sie waren. Es entfernt das StatefulSet des umgestellten Datenspeichers, behält aber sein Volume, und `<release>-generated` behält sein Passwort, sodass er seine Daten wiederfindet, wenn Sie ihn erneut mitliefern. Das Chart verschiebt keine Daten: Kopieren Sie sie vorher in Ihren eigenen Datenspeicher ([Sicherungen](../backups.md)).

Eine Installation oder ein Upgrade, das ein mitgeliefertes PostgreSQL oder ClickHouse startet, zum ersten Mal oder erneut, führt den Migrations-Job aus, nachdem die Gateways gewechselt haben, weil der Datenspeicher mit dem Release startet. Die neuen Gateways migrieren ihn beim Start. Machen Sie ein solches Upgrade für sich, nicht zusammen mit einer neuen Kaeso-Version.

## Master-Keys

Die Master-Keys verschlüsseln Anbieterschlüssel und andere Geheimnisse im Ruhezustand ([Sicherungen und Master-Keys](../backups.md)). Ohne `masterKeys.existingSecret` erzeugt das Chart bei der ersten Installation einen, behält ihn bei jedem Upgrade in `<release>-generated` und lässt dieses Secret bei `helm uninstall` stehen. Kopieren Sie ihn in einen Passwortmanager:

```bash
kubectl --namespace kaeso get secret kaeso-generated -o jsonpath='{.data.master-keys}' | base64 -d
```

Mit mitgelieferten Datenspeichern enthält das Secret auch deren Passwörter. Sichern Sie es dann ganz, und bewahren Sie die Datei so sicher auf wie die Schlüssel:

```bash
kubectl --namespace kaeso get secret kaeso-generated -o yaml > kaeso-generated.yaml
```

Ein Werkzeug, das das Chart ohne den Cluster rendert, etwa Argo CD, sieht den zuletzt erzeugten Schlüssel nicht. Geben Sie ihm stattdessen ein eigenes Secret, mit der Ausgabe von `master-key generate` unter `masterKeys.key`:

```bash
kubectl --namespace kaeso create secret generic kaeso-master-keys \
  --from-literal=master-keys="$(docker run --rm --log-driver none ghcr.io/logicplanes/kaeso-gateway:{{version}} master-key generate)"
```

Das Gateway liest die Schlüssel als die Datei, die `KAESO_MASTER_KEYS_FILE` nennt, nie aus einer Umgebungsvariablen.

### Die Master-Keys sind weg

`helm upgrade` bricht mit `the Secret kaeso-generated with the master keys is gone` ab, wenn die Gateways ein Secret nutzen, das es nicht mehr gibt. In Releases vor dieser Prüfung konnte ein Upgrade, das im falschen Moment abgebrochen wurde, etwa mit Strg+C, es löschen, und das nächste erzeugte neue Schlüssel. Mit neuen Schlüsseln lässt sich nichts Gespeichertes lesen, stellen Sie also die alten wieder her.

1. Haben Sie das ganze Secret gesichert, wenden Sie es an:

   ```bash
   kubectl --namespace kaeso apply -f kaeso-generated.yaml
   ```

   Haben Sie nur die Master-Keys und eigene Datenspeicher, erzeugen Sie es daraus:

   ```bash
   kubectl --namespace kaeso create secret generic kaeso-generated --from-literal=master-keys='<die kopierten Schlüssel>'
   ```

2. Führen Sie den Befehl `helm upgrade` erneut aus.

Hat ein Upgrade schon neue Schlüssel erzeugt, beenden sich die Gateways mit `stored secrets are encrypted with master keys that are not configured`. Löschen Sie das neue Secret mit `kubectl --namespace kaeso delete secret kaeso-generated` und folgen Sie den Schritten oben.

## Routing und lange Streams

Das Ingress schickt `/v1`, `/v1beta`, `/v2`, `/platform`, `/mcp`, `/oauth`, `/ingest`, `/.well-known/oauth-authorization-server` und `/.well-known/oauth-protected-resource` zum Gateway und jeden anderen Pfad zur Konsole, wie Caddy im Compose-Paket. TLS kommt aus `ingress.tls.secretName` oder vom cert-manager-Issuer in `ingress.tls.certManager.issuer`.

Streams können minutenlang still sein, und Bild- und Audio-Uploads reichen bis 64 MiB. Mit einer `ingress.className`, die `nginx` enthält, setzt das Chart die Timeouts von ingress-nginx aus `ingress.streamTimeoutSeconds`, hebt sein Body-Limit auf 64 MiB und schaltet sein Puffern ab. Andere Controller nehmen dasselbe in ihren eigenen Annotationen, unter `ingress.annotations` ([lange Streams](../domains-and-tls.md#lange-streams)).

Für die Gateway API setzen Sie `httpRoute.enabled` und `httpRoute.parentRefs` auf Ihr Gateway und `ingress.enabled` auf false. `httpRoute.timeouts`, etwa `{ request: "0s" }`, schaltet das Timeout der Route ab, wo Ihre Implementierung es unterstützt.

## Ohne Ingress

Ein Tunnel oder ein Load Balancer, der keine Pfade kennt, leitet einen Hostnamen an eine Adresse weiter. Zeigt er auf den Service der Konsole, erscheint zwar die Anmeldeseite, aber jeder Aufruf von `/platform` oder `/v1` bekommt die Seite der Konsole statt einer Antwort. `edge.enabled: true` ergänzt die eine Adresse, die er braucht: den Service `<release>-edge`, dessen Pods `kaeso-edge` aus dem Image der Konsole ausführen. Er schickt jeden Pfad zum Gateway oder zur Konsole wie das Ingress, reicht Streams ungepuffert weiter und bedient auch den Host von `apiUrl`. Mit einem Ingress oder einer HTTPRoute brauchen Sie ihn nicht; er kann aber auch daneben laufen.

Für einen Cloudflare Tunnel, dessen `cloudflared`-Pods im Namespace `cloudflared` laufen:

```yaml title="values.yaml"
ingress:
  enabled: false
edge:
  enabled: true
  trustedProxies: 10.244.0.0/16 # Ihr Pod-Netz
  clientIpHeaders: CF-Connecting-IP
networkPolicy:
  enabled: true
  edgeClients:
    - namespaceSelector: { matchLabels: { kubernetes.io/metadata.name: cloudflared } }
```

Setzen Sie im Tunnel den Service des öffentlichen Hostnamens `kaeso.example.com` auf `http://kaeso-edge.kaeso:8080` und den des Hosts von `apiUrl` ebenso. Der Edge spricht HTTP: TLS endet bei Cloudflare oder Ihrem Load Balancer.

### Die Adresse des Clients

[Erlaubte Netzwerke](../../console/api-keys.md#erlaubte-netzwerke), Limits nach Adresse und die Protokolle richten sich nach der Adresse des Clients, und die kennt nur der Proxy vor dem Edge.

- **Nichts gesetzt:** Der Edge glaubt keinem Header, egal von wem er kommt. Jede Anfrage zählt dann als Anfrage vom Pod des Tunnels. Erlaubte Netzwerke weisen deshalb alle ab, und falsche Schlüssel eines Clients drosseln alle.
- **`edge.trustedProxies`** nennt die Netze, denen der Edge glaubt, etwa Ihr Pod-Netz. Wer den Edge von dort erreicht, kann jede Adresse nennen. Lassen Sie deshalb nur den Tunnel zu: `networkPolicy.edgeClients` oben tut das, wo das Netzwerk-Plugin NetworkPolicies durchsetzt. Ein Netz aus allen Adressen lehnt das Chart ab.
- **`edge.clientIpHeaders`** nennt den Header, standardmäßig `X-Forwarded-For`. Nehmen Sie einen, den der Proxy immer selbst setzt: Cloudflare schreibt den Client in `CF-Connecting-IP`. `X-Forwarded-For` liest der Edge von rechts, sodass auch dort nicht zählt, was ein Client selbst hineingeschrieben hat ([Einstellungen des Edge](index.md#einstellungen-des-edge)).
- **`gateway.trustedProxies`** muss die Pods des Edge abdecken, sonst hält das Gateway den Edge für den Client. Der Standard tut das in den meisten Clustern; ergänzen Sie Ihr Pod-Netz, wenn es öffentliche Adressen hat.

Für einen Load Balancer der Cloud setzen Sie `edge.service.type: LoadBalancer`, dazu `annotations`, `loadBalancerClass` und `loadBalancerSourceRanges`. Reicht er Verbindungen durch, erhält `edge.service.externalTrafficPolicy: Local` die Adresse des Clients, und `trustedProxies` bleibt leer. Ist er ein HTTP-Proxy, der `X-Forwarded-For` schreibt, nennen Sie sein Netz.

### Updates und mehrere Gateways

Ein Upgrade ersetzt die Pods des Edge einzeln, und ein Pod, der stoppt, lässt seine Streams weiterlaufen, höchstens bis `edge.terminationGracePeriodSeconds`. Ein offener WebSocket, etwa eine Realtime-Sitzung, endet, sobald `edge.preStopSeconds` nach dem Stoppbefehl vergangen sind: standardmäßig 5, höchstens 60 Sekunden. Der Edge erreicht die Gateways über ihren Service, der jede neue Verbindung an eines gibt, das bereit ist. Weist ein Gateway eine Verbindung ab, versucht es der Edge gut eine Sekunde lang erneut. Eine Modellanfrage, die ein Gateway schon erreicht haben kann, sendet er nie noch einmal.

### Eigene Pfadregeln

Ein Tunnel oder Proxy mit Pfadregeln kommt ohne den Edge aus. Schicken Sie `/v1`, `/v1beta`, `/v2`, `/platform`, `/mcp`, `/oauth`, `/ingest`, `/.well-known/oauth-authorization-server` und `/.well-known/oauth-protected-resource`, jeweils mit allem darunter, an `<release>-gateway:8080` und jeden anderen Pfad an `<release>-console:3000`. Vergleichen Sie die Liste bei jedem Upgrade mit dieser Seite, denn ein Release kann einen Pfad ergänzen. Das Gateway liest den Client nur aus `X-Forwarded-For` und nur von den Netzen in `gateway.trustedProxies`.

## Einstellungen

Das Chart setzt, was Kubernetes bestimmt, und Sie setzen den Rest:

- `gateway.env` nimmt [Einstellungen](../configuration.md#einstellungen) als Variablen, etwa `KAESO_CORS_ALLOWED_ORIGINS`; `gateway.extraEnv` und `gateway.extraEnvFrom` nehmen sie in der Form von Kubernetes, etwa aus einem Secret.
- `gateway.config` nimmt Einstellungen in der Form der Konfigurationsdatei, etwa `{ upstream: { request_timeout: 900s } }`. Das Chart rendert sie in eine TOML-Datei und startet die Gateways neu, wenn sie sich ändert.
- `gateway.trustedProxies` nennt die Netze, deren `X-Forwarded-For` das Gateway glaubt. Sein Standard deckt die privaten Bereiche ab, die die meisten Pod-Netze nutzen; nennen Sie das Pod-Netz Ihres Ingress-Controllers, um genau zu sein, und mit [dem Edge](#ohne-ingress) das seiner Pods.
- `searchEngines: true` lässt Suchmaschinen und KI-Crawler die Anmeldeseite indexieren ([Suchmaschinen](../domains-and-tls.md#suchmaschinen)). Das Chart gibt den Wert an Gateway und Konsole weiter und weist `KAESO_SEARCH_ENGINES` in `gateway.env` und `search_engines` in `gateway.config` zurück, weil sie allein das Gateway erreichen würden.
- `serviceAccount.annotations` gibt den Pods eine Cloud-Identität, etwa `eks.amazonaws.com/role-arn`.

Das Chart setzt `KAESO_UPDATES_INSTALLED_WITH` auf `helm`, sodass die Seite **Updates** der Konsole `helm upgrade` statt des Installers zeigt.

### Ein Secret ändern

Die Gateways lesen ihre Secrets beim Start. Weder ein geändertes Secret noch ein `helm upgrade` mit denselben Werten startet sie neu. Haben Sie die URL eines Datenspeichers oder das SMTP-Passwort in seinem Secret geändert, starten Sie sie nacheinander neu:

```bash
kubectl --namespace kaeso rollout restart deployment/kaeso-gateway
```

Ändern Sie das Passwort eines Datenspeichers zuerst im Datenspeicher selbst. Laufende Gateways behalten so lange ihre offenen Verbindungen. Ändern Sie nie `<release>-generated`: Das Volume eines mitgelieferten Datenspeichers behält das Passwort, mit dem es angelegt wurde.

## Skalieren

`gateway.replicaCount` setzt die Zahl der Gateways, oder `gateway.autoscaling.enabled` skaliert sie nach CPU zwischen `minReplicas` und `maxReplicas`. Rollouts starten ein neues Gateway, bevor ein altes stoppt. Ein stoppendes Gateway nimmt für `gateway.preStopSeconds` weiter Verbindungen an, während der Service es austrägt, und lässt seine Streams dann weiterlaufen, bis 35 Sekunden vor Ablauf von `gateway.terminationGracePeriodSeconds`, mit dem Standard von 75 also noch 30 Sekunden ([Skalierung](../scaling.md)). Ein Stream, der dann noch offen ist, endet mit einem Fehler, der bittet, die Anfrage erneut zu senden, und sein Verbrauch wird gezählt. Für länger laufende Streams, etwa die von Coding-Agenten, erhöhen Sie `gateway.terminationGracePeriodSeconds`; das Leeren eines Knotens und ein Rollout warten dann bis zu so lange.

## Service Mesh

In einem Mesh wie Istio oder Linkerd entscheidet eine Richtlinie, welcher Pod welchen erreicht. Zwei Dinge brauchen Aufmerksamkeit: die Identität des Migrations-Jobs und ein Sidecar, der mit dem Job endet.

Standardmäßig läuft der Job unter dem Service-Account `default` des Namespace, denn der des Gateways besteht bei der ersten Installation noch nicht. Eine Richtlinie, die nur den Account des Gateways zulässt, weist den Job dann ab. ClickHouse antwortet scheinbar `RBAC: access denied`, und die Verbindung zu PostgreSQL endet mit `unexpected end of file`. Geben Sie dem Job einen eigenen Account, `<release>-migrate`, den das Chart vor dem Job anlegt und danach entfernt:

```yaml title="values.yaml"
migrations:
  serviceAccount:
    create: true
```

Diese Istio-Richtlinien weisen im Namespace `kaeso` alles ab, was das Release `kaeso` nicht braucht. Das Gateway und der Job erreichen die mitgelieferten Datenspeicher, der Ingress-Controller im Namespace `ingress` erreicht das Gateway und die Konsole, und Prometheus in `monitoring` erreicht die Metriken. Mit [dem Edge](#ohne-ingress) nehmen Sie seinen Namespace `kaeso` und den Ihres Tunnels zu denen auf, die die Ports 3000 und 8080 erreichen. Auch sie alle brauchen einen Sidecar, denn Istio kennt den Namespace eines Aufrufers nur aus dessen Zertifikat:

```yaml title="policies.yaml"
apiVersion: security.istio.io/v1
kind: AuthorizationPolicy
metadata:
  name: allow-nothing
  namespace: kaeso
spec: {}
---
apiVersion: security.istio.io/v1
kind: AuthorizationPolicy
metadata:
  name: kaeso
  namespace: kaeso
spec:
  rules:
    - from:
        - source:
            principals:
              - cluster.local/ns/kaeso/sa/kaeso
              - cluster.local/ns/kaeso/sa/kaeso-migrate
      to:
        - operation:
            ports: ["5432", "6379", "8123"]
    - from:
        - source:
            namespaces: [ingress]
      to:
        - operation:
            ports: ["3000", "8080"]
    - from:
        - source:
            namespaces: [monitoring]
      to:
        - operation:
            ports: ["9100"]
```

Ein Job endet, sobald seine Container beendet sind. Der Proxy des Mesh muss deshalb ein nativer Sidecar sein, den Kubernetes mit dem Job beendet. Linkerd verwendet ihn ab 2.20, Istio ab 1.27 auf Nodes mit Kubernetes 1.33 oder neuer. Fordern Sie ihn sonst an: mit dieser Annotation ab Istio 1.24 oder mit `config.alpha.linkerd.io/proxy-enable-native-sidecar: "true"` für Linkerd 2.15 bis 2.19.

```yaml title="values.yaml"
migrations:
  podAnnotations:
    sidecar.istio.io/nativeSidecar: "true"
```

In einem noch älteren Mesh setzen Sie `migrations.enabled` auf false: Dann migriert jedes Gateway beim Start, mit dem Account des Gateways. `migrations.podLabels` nimmt Labels auf, die ein Mesh liest, etwa `sidecar.istio.io/inject: "false"`, um den Job herauszuhalten.

Lassen Sie `networkPolicy.enabled` aus, wenn die Datenspeicher Sidecars haben. Mit diesen NetworkPolicies baut ein Datenspeicher keine Verbindung auf, und ein Sidecar braucht eine zu seiner Control Plane.

Scheitert der Job weiterhin, sagt sein Log, wer abgelehnt hat ([etwas anderes antwortet anstelle von ClickHouse](../troubleshooting.md#etwas-anderes-antwortet-anstelle-von-clickhouse)). Lesen Sie es, solange der Job es noch versucht, denn danach entfernt Kubernetes seinen Pod:

```bash
kubectl --namespace kaeso logs job/kaeso-migrate --container migrate
```

## Nutzungs-Spool

Jedes Gateway protokolliert die Nutzung, die es noch nicht nach PostgreSQL geschrieben hat, in seinem [Nutzungs-Spool](../configuration.md#nutzungs-spool), eingebunden unter `/var/lib/kaeso/spool`. Beendet der Kernel den Container wegen Speichermangels, kann die Nutzung verloren gehen, die nur im Arbeitsspeicher steht. Für die Wiederherstellung muss das Journal auf der Festplatte erhalten bleiben. Standardmäßig ist das ein `emptyDir`, das einen Gateway-Container überdauert, der in seinem Pod neu startet, aber keinen Pod, den ein Rollout ersetzt. Um ihn über Rollouts hinweg zu behalten, legen Sie einen ReadWriteMany-PersistentVolumeClaim an, den jedes Gateway einbindet, und nennen Sie ihn:

```yaml title="values.yaml"
gateway:
  usageSpool:
    existingClaim: kaeso-usage-spool
```

## Metriken

Das Gateway liefert Prometheus-Metriken auf Port 9100 des Service `<release>-gateway-metrics`. Mit dem Prometheus Operator legt `gateway.metrics.serviceMonitor.enabled` einen `ServiceMonitor` an, mit den Labels aus `gateway.metrics.serviceMonitor.labels` für das Prometheus, das ihn finden soll ([Health und Metriken](../monitoring.md)).

## Upgrade

1. Lesen Sie die Release Notes und [sichern](../backups.md) Sie die Datenspeicher.
2. Upgraden Sie:

   ```bash
   helm upgrade kaeso oci://ghcr.io/logicplanes/charts/kaeso --version <version> \
     --namespace kaeso --reset-then-reuse-values --wait
   ```

Der Migrations-Job läuft zuerst, einmal, außer das Upgrade startet einen mitgelieferten Datenspeicher ([einzelne Datenspeicher mitliefern](#einzelne-datenspeicher-mitliefern)); die Gateways wechseln auf das neue Release, nachdem er gelungen ist, und ein Upgrade, dessen Migration scheitert, ändert nichts. Ein Release, dessen Notes Schritte von Hand verlangen, oder eine neue Hauptversion kann außerdem verlangen, dass kein altes Gateway läuft, während es migriert: Skalieren Sie die Gateways dann vor dem Upgrade mit `kubectl --namespace kaeso scale deployment/kaeso-gateway --replicas 0` auf 0. Die Seite **Updates** der Konsole sagt, wenn ein Release das verlangt ([Upgrades](../upgrades.md)).

### Ein abgebrochenes Upgrade

Scheitert ein Upgrade oder wird es abgebrochen, bevor seine Migration gelungen ist, bleiben die Gateways auf dem Release, das sie ausführen. Die Ausgabe oder das Log des Jobs nennt den Grund. Führen Sie danach dasselbe `helm upgrade` erneut aus.

Wurde Helm selbst beendet, meldet jedes weitere Upgrade `another operation (install/upgrade/rollback) is in progress`. Setzen Sie das Release zurück, und führen Sie das Upgrade dann erneut aus. Lassen Sie `--wait` beim Zurücksetzen weg: War die Migration schon gelungen, starten die älteren Gateways nicht mehr, und erst das Upgrade bringt wieder welche in Gang.

```bash
helm rollback kaeso --namespace kaeso
```

### Zu einem älteren Release zurückgehen

`helm rollback` allein bringt kein Release zurück, dessen Nachfolger die Datenbanken migriert hat: Seine Gateways starten nicht. Stellen Sie zuerst das Backup wieder her:

1. Skalieren Sie die Gateways mit `kubectl --namespace kaeso scale deployment/kaeso-gateway --replicas 0` auf 0.
2. [Stellen Sie PostgreSQL](../backups.md#postgresql-wiederherstellen) in einer leeren Datenbank wieder her, und [setzen Sie ClickHouse zurück](../backups.md#clickhouse-zurücksetzen), wenn das neuere Release es migriert hat. Bei mitgelieferten Datenspeichern lassen Sie `docker compose stop gateway` weg und führen die anderen Befehle mit `kubectl --namespace kaeso exec -i statefulset/kaeso-postgres --` statt `docker compose exec -T postgres` aus, für `clickhouse` und `valkey` genauso.
3. Führen Sie den Befehl `helm upgrade` von oben mit dem älteren Release als `--version` aus.
4. Bleiben die Gateways bei 0, wie mit Autoscaling, skalieren Sie sie wieder hoch.

## Deinstallieren

`helm uninstall kaeso --namespace kaeso` entfernt die Workloads. Es behält das Secret `<release>-generated` mit den Master-Keys und die Volumes der mitgelieferten Datenspeicher, sodass eine erneute Installation im Namespace beide findet.

## Was geprüft wurde

CI rendert das Chart mit seinen Standardwerten, mit den mitgelieferten Datenspeichern und mit jeder Mischung aus mitgelieferten und eigenen Datenspeichern und prüft die Manifeste gegen die Schemas von Kubernetes. Auf einem kind-Cluster installiert es das Chart mit den mitgelieferten Datenspeichern und den Images der Änderung, öffnet den Einrichtungslink, schickt eine Anfrage an einen Mock-Anbieter und findet sie im Anfrageprotokoll, upgradet dann, während Anfragen weiterlaufen, ans Gateway und durch den Edge, und prüft, dass keine scheiterte. Durch den Edge öffnet es auch die Konsole, liest einen Stream und prüft, dass ein Aufrufer seine Adresse nicht selbst wählen kann. Mit eingeschalteten NetworkPolicies prüft es, dass ein Pod mit den Labels des Gateways jeden mitgelieferten Datenspeicher erreicht und einer mit denen der Migration PostgreSQL und ClickHouse, während ein Pod ohne diese Labels oder mit ihnen in einem anderen Namespace keinen erreicht. Danach stellt es Valkey auf ein eigenes um und prüft, dass die anderen Datenspeicher ihre Daten und Passwörter behalten haben, schaltet das mitgelieferte ClickHouse aus und wieder ein und findet darin die früheren Anfragen. Eine zweite Installation liefert nur Valkey mit, mit seiner NetworkPolicy, in einem Namespace, der den Pod Security Standard „restricted“ durchsetzt, und bedient eine Anfrage mit eigenem PostgreSQL und ClickHouse (`e2e/kubernetes`). Ihre Migration läuft unter einem eigenen Service-Account. Eine dritte Installation startet den Migrations-Job, bevor die Datenspeicher bereit sind, auf einem ClickHouse-Volume, dessen erster Start unterbrochen wurde, und bedient und protokolliert eine Anfrage. Die Richtlinien unter [Service Mesh](#service-mesh) wurden von Hand mit Istio 1.32 auf einem kind-Cluster ausprobiert. Auf einem verwalteten Cluster wie EKS, GKE oder AKS wurde das Chart noch nicht installiert.

## Nächste Schritte

- [Upgrades](../upgrades.md): Lesen Sie, was ein Release ändert, bevor Sie upgraden.
- [Skalierung](../scaling.md): Wählen Sie die Zahl der Gateways.
- [Health und Metriken](../monitoring.md): Beobachten Sie die Gateways.
- [Sicherungen und Master-Keys](../backups.md): Bewahren Sie Master-Keys und Datenspeicher sicher auf.
