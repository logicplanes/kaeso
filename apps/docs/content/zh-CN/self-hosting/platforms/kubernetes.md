---
title: Kubernetes
description: 使用 Helm chart 在 Kubernetes 上安装 Kaeso，使用您自备的 PostgreSQL、ClickHouse 和 Valkey，或用于试用的内置数据存储。
order: 11
---

`deploy/helm/kaeso` 中的 Helm chart 在 Kubernetes 集群上运行网关和控制台。每个版本都会把它与镜像一同发布为 `oci://ghcr.io/logicplanes/charts/kaeso`，带有相同的签名来源证明，并固定使用该版本的镜像。

```mermaid
flowchart LR
  accTitle: Kubernetes 上的 Kaeso
  accDescr: 应用和浏览器通过 TLS 访问集群的 Ingress 或 Gateway。它把各类 API、MCP 服务器及其登录发往网关 Deployment，其他所有路径发往控制台 Deployment。安装或升级在到达网关之前会先运行迁移 Job；如果它启动了内置的 PostgreSQL 或 ClickHouse，则在之后运行。网关使用您自备或 chart 内置的 PostgreSQL、Valkey 和 ClickHouse，调用模型服务商，Prometheus 抓取其指标 Service。
  clients[应用和浏览器]:::outside
  subgraph cluster [集群]
    edge[Ingress 或 HTTPRoute<br>TLS]
    gateway[网关 Deployment]:::accent
    console[控制台 Deployment]
    migrate[迁移 Job]
    metrics[指标 Service]
  end
  stores[(PostgreSQL、Valkey、<br>ClickHouse)]
  providers[模型服务商]:::outside
  prometheus[Prometheus]:::outside
  clients -- HTTPS --> edge
  edge -- /v1、/platform、/mcp 和 OAuth --> gateway
  edge -- 其他所有路径 --> console
  migrate --> stores
  gateway --> stores
  gateway -- HTTPS --> providers
  prometheus --> metrics --> gateway
```

## chart 创建的资源

