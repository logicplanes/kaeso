---
title: Kubernetes
description: Install Kaeso on Kubernetes with its Helm chart, against PostgreSQL, ClickHouse and Valkey you bring, or bundled ones for trying it out.
order: 11
---

The Helm chart in `deploy/helm/kaeso` runs the gateway and the console on a Kubernetes cluster. Each release publishes it next to the images as `oci://ghcr.io/logicplanes/charts/kaeso`, with the same signed provenance, and pins it to that release's images.

```mermaid
flowchart LR
  accTitle: Kaeso on Kubernetes
  accDescr: Apps and browsers reach the cluster's Ingress or Gateway over TLS. It sends the APIs, the MCP server and its sign-in to the gateway Deployment and every other path to the console Deployment. A migration Job runs before an install or upgrade reaches the gateways, or after it when it starts a bundled PostgreSQL or ClickHouse. The gateways use PostgreSQL, Valkey and ClickHouse, which you bring or the chart bundles, call the model providers, and Prometheus scrapes their metrics Service.
  clients[Apps and browsers]:::outside
  subgraph cluster [The cluster]
    edge[Ingress or HTTPRoute<br>TLS]
    gateway[Gateway Deployment]:::accent
    console[Console Deployment]
    migrate[Migration Job]
    metrics[Metrics Service]
  end
  stores[(PostgreSQL, Valkey,<br>ClickHouse)]
  providers[Model providers]:::outside
  prometheus[Prometheus]:::outside
  clients -- HTTPS --> edge
  edge -- /v1, /platform, /mcp and OAuth --> gateway
  edge -- every other path --> console
  migrate --> stores
  gateway --> stores
  gateway -- HTTPS --> providers
  prometheus --> metrics --> gateway
```

## What the chart creates

