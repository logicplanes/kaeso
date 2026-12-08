---
title: 后量子密码学
description: 安装实例如何防范量子计算机、哪些部分取决于他人，以及如何检查。
order: 18
---

一台大到足以破解 RSA 和椭圆曲线密码学的量子计算机，会破坏当今互联网上的两样东西。现在被录下的流量届时可以被解密，因为它的密钥交换使用了 X25519 或其他曲线，即“先收集，后解密”。用 RSA、ECDSA 或 Ed25519 做的签名也可以被伪造，伪造的更新或模型目录看起来就会像真的一样。

凡是由 Kaeso 自己选择密码算法的地方，它都使用 FIPS 203 和 FIPS 204 中的后量子算法，并且始终与经典算法并用，因此单独在其中一种算法里发现的弱点不会破坏任何东西。任何安装实例都无法单靠自身做到完全免疫：证书、身份提供方、模型服务商和 GitHub 目前都使用经典密钥签名。本页列出 Kaeso 保护了什么、哪些部分取决于他人，以及如何检查这两者。

## Kaeso 保护的内容

| 内容 | 保护方式 |
| --- | --- |
| 网关和更新器建立的连接：服务商、KPMR、更新检查、Webhook、MCP 服务器、身份提供方、PostgreSQL、ClickHouse、Valkey 和邮件 | 首先使用密钥交换 `X25519MLKEM768`（ML-KEM-768 与 X25519 结合），其次是 `SecP256r1MLKEM768`；对不支持 ML-KEM 的对方使用 `x25519`、`secp256r1` 和 `secp384r1`。TLS 1.3 优先使用 AES-256-GCM |
| Compose 包中的 Caddy，用于它以 TLS 提供服务的域名 | 首先是 `x25519mlkem768`，然后是 `x25519`、`secp256r1` 和 `secp384r1`（[密钥交换](domains-and-tls.md#密钥交换)） |
| AWS 模板的负载均衡器 | `ELBSecurityPolicy-TLS13-1-2-PQ-2025-09`：`X25519MLKEM768`、`SecP256r1MLKEM768` 和 `SecP384r1MLKEM1024` |
| Google Cloud 模板的负载均衡器 | `X25519MLKEM768`，Google Cloud 负载均衡器默认协商该算法 |
| KPMR 目录 | Ed25519；一旦 KPMR 用 ML-DSA-87 签名且网关信任其密钥，还会使用 ML-DSA-87（[签名和受信任的密钥](../kpmr/sync.md#签名和受信任的密钥)） |
| 版本清单 | GitHub 的构建证明；一旦 Kaeso 的版本密钥内置到更新器中，还有 `release.json.sig` 中的 Ed25519 和 ML-DSA-87（[更新器检查的内容](../development/architecture/updates.md#更新器检查的内容)） |
| PostgreSQL 中的服务商密钥和其他机密 | 使用 256 位数据密钥的 AES-256-GCM，数据密钥由 256 位主密钥封装 |
| 会话、API 密钥、登录链接和响应缓存 | 以 SHA-256 哈希保存的 256 位随机令牌，以及使用 256 位密钥的 HMAC-SHA-256 |
| 密码 | Argon2 |

量子计算机对 AES-256、HMAC-SHA-256 或 256 位随机令牌的 SHA-256 没有实际可行的攻击，因此 Kaeso 存储的数据不需要新格式：静态数据不涉及公钥密码学。`kaeso_tls_key_exchanges_total` 统计网关通过自己的 TLS 设置建立的每个连接所用的密钥交换（[指标](monitoring.md#指标)）；连接 PostgreSQL 和 ClickHouse 时会提供相同的组，但不计入该指标。

## 取决于他人的部分

混合密钥交换需要双方都支持。对方不支持 ML-KEM 时，连接会退回到经典组；下列部分在运营它们的一方做出改变之前，都仍然是经典的：

- **证书。** 所有公共证书颁发机构（包括 Let's Encrypt）签发的都是 RSA 和 ECDSA 证书。它们在建立连接的那一刻证明服务器的名称，因此只有在量子计算机出现后才变得重要；届时它们可能被实时伪造。在证书颁发机构和浏览器接受 ML-DSA 证书之前，Kaeso 不提供这类证书。
- **模型服务商和服务。** 大多数大型服务商已经协商 `X25519MLKEM768`；请用下面的命令检查您的服务商。自建的模型服务器或运行在较旧 TLS 栈后面的自定义服务商会退回到 `x25519`。
- **您的负载均衡器或 Ingress。** 在 Helm、Ingress 控制器、Traefik、nginx 或平台边缘之后，与应用和浏览器之间的连接由这个代理负责。nginx 需要 OpenSSL 3.5 或更高版本，并设置 `ssl_ecdh_curve X25519MLKEM768:X25519:prime256v1:secp384r1;`。使用 Go 1.24 或更高版本构建的 Traefik 和 Caddy 会提供 `X25519MLKEM768`，除非它们的曲线列表把它排除在外。Fly.io、Render、Railway 和 DigitalOcean 的边缘由各自平台决定。
- **PostgreSQL、ClickHouse 和 Valkey 服务器。** 网关会向它们提供 ML-KEM，但托管数据库按自己的 TLS 设置应答；PostgreSQL 18 只接受 `X25519:prime256v1`，除非 `ssl_groups` 列出了 `X25519MLKEM768`。在 Compose 包中，它们通过内部网络与网关通信，不使用 TLS。
- **身份提供方。** OpenID Connect 的 ID 令牌和 SAML 应答由身份提供方用 RSA 或 ECDSA 签名，Kaeso 验证它们签名的内容。Kaeso 用来为令牌请求签名的 Google 服务账号密钥，是 Google 签发的 RSA 密钥。
- **GitHub。** 更新器从 `github.com`、其 API 和 `ghcr.io` 获取版本、证明和镜像，这些目前都协商经典密钥交换，构建证明使用 ECDSA P-256 证书签名。无论如何，`release.json.sig` 都是版本中可以用 ML-DSA-87 验证的部分。
- **应用和浏览器。** 应用的 TLS 库决定它提供什么：Chrome、Edge、Firefox 和 Safari 会提供 `X25519MLKEM768`，Go 1.24、OpenSSL 3.5、rustls 和 Node.js 24 也是如此。较旧的版本使用经典组连接。

## 检查安装实例

`kaeso-instance tls check` 使用网关自己的 TLS 设置连接各个地址，并打印每个地址协商出的结果。不给地址时，它检查设置中出现的每个 TLS 地址。请在网关容器中运行，带上您的域名和任意一个服务商：

```bash
docker compose exec gateway kaeso-instance tls check https://kaeso.example.com https://api.openai.com
```

```text
ADDRESS	TLS	KEY EXCHANGE	POST-QUANTUM	CERTIFICATE
kaeso.example.com:443	TLS 1.3	X25519MLKEM768	yes	ECDSA P-256
api.openai.com:443	TLS 1.3	X25519MLKEM768	yes	ECDSA P-256
2 of 2 addresses settled on a post-quantum key exchange.
```

加上 `--require-post-quantum` 后，只要有一个地址没有协商出后量子密钥交换，它就以 1 退出，可用于定期检查。使用 OpenSSL 3.5 或更高版本时，`openssl s_client -connect kaeso.example.com:443 -groups X25519MLKEM768` 会打印 `Negotiated TLS1.3 group: X25519MLKEM768`，`-starttls postgres` 或 `-starttls smtp` 可以用同样的方式检查数据库或邮件服务器。

如果现在就要求 KPMR 目录带有 ML-DSA-87 签名，请把 KPMR 的 ML-DSA-87 密钥以其密钥 ID 加入 `KAESO_KPMR_PUBLIC_KEYS`，即 `kpmr-2026-10:ml-dsa-87:<base64 key>`（[配置](configuration.md#kpmr)）；该密钥连同其算法列在 `https://kpmr.kaeso.app/v1/keys.json` 中。此后，没有有效 ML-DSA-87 签名的目录会被拒绝，网关继续使用已有的数据。