| 资源 | 说明 |
| --- | --- |
| 网关 Deployment 和 Service | `kaeso-gateway` 镜像，2 个副本，在端口 8080 上通过 `/readyz` 判断就绪、通过 `/healthz` 判断存活。它以非 root 用户运行，根文件系统只读，不带任何 capability，也不允许提权，与 Compose 安装包的运行方式相同 |
| 指标 Service | 只有端口 9100，因此任何 Ingress 或路由都不会触及指标。可选为 Prometheus Operator 创建 `ServiceMonitor` |
| 控制台 Deployment 和 Service | 端口 3000 上的 `kaeso-console` 镜像，只读，并为 Caddy 提供临时目录 |
| 边缘服务 Deployment 和 Service | 可选，用于不识别路径的隧道或负载均衡器：端口 8080 上的一个地址，把每个路径发往网关或控制台（[不使用 Ingress](#不使用-ingress)） |
| 迁移 Job | 作为 Helm hook 运行 `kaeso-instance migrate`，在安装或升级到达网关之前执行，使网关永远不会同时迁移；如果它启动了内置的 PostgreSQL 或 ClickHouse，则在之后执行。它会为每个数据存储的启动等待最多一分钟 |
| Ingress 或 HTTPRoute | 在同一主机名上，把 API 发往网关，其他所有路径发往控制台；设置 `apiUrl` 时，还有第二个用于[模型 API 的独立主机名](../domains-and-tls.md#使用-helm-chart) |
| PodDisruptionBudget、HorizontalPodAutoscaler | 同一时间最多有一个网关、一个控制台和一个边缘服务不可用；可选按 CPU 扩缩网关 |
| Secret `<release>-generated` | chart 生成的主密钥，以及内置数据存储的密码 |
| 内置数据存储 | 可选的 PostgreSQL、ClickHouse 和 Valkey 各一个 StatefulSet，每个都可单独启用，使用 Compose 安装包固定的镜像 |
| NetworkPolicy | 可选，每个内置数据存储一个：只有网关（对 PostgreSQL 和 ClickHouse 还有迁移 Job）能访问它，数据存储自身不发起任何连接。边缘服务的策略只允许它连接网关、控制台和 DNS |

[更新器](../upgrades.md#更新器)通过 Docker 工作，不属于 chart；Helm 安装通过 `helm upgrade` 更新。

## 开始之前

- Kubernetes 1.30 或更高版本的集群，以及 Helm 3.14 或更高版本。
- 一个 Ingress 控制器、Gateway API 的实现，或者[隧道或负载均衡器](#不使用-ingress)，以及该域名的证书，例如由 cert-manager 签发。
- PostgreSQL、设置了 `maxmemory-policy noeviction` 的 Valkey 或 Redis，以及在保留[请求日志](../installation.md#选择请求日志的保存方式)时所需的 ClickHouse。生产集群使用托管服务或 operator；内置数据存储仅用于试用。
- 一台 SMTP 服务器（[电子邮件](../email.md)）。

## 安装

1. 把每个数据存储的连接 URL 放入 Secret。网关从那里读取，从不从 chart 的 values 中读取。

   ```bash
   kubectl create namespace kaeso
   kubectl --namespace kaeso create secret generic kaeso-stores \
     --from-literal=postgres='postgres://kaeso:<password>@postgres.example.com:5432/kaeso' \
     --from-literal=clickhouse='https://kaeso:<password>@clickhouse.example.com:8443' \
     --from-literal=valkey='rediss://:<password>@valkey.example.com:6380'
   kubectl --namespace kaeso create secret generic kaeso-smtp --from-literal=password='<password>'
   ```

2. 编写 values：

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

3. 安装 chart：

   ```bash
   helm install kaeso oci://ghcr.io/logicplanes/charts/kaeso --version {{version}} \
     --namespace kaeso --values values.yaml --wait
   ```

4. 输出一次性设置链接并打开它。Helm 也会输出这些命令。

   ```bash
   kubectl --namespace kaeso exec deployment/kaeso-gateway -- kaeso-instance setup-link
   ```

`helm show values oci://ghcr.io/logicplanes/charts/kaeso` 会列出每个值及其作用。chart 会按其 schema 检查 values，因此拼错的值会让安装失败，而不是被忽略。

### 试用 Kaeso

`--set bundled.enabled=true` 会在 release 中各运行一份 PostgreSQL、ClickHouse 和 Valkey，使用 chart 生成的密码。它们没有副本，也没有备份。使用它们并设置 `mail.transport=log` 时，Kaeso 在集群之外只需要能访问 `publicUrl` 的 Ingress。

内置的 PostgreSQL 和 ClickHouse 以 root 身份运行，并带有 Compose 安装包赋予的 capability，因此强制执行 restricted Pod 安全标准的命名空间会拒绝其中每一个，除非为它设置例外。内置的 Valkey 以其镜像自带的用户运行，符合该标准，chart 的其余部分也是如此。内置的数据存储越少，需要的例外就越少。

`networkPolicy.enabled: true` 会为每个内置数据存储创建一个 NetworkPolicy。PostgreSQL 和 ClickHouse 只接受来自网关和迁移 Job、发往其自身端口的连接，Valkey 只接受来自网关的连接，因此集群中的其他 Pod，无论在本命名空间还是其他命名空间，都无法访问它们。数据存储自身不发起任何连接。其他需要访问数据存储的对端（例如备份 Job）可以列在 `networkPolicy.storeClients` 中。这些策略需要能强制执行它们的网络插件，并且不影响自备的数据存储、网关和控制台。

### 只内置部分数据存储

`bundled.postgres.enabled`、`bundled.clickhouse.enabled` 和 `bundled.valkey.enabled` 各内置一个数据存储。未设置自身开关的数据存储跟随 `bundled.enabled`，因此 `bundled.enabled: true` 仍会内置全部三个，再加上 `bundled.clickhouse.enabled: false` 则只内置另外两个。chart 不内置的每个数据存储都从 `<store>.existingSecret` 读取其 URL，如第 2 步所示。ClickHouse 可以两者都没有，此时 Kaeso 不保留请求日志。如果一个数据存储既被内置又设置了 Secret，安装会失败，并给出同时指明这两个值的消息。

自备的 PostgreSQL 和 Valkey（例如托管服务），加上一个用于请求日志的内置 ClickHouse：

```yaml title="values.yaml"
bundled:
  clickhouse:
    enabled: true
postgres: { existingSecret: kaeso-stores, key: postgres }
valkey: { existingSecret: kaeso-stores, key: valkey }
```

自备的 PostgreSQL 和 Valkey，不使用 ClickHouse，因此没有请求日志：

```yaml title="values.yaml"
postgres: { existingSecret: kaeso-stores, key: postgres }
valkey: { existingSecret: kaeso-stores, key: valkey }
```

把一个内置数据存储切换为自备数据存储的升级，会让其他数据存储及其数据和密码保持不变。它会移除被切换数据存储的 StatefulSet，但保留其卷，`<release>-generated` 也会保留其密码，因此再次内置它时能找回其数据。chart 不会迁移数据：请先把数据复制到您自备的数据存储中（[备份](../backups.md)）。

首次或再次启动内置 PostgreSQL 或 ClickHouse 的安装或升级，会在网关更新之后才运行迁移 Job，因为该数据存储随 release 一起启动。新的网关会在启动时迁移它。请单独进行这样的升级，不要与新的 Kaeso 版本一起进行。

## 主密钥

主密钥对静态存储的服务商密钥和其他机密进行加密（[备份和主密钥](../backups.md)）。未设置 `masterKeys.existingSecret` 时，chart 会在首次安装时生成一个，在每次升级时把它保留在 `<release>-generated` 中，并在 `helm uninstall` 时保留该 Secret。请把它复制到密码管理器中：

```bash
kubectl --namespace kaeso get secret kaeso-generated -o jsonpath='{.data.master-keys}' | base64 -d
```

使用内置数据存储时，该 Secret 还包含它们的密码。这时请保存整个 Secret，并像保管密钥一样妥善保管该文件：

```bash
kubectl --namespace kaeso get secret kaeso-generated -o yaml > kaeso-generated.yaml
```

不访问集群就渲染 chart 的工具（例如 Argo CD）看不到上次生成的密钥。请改为提供您自己的 Secret，在 `masterKeys.key` 下放入 `master-key generate` 的输出：

```bash
kubectl --namespace kaeso create secret generic kaeso-master-keys \
  --from-literal=master-keys="$(docker run --rm --log-driver none ghcr.io/logicplanes/kaeso-gateway:{{version}} master-key generate)"
```

网关以 `KAESO_MASTER_KEYS_FILE` 指定的文件读取密钥，从不从环境变量读取。

### 主密钥丢失

如果网关使用的 Secret 已不存在，`helm upgrade` 会停止并显示 `the Secret kaeso-generated with the master keys is gone`。在加入此检查之前的版本中，如果升级恰好在某个时刻被中断（例如按下 Ctrl+C），该 Secret 可能会被删除，下一次升级则会生成新密钥。新密钥无法读取任何已存储的内容，因此请恢复旧密钥。

1. 如果您保存了整个 Secret，请应用它：

   ```bash
   kubectl --namespace kaeso apply -f kaeso-generated.yaml
   ```

   如果只有主密钥，并且使用自己的数据存储，请用主密钥创建它：

   ```bash
   kubectl --namespace kaeso create secret generic kaeso-generated --from-literal=master-keys='<复制的密钥>'
   ```

2. 再次运行 `helm upgrade` 命令。

如果升级已经生成了新密钥，网关会停止并显示 `stored secrets are encrypted with master keys that are not configured`。请用 `kubectl --namespace kaeso delete secret kaeso-generated` 删除新的 Secret，然后按上述步骤操作。

## 路由和长时间的流

Ingress 把 `/v1`、`/v1beta`、`/v2`、`/platform`、`/mcp`、`/oauth`、`/ingest`、`/.well-known/oauth-authorization-server` 和 `/.well-known/oauth-protected-resource` 发往网关，其他所有路径发往控制台，与 Compose 安装包中的 Caddy 相同。TLS 来自 `ingress.tls.secretName`，或来自 `ingress.tls.certManager.issuer` 中的 cert-manager issuer。

流可能会静默数分钟，图片和音频上传最多 64 MiB。当 `ingress.className` 包含 `nginx` 时，chart 会根据 `ingress.streamTimeoutSeconds` 设置 ingress-nginx 的超时，把请求体上限提高到 64 MiB 并关闭缓冲。其他控制器需在各自的注解中设置相同内容，写在 `ingress.annotations` 下（[长时间的流](../domains-and-tls.md#长时间的流)）。

使用 Gateway API 时，请设置 `httpRoute.enabled`，把 `httpRoute.parentRefs` 指向您的 Gateway，并把 `ingress.enabled` 设为 false。在实现支持的情况下，`httpRoute.timeouts`（例如 `{ request: "0s" }`）会关闭路由的超时。

## 不使用 Ingress

隧道，或不识别路径的负载均衡器，会把一个主机名转发到一个地址。如果它指向控制台的 Service，登录页可以打开，但对 `/platform` 或 `/v1` 的每次调用得到的都是控制台的页面，而不是应答。`edge.enabled: true` 会添加它所需的那一个地址：Service `<release>-edge`，其 Pod 运行控制台镜像中的 `kaeso-edge`。它与 Ingress 一样，把每个路径发往网关或控制台，不缓冲地传递流，也为 `apiUrl` 的主机名提供服务。使用 Ingress 或 HTTPRoute 时不需要它，但它也可以与二者同时运行。

以下示例用于 Cloudflare Tunnel，其 `cloudflared` Pod 运行在命名空间 `cloudflared` 中：

```yaml title="values.yaml"
ingress:
  enabled: false
edge:
  enabled: true
  trustedProxies: 10.244.0.0/16 # 您的 Pod 网络
  clientIpHeaders: CF-Connecting-IP
networkPolicy:
  enabled: true
  edgeClients:
    - namespaceSelector: { matchLabels: { kubernetes.io/metadata.name: cloudflared } }
```

在隧道中，把公共主机名 `kaeso.example.com` 的服务设为 `http://kaeso-edge.kaeso:8080`，`apiUrl` 的主机名也设为同一地址。边缘服务使用 HTTP：TLS 在 Cloudflare 或您的负载均衡器处终止。

### 客户端地址

[允许的网络](../../console/api-keys.md#允许的网络)、按地址的限制和日志都以客户端地址为准，而只有边缘服务前面的代理知道这个地址。

- **未做任何设置：** 边缘服务不相信任何请求头，无论由谁发送。此时每个请求都算作来自隧道的 Pod，因此允许的网络会拒绝所有人，而一个客户端使用错误的密钥会使所有客户端受到限流。
- **`edge.trustedProxies`** 指定边缘服务信任的网络，例如您的 Pod 网络。能从这些网络连接到边缘服务的任何一方都可以声称任意地址，因此请只允许隧道连接：在网络插件会强制执行策略的集群中，上面的 `networkPolicy.edgeClients` 就起这个作用。chart 会拒绝包含所有地址的网络。
- **`edge.clientIpHeaders`** 指定请求头，默认为 `X-Forwarded-For`。请选择代理始终自行设置的请求头：Cloudflare 会把客户端写入 `CF-Connecting-IP`。边缘服务从右向左读取 `X-Forwarded-For`，因此客户端自己写入其中的内容同样不算数（[边缘服务的设置](index.md#边缘服务的设置)）。
- **`gateway.trustedProxies`** 必须涵盖边缘服务的 Pod，否则网关会把边缘服务当作客户端。默认值在大多数集群中已经涵盖；如果 Pod 网络使用公网地址，请把它加入。

使用云负载均衡器时，请设置 `edge.service.type: LoadBalancer`，并按需设置 `annotations`、`loadBalancerClass` 和 `loadBalancerSourceRanges`。如果它直接转发连接，`edge.service.externalTrafficPolicy: Local` 会保留客户端地址，`trustedProxies` 则留空。如果它是会写入 `X-Forwarded-For` 的 HTTP 代理，请填写它所在的网络。

### 升级与多个网关

升级会逐个替换边缘服务的 Pod，正在停止的 Pod 会让其中的流继续运行，最长到 `edge.terminationGracePeriodSeconds`。打开的 WebSocket（例如 Realtime 会话）会在 Pod 收到停止指令后经过 `edge.preStopSeconds` 结束，默认为 5 秒，最长 60 秒。边缘服务通过网关的 Service 访问网关，每个新连接都会交给一个已就绪的网关。如果某个网关拒绝连接，边缘服务会在一秒多的时间内重试。可能已经到达网关的模型请求绝不会被重新发送。

### 自行设置路径规则

支持路径规则的隧道或代理可以不使用边缘服务。请把 `/v1`、`/v1beta`、`/v2`、`/platform`、`/mcp`、`/oauth`、`/ingest`、`/.well-known/oauth-authorization-server` 和 `/.well-known/oauth-protected-resource` 及其下的所有路径发往 `<release>-gateway:8080`，其他所有路径发往 `<release>-console:3000`。升级时请与本页核对这份列表，因为新版本可能会增加路径。网关只从 `X-Forwarded-For` 读取客户端，并且只信任 `gateway.trustedProxies` 中的网络。

## 设置

chart 设置由 Kubernetes 决定的部分，其余由您设置：

- `gateway.env` 以变量形式接收[设置](../configuration.md#设置)，例如 `KAESO_CORS_ALLOWED_ORIGINS`；`gateway.extraEnv` 和 `gateway.extraEnvFrom` 以 Kubernetes 自身的形式接收，例如来自 Secret。
- `gateway.config` 以配置文件的形式接收设置，例如 `{ upstream: { request_timeout: 900s } }`。chart 会把它渲染为 TOML 文件，并在其变化时重启网关。
- `gateway.trustedProxies` 指定网关信任其 `X-Forwarded-For` 的网络。默认值涵盖大多数 Pod 网络使用的私有地址段；如需精确，请填写您的 Ingress 控制器所在的 Pod 网络；使用[边缘服务](#不使用-ingress)时，还要填写其 Pod 所在的网络。
- `searchEngines: true` 允许搜索引擎和 AI 爬虫将登录页面编入索引（[搜索引擎](../domains-and-tls.md#搜索引擎)）。chart 会把它传给网关和控制台，并拒绝 `gateway.env` 中的 `KAESO_SEARCH_ENGINES` 和 `gateway.config` 中的 `search_engines`，因为它们只会到达网关。
- `serviceAccount.annotations` 为 Pod 提供云身份，例如 `eks.amazonaws.com/role-arn`。

chart 会把 `KAESO_UPDATES_INSTALLED_WITH` 设为 `helm`，因此控制台的**更新**页面会显示 `helm upgrade`，而不是安装脚本。

### 更改 Secret

网关在启动时读取其 Secret。无论是 Secret 发生变化，还是使用相同的值运行 `helm upgrade`，都不会重启网关。在 Secret 中更改数据存储的 URL 或 SMTP 密码后，请逐个重启网关：

```bash
kubectl --namespace kaeso rollout restart deployment/kaeso-gateway
```

请先在数据存储中更改其密码。在此期间，运行中的网关会保持已打开的连接。切勿更改 `<release>-generated`：内置数据存储的卷会保留创建时的密码。

## 扩缩

`gateway.replicaCount` 设置网关数量，或由 `gateway.autoscaling.enabled` 按 CPU 在 `minReplicas` 和 `maxReplicas` 之间扩缩。滚动更新会先启动新网关，再停止旧网关。正在停止的网关会在 Service 将其移除期间继续接受连接 `gateway.preStopSeconds` 秒，然后让其流继续运行，直到 `gateway.terminationGracePeriodSeconds` 结束前 35 秒，即在默认的 75 秒下再运行 30 秒（[扩缩](../scaling.md)）。届时仍未结束的流会以错误结束，并提示重新发送请求；其用量会计入。如果流运行时间更长（例如编程智能体的流），请调高 `gateway.terminationGracePeriodSeconds`；此时清空节点和滚动更新最多会等待这么久。

## 服务网格

在 Istio 或 Linkerd 等网格中，由策略决定哪个 Pod 能访问哪个 Pod。有两点需要留意：迁移 Job 的身份，以及随 Job 一起结束的 sidecar。

默认情况下，Job 以命名空间的 `default` 服务账号运行，因为首次安装时网关的服务账号还不存在。只允许网关账号的策略会因此拒绝该 Job：看上去是 ClickHouse 返回了 `RBAC: access denied`，而到 PostgreSQL 的连接则以 `unexpected end of file` 结束。请为 Job 设置它自己的账号 `<release>-migrate`，chart 会在 Job 之前创建它，并在之后移除：

```yaml title="values.yaml"
migrations:
  serviceAccount:
    create: true
```

下面的 Istio 策略会拒绝命名空间 `kaeso` 中的一切访问，只放行 release `kaeso` 所需的访问。网关和 Job 能访问内置数据存储，命名空间 `ingress` 中的 Ingress 控制器能访问网关和控制台，`monitoring` 中的 Prometheus 能访问指标。使用[边缘服务](#不使用-ingress)时，请把它所在的命名空间 `kaeso` 和隧道的命名空间加入能访问端口 3000 和 8080 的命名空间。它们同样都需要 sidecar，因为 Istio 只能从证书得知调用方的命名空间：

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

Job 在其所有容器结束后才会结束，因此网格的代理必须是原生 sidecar，Kubernetes 会让它随 Job 一起停止。Linkerd 从 2.20 起默认如此，Istio 则从 1.27 起在 Kubernetes 1.33 或更高版本的节点上默认如此。其他情况需要主动启用：Istio 1.24 或更高版本使用下面的注解，Linkerd 2.15 至 2.19 使用 `config.alpha.linkerd.io/proxy-enable-native-sidecar: "true"`。

```yaml title="values.yaml"
migrations:
  podAnnotations:
    sidecar.istio.io/nativeSidecar: "true"
```

在更旧的网格中，请把 `migrations.enabled` 设为 false：每个网关会在启动时以网关自己的账号执行迁移。`migrations.podLabels` 接受网格读取的标签，例如用 `sidecar.istio.io/inject: "false"` 让 Job 不加入网格。

如果数据存储带有 sidecar，请保持 `networkPolicy.enabled` 关闭。它的策略不允许数据存储发起任何连接，而 sidecar 需要连接其控制平面。

如果 Job 仍然失败，它的日志会说明是谁拒绝了请求（[其他服务代替 ClickHouse 应答](../troubleshooting.md#其他服务代替-clickhouse-应答)）。请在 Job 仍在重试时查看，因为 Job 放弃后，Kubernetes 会移除它的 Pod：

```bash
kubectl --namespace kaeso logs job/kaeso-migrate --container migrate
```

## 用量暂存区

每个网关会把尚未写入 PostgreSQL 的用量记录在它的[用量暂存区](../configuration.md#用量暂存区)中，挂载在 `/var/lib/kaeso/spool`。如果内核因内存耗尽而终止容器，仅保存在内存中的用量可能会丢失。恢复用量需要保留磁盘上的日志。默认这是一个 `emptyDir`：在 Pod 内重启的网关容器仍能用到它，但滚动更新替换掉的 Pod 则不能。要在滚动更新之间保留它，请创建一个供所有网关挂载的 ReadWriteMany PersistentVolumeClaim，并指定它：

```yaml title="values.yaml"
gateway:
  usageSpool:
    existingClaim: kaeso-usage-spool
```

## 指标

网关在 Service `<release>-gateway-metrics` 的端口 9100 上提供 Prometheus 指标。使用 Prometheus Operator 时，`gateway.metrics.serviceMonitor.enabled` 会创建 `ServiceMonitor`，并带上 `gateway.metrics.serviceMonitor.labels` 中的标签，供应当发现它的 Prometheus 使用（[健康检查和指标](../monitoring.md)）。

## 升级

1. 阅读发布说明，并[备份](../backups.md)数据存储。
2. 升级：

   ```bash
   helm upgrade kaeso oci://ghcr.io/logicplanes/charts/kaeso --version <version> \
     --namespace kaeso --reset-then-reuse-values --wait
   ```

迁移 Job 会先运行一次，除非该升级启动了内置数据存储（[只内置部分数据存储](#只内置部分数据存储)）；它成功后，网关才会滚动更新到新版本，迁移失败的升级不会改变任何内容。如果某个版本的说明要求手动步骤，或者是新的主版本，它还可能要求迁移期间不运行任何旧网关：此时请在升级前用 `kubectl --namespace kaeso scale deployment/kaeso-gateway --replicas 0` 把网关缩到 0。控制台的**更新**页面会说明某个版本是否有此要求（[升级](../upgrades.md)）。

### 中断的升级

如果升级在迁移成功之前失败或被中断，网关会保持在当前运行的版本。请在输出或 Job 的日志中查看原因，然后再次运行相同的 `helm upgrade`。

如果 Helm 本身被终止，之后的每次升级都会显示 `another operation (install/upgrade/rollback) is in progress`。请先回滚发布，然后再次升级。回滚时不要加 `--wait`：如果迁移已经成功，较旧的网关会拒绝启动，只有升级才能让网关恢复运行。

```bash
helm rollback kaeso --namespace kaeso
```

### 回到较旧的版本

如果后续版本已经迁移了数据库，仅靠 `helm rollback` 无法恢复较旧的版本：它的网关会拒绝启动。请先恢复备份：

1. 用 `kubectl --namespace kaeso scale deployment/kaeso-gateway --replicas 0` 把网关缩减到 0。
2. [把 PostgreSQL 恢复](../backups.md#恢复-postgresql)到空数据库中；如果较新的版本迁移过 ClickHouse，也要[重置 ClickHouse](../backups.md#重置-clickhouse)。对于自带的数据存储，省略 `docker compose stop gateway`，其余命令用 `kubectl --namespace kaeso exec -i statefulset/kaeso-postgres --` 代替 `docker compose exec -T postgres` 来运行，`clickhouse` 和 `valkey` 同理。
3. 用较旧的版本作为 `--version`，运行上面的 `helm upgrade` 命令。
4. 如果网关仍为 0（例如启用自动扩缩时），请重新扩容。

## 卸载

`helm uninstall kaeso --namespace kaeso` 会移除工作负载。它会保留存有主密钥的 Secret `<release>-generated` 以及内置数据存储的卷，因此在该命名空间中再次安装时能找到两者。

## 已验证的内容

CI 会用默认值、内置数据存储的值以及内置与自备数据存储的每种组合渲染 chart，并按 Kubernetes 的 schema 检查清单。它会在 kind 集群上用内置数据存储和本次变更的镜像安装 chart，打开设置链接，向模拟服务商发送一个请求并在请求日志中找到它，然后在请求持续发往网关并经过边缘服务时升级，并检查没有任何请求失败。它还会通过边缘服务打开控制台、读取一个流，并检查调用方无法自行选择地址。启用 NetworkPolicy 后，它会检查带有网关标签的 Pod 能访问每个内置数据存储，带有迁移 Job 标签的 Pod 能访问 PostgreSQL 和 ClickHouse，而没有这些标签的 Pod，或在其他命名空间中带有这些标签的 Pod，都无法访问。之后它把 Valkey 切换为自备的实例，并检查其他数据存储保留了各自的数据和密码，再把内置的 ClickHouse 关闭后重新启用，并在其中找到之前的请求。第二次安装只内置 Valkey 并启用其 NetworkPolicy，位于强制执行 restricted Pod 安全标准的命名空间中，并使用自备的 PostgreSQL 和 ClickHouse 处理一个请求（`e2e/kubernetes`）。它的迁移以自己的服务账号运行。第三次安装在数据存储就绪之前就启动迁移 Job，并使用首次启动被中断过的 ClickHouse 卷，然后处理一个请求并将其记入日志。[服务网格](#服务网格)中的策略已在 kind 集群上用 Istio 1.32 手动验证过。chart 尚未在 EKS、GKE 或 AKS 等托管集群上安装过。

## 下一步

- [升级](../upgrades.md)：升级前了解版本带来的变化。
- [扩缩](../scaling.md)：选择网关数量。
- [健康检查和指标](../monitoring.md)：监控网关。
- [备份和主密钥](../backups.md)：妥善保管主密钥和数据存储。