| Resource | What it is |
| --- | --- |
| Gateway Deployment and Service | The `kaeso-gateway` image, 2 replicas, ready on `/readyz` and alive on `/healthz` at port 8080. It runs as a non-root user with a read-only root file system, no capabilities and no privilege escalation, as the Compose package runs it |
| Metrics Service | Port 9100 alone, so no Ingress or route ever reaches the metrics. A `ServiceMonitor` for the Prometheus Operator is optional |
| Console Deployment and Service | The `kaeso-console` image at port 3000, read-only, with scratch space for Caddy |
| Edge Deployment and Service | Optional, for a tunnel or load balancer that knows no paths: one address at port 8080 that sends each path to the gateway or the console ([without an Ingress](#without-an-ingress)) |
| Migration Job | `kaeso-instance migrate`, as a Helm hook before an install or upgrade reaches the gateways, so they never migrate side by side, or after it when it starts a bundled PostgreSQL or ClickHouse. It waits up to a minute for each to start |
| Ingress, or HTTPRoute | The APIs to the gateway and every other path to the console, on one host; with `apiUrl`, a second one for [the model API's own hostname](../domains-and-tls.md#with-the-helm-chart) |
| PodDisruptionBudgets, HorizontalPodAutoscaler | At most one gateway, one console and one edge down at a time; scaling the gateways on CPU is optional |
| Secret `<release>-generated` | The master keys the chart made, and the bundled stores' passwords |
| Bundled stores | Optional single StatefulSets of PostgreSQL, ClickHouse and Valkey, each on its own, with the images the Compose package pins |
| NetworkPolicies | Optional, one for each bundled store: only the gateway, and for PostgreSQL and ClickHouse the migration Job, reach it, and the store opens no connection. The edge's lets it connect only to the gateway, the console and DNS |

The [updater](../upgrades.md#the-updater) drives Docker and isn't part of the chart; a Helm install updates with `helm upgrade`.

## Before you start

- A cluster with Kubernetes 1.30 or later, and Helm 3.14 or later.
- An ingress controller, an implementation of the Gateway API, or [a tunnel or load balancer](#without-an-ingress), and a certificate for the domain, such as one cert-manager makes.
- PostgreSQL, Valkey or Redis with `maxmemory-policy noeviction`, and ClickHouse when you keep [request logs](../installation.md#choose-how-to-keep-request-logs). Production clusters use managed services or operators; the bundled stores are for trying Kaeso out.
- An SMTP server ([email](../email.md)).

## Install

1. Put each store's connection URL in a Secret. The gateway reads them from there, never from the chart's values.

   ```bash
   kubectl create namespace kaeso
   kubectl --namespace kaeso create secret generic kaeso-stores \
     --from-literal=postgres='postgres://kaeso:<password>@postgres.example.com:5432/kaeso' \
     --from-literal=clickhouse='https://kaeso:<password>@clickhouse.example.com:8443' \
     --from-literal=valkey='rediss://:<password>@valkey.example.com:6380'
   kubectl --namespace kaeso create secret generic kaeso-smtp --from-literal=password='<password>'
   ```

2. Write the values:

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

3. Install the chart:

   ```bash
   helm install kaeso oci://ghcr.io/logicplanes/charts/kaeso --version {{version}} \
     --namespace kaeso --values values.yaml --wait
   ```

4. Print the one-time setup link and open it. Helm prints these commands too.

   ```bash
   kubectl --namespace kaeso exec deployment/kaeso-gateway -- kaeso-instance setup-link
   ```

`helm show values oci://ghcr.io/logicplanes/charts/kaeso` lists every value with what it does. The chart checks values against its schema, so a misspelled one fails the install instead of being ignored.

### Try Kaeso out

`--set bundled.enabled=true` runs one copy each of PostgreSQL, ClickHouse and Valkey in the release, with passwords the chart makes. They have no replicas and no backups. With them and `mail.transport=log`, Kaeso needs nothing outside the cluster but the Ingress that reaches `publicUrl`.

The bundled PostgreSQL and ClickHouse run as root with the capabilities the Compose package gives them, so a namespace that enforces the restricted Pod Security Standard refuses each of them unless it makes an exception. The bundled Valkey runs as its image's own user and passes the standard, as the rest of the chart does. Bundling fewer stores means fewer exceptions.

`networkPolicy.enabled: true` gives each bundled store a NetworkPolicy. PostgreSQL and ClickHouse take connections on their own port only from the gateway and the migration Job, Valkey only from the gateway, so no other pod in the cluster reaches them, in this namespace or another. No store opens a connection itself. List more peers that may reach the stores, such as a backup job, in `networkPolicy.storeClients`. The policies need a network plugin that enforces them, and they leave stores of your own, the gateway and the console as they are.

### Bundle some stores

`bundled.postgres.enabled`, `bundled.clickhouse.enabled` and `bundled.valkey.enabled` bundle one store each. A store whose own switch is unset follows `bundled.enabled`, so `bundled.enabled: true` still bundles all three, and `bundled.clickhouse.enabled: false` beside it bundles the other two. Every store the chart doesn't bundle takes its URL from `<store>.existingSecret`, as in step 2. ClickHouse may have neither, and then Kaeso keeps no request logs. A store that is both bundled and given a Secret fails the install with a message that names both values.

Your own PostgreSQL and Valkey, such as managed services, with a bundled ClickHouse for the request logs:

```yaml title="values.yaml"
bundled:
  clickhouse:
    enabled: true
postgres: { existingSecret: kaeso-stores, key: postgres }
valkey: { existingSecret: kaeso-stores, key: valkey }
```

Your own PostgreSQL and Valkey and no ClickHouse, so no request logs:

```yaml title="values.yaml"
postgres: { existingSecret: kaeso-stores, key: postgres }
valkey: { existingSecret: kaeso-stores, key: valkey }
```

An upgrade that switches one bundled store to your own leaves the other stores, their data and their passwords as they were. It removes the switched store's StatefulSet but keeps its volume, and `<release>-generated` keeps its password, so bundling it again finds its data. The chart doesn't move data: copy it into your own store first ([backups](../backups.md)).

An install or upgrade that starts a bundled PostgreSQL or ClickHouse, for the first time or again, runs the migration Job after the gateways change, because the store starts with the release. The new gateways migrate it as they start. Make such an upgrade on its own, not together with a new Kaeso version.

## Master keys

The master keys encrypt provider keys and other secrets at rest ([backups and master keys](../backups.md)). Without `masterKeys.existingSecret`, the chart makes one on the first install, keeps it in `<release>-generated` on every upgrade, and leaves that Secret behind on `helm uninstall`. Copy it into a password manager:

```bash
kubectl --namespace kaeso get secret kaeso-generated -o jsonpath='{.data.master-keys}' | base64 -d
```

With bundled stores, the Secret also holds their passwords. Save it whole then, and keep the file as safe as the keys:

```bash
kubectl --namespace kaeso get secret kaeso-generated -o yaml > kaeso-generated.yaml
```

A tool that renders the chart without the cluster, such as Argo CD, can't see the key it made last time. Give it a Secret of your own instead, with `master-key generate`'s output under `masterKeys.key`:

```bash
kubectl --namespace kaeso create secret generic kaeso-master-keys \
  --from-literal=master-keys="$(docker run --rm --log-driver none ghcr.io/logicplanes/kaeso-gateway:{{version}} master-key generate)"
```

The gateway reads the keys as the file `KAESO_MASTER_KEYS_FILE` names, never from an environment variable.

### The master keys are gone

`helm upgrade` stops with `the Secret kaeso-generated with the master keys is gone` when the gateways use a Secret that no longer exists. In releases before this check, an upgrade that was stopped at the wrong moment, such as with Ctrl+C, could delete it, and the next one made new keys. Nothing stored can be read with new keys, so put the old ones back.

1. If you saved the whole Secret, apply it:

   ```bash
   kubectl --namespace kaeso apply -f kaeso-generated.yaml
   ```

   With only the master keys, and stores of your own, make it from them:

   ```bash
   kubectl --namespace kaeso create secret generic kaeso-generated --from-literal=master-keys='<the copied keys>'
   ```

2. Run the `helm upgrade` command again.

If an upgrade already made new keys, the gateways stop with `stored secrets are encrypted with master keys that are not configured`. Delete the new Secret with `kubectl --namespace kaeso delete secret kaeso-generated` and follow the steps above.

## Routing and long streams

The Ingress sends `/v1`, `/v1beta`, `/v2`, `/platform`, `/mcp`, `/oauth`, `/ingest`, `/.well-known/oauth-authorization-server` and `/.well-known/oauth-protected-resource` to the gateway and every other path to the console, as Caddy does in the Compose package. TLS comes from `ingress.tls.secretName`, or from the cert-manager issuer in `ingress.tls.certManager.issuer`.

Streams can stay silent for minutes, and image and audio uploads run to 64 MiB. With an `ingress.className` that contains `nginx`, the chart sets ingress-nginx's timeouts from `ingress.streamTimeoutSeconds`, raises its body limit to 64 MiB and turns its buffering off. Other controllers take the same in their own annotations, under `ingress.annotations` ([long streams](../domains-and-tls.md#long-streams)).

For the Gateway API, set `httpRoute.enabled` and `httpRoute.parentRefs` to your Gateway, and `ingress.enabled` to false. `httpRoute.timeouts`, such as `{ request: "0s" }`, turns the route's timeout off where your implementation supports it.

## Without an Ingress

A tunnel, or a load balancer that knows no paths, forwards a hostname to one address. Pointed at the console's Service, it brings up the sign-in page, but every call to `/platform` or `/v1` gets the console's page instead of an answer. `edge.enabled: true` adds the one address it needs: the Service `<release>-edge`, whose pods run `kaeso-edge` from the console's image. It sends each path to the gateway or the console as the Ingress does, passes streams on unbuffered, and serves the host of `apiUrl` too. With an Ingress or an HTTPRoute you don't need it, and it can also run beside one.

For a Cloudflare Tunnel whose `cloudflared` pods run in the namespace `cloudflared`:

```yaml title="values.yaml"
ingress:
  enabled: false
edge:
  enabled: true
  trustedProxies: 10.244.0.0/16 # your pod network
  clientIpHeaders: CF-Connecting-IP
networkPolicy:
  enabled: true
  edgeClients:
    - namespaceSelector: { matchLabels: { kubernetes.io/metadata.name: cloudflared } }
```

In the tunnel, set the service of the public hostname `kaeso.example.com` to `http://kaeso-edge.kaeso:8080`, and that of `apiUrl`'s host to the same. The edge speaks HTTP: TLS ends at Cloudflare or your load balancer.

### The client's address

[Allowed networks](../../console/api-keys.md#allowed-networks), limits by address and the logs go by the client's address, which only the proxy in front of the edge knows.

- **Nothing set:** the edge believes no header, whoever sends it. Every request then counts as coming from the tunnel's pod, so allowed networks refuse everyone, and wrong keys from one client throttle all of them.
- **`edge.trustedProxies`** names the networks whose word the edge takes, such as your pod network. Whoever can connect to the edge from there can name any address, so let only the tunnel connect: `networkPolicy.edgeClients` above does that where the network plugin enforces policies. The chart refuses a network of all addresses.
- **`edge.clientIpHeaders`** names the header, `X-Forwarded-For` by default. Take one the proxy always sets itself: Cloudflare puts the client into `CF-Connecting-IP`. The edge reads `X-Forwarded-For` from the right, so what a client wrote into it doesn't count either ([settings of the edge](index.md#settings-of-the-edge)).
- **`gateway.trustedProxies`** has to cover the edge's pods, or the gateway takes the edge for the client. Its default does in most clusters; add your pod network when it has public addresses.

For a cloud load balancer, set `edge.service.type: LoadBalancer`, with its `annotations`, `loadBalancerClass` and `loadBalancerSourceRanges`. If it passes connections on, `edge.service.externalTrafficPolicy: Local` keeps the client's address, and `trustedProxies` stays empty. If it is an HTTP proxy that writes `X-Forwarded-For`, name its network.

### Updates and several gateways

An upgrade replaces the edge's pods one at a time, and a stopping one lets its streams run on, up to `edge.terminationGracePeriodSeconds`. An open WebSocket, such as a Realtime session, ends `edge.preStopSeconds` after the pod is told to stop, 5 by default and 60 at most. The edge reaches the gateways through their Service, which gives each new connection to one that is ready. When a gateway refuses a connection, the edge tries again for a little over a second. It never sends a model request again that may have reached a gateway.

### Path rules of your own

A tunnel or proxy with path rules can do without the edge. Send `/v1`, `/v1beta`, `/v2`, `/platform`, `/mcp`, `/oauth`, `/ingest`, `/.well-known/oauth-authorization-server` and `/.well-known/oauth-protected-resource`, each with everything below it, to `<release>-gateway:8080`, and every other path to `<release>-console:3000`. Compare the list with this page when you upgrade, since a release can add a path. The gateway reads the client only from `X-Forwarded-For`, from the networks in `gateway.trustedProxies`.

## Settings

The chart sets what Kubernetes decides, and you set the rest:

- `gateway.env` takes [settings](../configuration.md#settings) as variables, such as `KAESO_CORS_ALLOWED_ORIGINS`; `gateway.extraEnv` and `gateway.extraEnvFrom` take them in Kubernetes' own form, such as from a Secret.
- `gateway.config` takes settings in the configuration file's form, such as `{ upstream: { request_timeout: 900s } }`. The chart renders it to a TOML file and restarts the gateways when it changes.
- `gateway.trustedProxies` names the networks whose `X-Forwarded-For` the gateway believes. Its default covers the private ranges most pod networks use; name your ingress controller's pod network to be exact, and with [the edge](#without-an-ingress) that of the edge's pods.
- `searchEngines: true` lets search engines and AI crawlers index the sign-in page ([search engines](../domains-and-tls.md#search-engines)). The chart passes it to the gateway and the console, and refuses `KAESO_SEARCH_ENGINES` in `gateway.env` and `search_engines` in `gateway.config`, which would reach the gateway alone.
- `serviceAccount.annotations` gives the pods a cloud identity, such as `eks.amazonaws.com/role-arn`.

The chart sets `KAESO_UPDATES_INSTALLED_WITH` to `helm`, so the console's **Updates** page shows `helm upgrade` instead of the installer.

### Change a Secret

The gateways read their Secrets as they start, and neither a changed Secret nor a `helm upgrade` with the same values starts them again. After you changed a store's URL or the SMTP password in its Secret, restart them, one at a time:

```bash
kubectl --namespace kaeso rollout restart deployment/kaeso-gateway
```

Change a store's password in the store first. Gateways that run keep their open connections meanwhile. Never change `<release>-generated`: a bundled store's volume keeps the password it was made with.

## Scale

`gateway.replicaCount` sets the number of gateways, or `gateway.autoscaling.enabled` scales them between `minReplicas` and `maxReplicas` on CPU. Rollouts start a new gateway before an old one stops. A stopping gateway keeps taking connections for `gateway.preStopSeconds` while the Service drops it, then lets its streams run on until 35 seconds before `gateway.terminationGracePeriodSeconds` ends, so 30 seconds longer with the default of 75 ([scaling](../scaling.md)). A stream still open then ends with an error that asks to send the request again, and what it used is counted. For streams that run longer, such as those of coding agents, raise `gateway.terminationGracePeriodSeconds`; a node drain and a rollout then wait up to that long.

## Service mesh

In a mesh such as Istio or Linkerd, a policy decides which pod may reach which. Two things need a word: the migration Job's identity, and a sidecar that ends with the Job.

By default the Job runs as the namespace's `default` service account, because the gateway's doesn't exist yet on a first install. A policy that allows only the gateway's account then refuses the Job. ClickHouse seems to answer `RBAC: access denied`, and PostgreSQL's connection ends with `unexpected end of file`. Give the Job an account of its own, `<release>-migrate`, which the chart makes before the Job and removes after it:

```yaml title="values.yaml"
migrations:
  serviceAccount:
    create: true
```

These Istio policies refuse everything in the namespace `kaeso` but what the release `kaeso` needs. The gateway and the Job reach the bundled stores, the ingress controller in the namespace `ingress` reaches the gateway and the console, and Prometheus in `monitoring` reaches the metrics. With [the edge](#without-an-ingress), add its namespace `kaeso` and your tunnel's to those that reach ports 3000 and 8080. All of them need a sidecar too, because Istio knows a caller's namespace only from its certificate:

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

A Job ends once its containers have, so the mesh's proxy must be a native sidecar, which Kubernetes stops with the Job. Linkerd uses one since 2.20, and Istio since 1.27 on nodes with Kubernetes 1.33 or later. Otherwise ask for one: with this annotation for Istio 1.24 or later, or with `config.alpha.linkerd.io/proxy-enable-native-sidecar: "true"` for Linkerd 2.15 to 2.19.

```yaml title="values.yaml"
migrations:
  podAnnotations:
    sidecar.istio.io/nativeSidecar: "true"
```

In an older mesh, set `migrations.enabled` to false: each gateway then migrates as it starts, with the gateway's own account. `migrations.podLabels` takes labels a mesh reads, such as `sidecar.istio.io/inject: "false"` to keep the Job out of it.

Leave `networkPolicy.enabled` off when the stores have sidecars. Its policies let a store open no connection, and a sidecar needs one to its control plane.

If the Job still fails, its log says who refused ([something else answers for ClickHouse](../troubleshooting.md#something-else-answers-for-clickhouse)). Read it while the Job retries, because Kubernetes removes its pod once it gives up:

```bash
kubectl --namespace kaeso logs job/kaeso-migrate --container migrate
```

## Usage spool

Each gateway journals the usage it hasn't written to PostgreSQL yet in its [usage spool](../configuration.md#usage-spool), mounted at `/var/lib/kaeso/spool`. If the kernel stops the container for running out of memory, usage still in memory can be lost. Recovery needs the journal on disk. By default that is an `emptyDir`, which outlives a gateway container that restarts in its pod but not a pod a rollout replaces. To keep it across rollouts, create a ReadWriteMany PersistentVolumeClaim for every gateway to mount and name it:

```yaml title="values.yaml"
gateway:
  usageSpool:
    existingClaim: kaeso-usage-spool
```

## Metrics

The gateway serves Prometheus metrics on port 9100 of the Service `<release>-gateway-metrics`. With the Prometheus Operator, `gateway.metrics.serviceMonitor.enabled` creates a `ServiceMonitor`, labelled with `gateway.metrics.serviceMonitor.labels` for the Prometheus that should find it ([health and metrics](../monitoring.md)).

## Upgrade

1. Read the release notes and [back up](../backups.md) the stores.
2. Upgrade:

   ```bash
   helm upgrade kaeso oci://ghcr.io/logicplanes/charts/kaeso --version <version> \
     --namespace kaeso --reset-then-reuse-values --wait
   ```

The migration Job runs first, once, unless the upgrade starts a bundled store ([bundle some stores](#bundle-some-stores)); the gateways roll over to the new release after it succeeded, and an upgrade whose migration fails changes nothing. A release whose notes ask for steps by hand, or a new major version, can also ask that no old gateway runs while it migrates: then scale the gateways to 0 with `kubectl --namespace kaeso scale deployment/kaeso-gateway --replicas 0` before you upgrade. The console's **Updates** page says when a release asks for that ([upgrades](../upgrades.md)).

### An upgrade that broke off

An upgrade that fails or is stopped before its migration succeeded leaves the gateways on the release they run. Read why in the output or in the Job's log, then run the same `helm upgrade` again.

If Helm itself was killed, each further upgrade says `another operation (install/upgrade/rollback) is in progress`. Set the release back, then upgrade again. Leave out `--wait` for the rollback: if the migration had already succeeded, the older gateways refuse to start, and only the upgrade brings them up.

```bash
helm rollback kaeso --namespace kaeso
```

### Go back to an older release

`helm rollback` alone doesn't bring back a release whose successor migrated the databases: its gateways refuse to start. Restore the backup first:

1. Scale the gateways to 0 with `kubectl --namespace kaeso scale deployment/kaeso-gateway --replicas 0`.
2. [Restore PostgreSQL](../backups.md#restore-postgresql) into an empty database, and [set ClickHouse back](../backups.md#set-clickhouse-back) if the newer release migrated it. For bundled stores, leave out `docker compose stop gateway` and run the other commands with `kubectl --namespace kaeso exec -i statefulset/kaeso-postgres --` in place of `docker compose exec -T postgres`, and the same way for `clickhouse` and `valkey`.
3. Run the `helm upgrade` command above with the older release as `--version`.
4. When the gateways stay at 0, as with autoscaling, scale them up again.

## Uninstall

`helm uninstall kaeso --namespace kaeso` removes the workloads. It keeps the Secret `<release>-generated` with the master keys, and the bundled stores' volumes, so installing again in the namespace finds both.

## What was validated

CI renders the chart with its default values, its bundled values and every mix of bundled stores and stores of your own, and checks the manifests against Kubernetes' schemas. On a kind cluster it installs the chart with the bundled stores and the images of the change, opens the setup link, sends a request to a mock provider and finds it in the request log, then upgrades while requests keep running, to the gateway and through the edge, and checks that none failed. Through the edge it also opens the console, reads a stream, and checks that a caller can't choose its own address. With NetworkPolicies on, it checks that a pod with the gateway's labels reaches each bundled store and one with the migration's reaches PostgreSQL and ClickHouse, while a pod without those labels, or with them in another namespace, reaches none. It then switches Valkey to one of its own and checks that the other stores kept their data and passwords, and turns the bundled ClickHouse off and on again and finds the earlier requests in it. A second install bundles only Valkey, with its NetworkPolicy, in a namespace that enforces the restricted Pod Security Standard, and serves a request with PostgreSQL and ClickHouse of its own (`e2e/kubernetes`). Its migration runs as a service account of its own. A third install starts the migration Job before the stores are ready, on a ClickHouse volume whose first start was interrupted, and serves and logs a request. The policies under [service mesh](#service-mesh) were tried by hand with Istio 1.32 on a kind cluster. The chart has not been installed on a managed cluster such as EKS, GKE or AKS.

## Next steps

- [Upgrades](../upgrades.md): Read what a release changes before you upgrade.
- [Scaling](../scaling.md): Choose the number of gateways.
- [Health and metrics](../monitoring.md): Watch the gateways.
- [Backups and master keys](../backups.md): Keep the master keys and the stores safe.
