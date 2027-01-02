---
title: 服务商密钥
description: 连接组织的模型服务商密钥，并选择各项目使用哪个密钥。
order: 1
---

连接组织用于 [Kaeso 所调用的模型服务商](../concepts/supported-providers.md)的密钥，让组织的项目可以调用这些服务商的模型。Kaeso 使用实例的主密钥加密存储每个密钥，添加后不再显示。应用永远看不到这些密钥，而是使用 [API 密钥](api-keys.md)调用 Kaeso。

## 添加密钥

按以下步骤添加密钥：

1. 在**服务商**页面上选择**添加服务商密钥**。
2. **此密钥属于哪个服务商？** 搜索并选择服务商。已有密钥的服务商排在前面，并显示其密钥数量。
3. 粘贴密钥并为其命名，例如 `Production`。对话框会链接到服务商创建密钥的页面，[支持的服务商](../concepts/supported-providers.md)也列出了这些页面。
4. 如果该服务商已有默认密钥，选择新密钥是否成为默认密钥。

**服务商**页面的**服务商密钥**中列出组织已有密钥的服务商。在组织添加第一个密钥之前，该页面会介绍服务商密钥，并提供**添加服务商密钥**。密钥超过八个时，列表上方的搜索框可按服务商、密钥或项目名称查找。旁边的**自定义服务商**列出组织自行添加的服务器（[自定义服务商](custom-providers.md)）。

对服务商密钥的每种操作都需要相应的权限：

| 操作 | 权限 |
| --- | --- |
| 添加密钥 | **添加服务商密钥** |
| 测试、替换、重命名、分配密钥或将其设为默认 | **更改服务商密钥** |
| 删除密钥 | **删除服务商密钥** |

除删除外，每项操作还需要近期登录。

## 需要额外信息的密钥

大多数服务商只需要一个密钥值。以下服务商还需要位置、账户或登录方式：

### 添加 Google Cloud 服务账号密钥

对于 Gemini Enterprise Agent Platform，服务商密钥可以是快速模式 API 密钥，也可以是 Google Cloud 服务账号的 JSON 密钥。快速模式密钥只能调用快速模式列出的 Gemini 模型。服务账号密钥可以调用平台向其项目提供的所有模型。

1. 在 Google Cloud 控制台的 **IAM & Admin → Service accounts** 下，在要为请求付费的项目中创建服务账号。为它授予 **Agent Platform User**（`roles/aiplatform.user`）角色，这是能调用模型的最小角色（[访问控制](https://docs.cloud.google.com/gemini-enterprise-agent-platform/machine-learning/general/access-control)）。
2. 打开该服务账号，依次选择 **Keys → Add key → Create new key → JSON**。Google 会下载密钥文件。2024 年 5 月以后创建的组织默认用策略 `iam.disableServiceAccountKeyCreation` 禁止创建密钥；组织策略管理员可以为该项目放开（[创建和删除服务账号密钥](https://docs.cloud.google.com/iam/docs/keys-create-delete)）。
3. 在 Kaeso 的**服务商**页面选择**添加服务商密钥**，然后选择 **Gemini Enterprise Agent Platform**，再选择**服务账号密钥**。
4. 粘贴密钥文件的内容或选择该文件，选择一个**位置**，并为密钥命名。`global` 提供的模型最多；如果请求必须留在某个区域，请选择该区域，或选择 `us` 或 `eu`。

Kaeso 会检查该文件是否为 `token_uri` 为 `https://oauth2.googleapis.com/token` 的服务账号密钥，否则拒绝。它像其他密钥一样加密保存整个文件，之后不再显示；密钥的侧滑面板显示服务账号的电子邮件地址、所属项目、位置以及密钥 ID 的末四位。每个请求中，Kaeso 用该密钥签署令牌请求，在 Google 换取有效期一小时的访问令牌，并在内存中保留该令牌，直到过期前五分钟。Google 拒绝该密钥时，应用会收到服务商密钥被拒绝的错误。

要调用其他位置，请在密钥菜单中选择**编辑**。要为同一个服务账号使用新的密钥文件，请选择**替换**。Kaeso 保存密钥后，请删除您下载的文件。

### Cloudflare AI Gateway 密钥

对于 Cloudflare AI Gateway，服务商密钥是 Cloudflare API 令牌，并注明其调用的账户，以及可选的请求所经过的网关。

1. 在 Cloudflare 控制台中，于 **My Profile → API Tokens** 或账户的 **Manage account → Account API Tokens** 下，为该账户创建一个具有 **Account → Workers AI → Read** 权限的令牌。每个模型请求都需要此权限，第三方模型也一样（见 [REST API](https://developers.cloudflare.com/ai-gateway/usage/rest-api/#authentication)）；只有 AI Gateway 权限的令牌会被拒绝。
2. 从账户主页或控制台地址中复制账户 ID（见[查找账户和区域 ID](https://developers.cloudflare.com/fundamentals/account/find-account-and-zone-ids/)）。
3. 在 Kaeso 的**服务商**页面选择**添加服务商密钥**，然后选择 **Cloudflare AI Gateway**，粘贴令牌和账户 ID。
4. 可选填写**网关**：该账户某个网关的 ID。请求随后经过该网关，使用其日志、缓存、速率限制和防护规则，并可调用其别名（`custom/…`）和动态路由（`dynamic/…`）。未填写时，第三方模型的请求经过账户的 `default` 网关，Cloudflare 会在第一次此类请求时创建该网关；Workers AI 模型则被直接调用，不经过网关。

第三方模型使用账户的 Unified Billing 额度付费，或使用网关上以别名 `default` 存储的服务商密钥付费（见[自带密钥](https://developers.cloudflare.com/ai-gateway/configuration/bring-your-own-keys/)）。两者都没有时，Cloudflare 会回复余额不足，应用会收到因计费原因被拒绝的服务商密钥。Workers AI 模型通过 Workers AI 计费，即使账户没有额度也可以使用。

密钥的侧滑面板显示账户 ID 和网关。要把密钥改到其他账户或网关，请在其菜单中选择**编辑**。

### Amazon Bedrock 密钥

对于 Amazon Bedrock，服务商密钥注明其请求运行所在的区域，并以三种方式之一登录。在**服务商**页面选择**添加服务商密钥**，然后选择 **Amazon Bedrock**，并回答 **Kaeso 如何登录 Amazon Bedrock？**：

- **Bedrock API 密钥。** 在 [Amazon Bedrock 控制台](https://console.aws.amazon.com/bedrock/)中选择 **API keys**，然后在 **Long-term API keys** 或 **Short-term API keys** 下生成密钥（见 [Bedrock API 密钥](https://docs.aws.amazon.com/bedrock/latest/userguide/api-keys.html)）。长期密钥以 `ABSK` 开头，有效期至您设置的到期时间。短期密钥以 `bedrock-api-key-` 开头，最多有效 12 小时，且只能在生成它的区域使用，因此请在它过期前在 Kaeso 中替换它。粘贴密钥并选择其**区域**：密钥调用其模型的区域；对于短期密钥，即生成它的区域。
- **访问密钥。** IAM 用户的访问密钥，在 AWS 控制台的 **Security credentials** 下创建（见[管理访问密钥](https://docs.aws.amazon.com/IAM/latest/UserGuide/id_credentials_access-keys.html)）。填写**访问密钥 ID** 和**秘密访问密钥**；对于临时凭证，还要填写**会话令牌**，临时凭证过期后即失效。Kaeso 用它们以 [Signature Version 4](https://docs.aws.amazon.com/IAM/latest/UserGuide/reference_sigv4.html) 为每个请求签名；密钥的侧滑面板显示访问密钥 ID。
- **网关的 AWS 身份。** 仅对实例管理员显示，且仅在实例通过 `aws.ambient_credentials` 允许时可用（见[配置](../self-hosting/configuration.md#服务商调用)）。Kaeso 使用其运行时的 AWS 身份为每个请求签名：按 AWS SDK 的顺序依次为 `AWS_*` 环境变量、Web 身份令牌（EKS 上服务账户的 IAM 角色）、ECS 或 EKS 的容器角色，以及 EC2 实例角色。填写**要代入的角色**后，Kaeso 改为通过 STS `AssumeRole` 登录；角色的信任策略要求时，还要填写**外部 ID**。Kaeso 会在临时凭证过期前五分钟续期。密钥的侧滑面板显示角色名称，没有角色时显示 `gateway`。

密钥的身份需要对其调用的模型拥有 `bedrock:InvokeModel` 权限，流式回复还需要 `bedrock:InvokeModelWithResponseStream`（见[端点](https://docs.aws.amazon.com/bedrock/latest/userguide/endpoints.html)）。密钥能调用哪些推理配置文件（例如 `us.anthropic.claude-sonnet-5` 或 `global.openai.gpt-6-sol`）取决于其区域：`us.` 配置文件可从美国的区域调用，`eu.` 配置文件可从欧洲的区域调用（见[跨区域推理](https://docs.aws.amazon.com/bedrock/latest/userguide/cross-region-inference.html)）。

密钥的侧滑面板显示区域。要把密钥改到其他区域，请在其菜单中选择**编辑**。

### Azure 密钥

对于 Azure，服务商密钥属于某个 Azure OpenAI 或 Foundry 资源，并注明该资源的端点。它可以用资源密钥登录，也可以用 Microsoft Entra ID 服务主体登录。在**服务商**页面选择**添加服务商密钥**，然后选择 **Azure**，并回答 **Kaeso 如何登录 Azure？**：

- **资源密钥。** 在 [Azure 门户](https://portal.azure.com/)中打开该资源及其 **Resource Management → Keys and Endpoint** 页面（见[查找密钥和端点](https://learn.microsoft.com/en-us/azure/ai-services/authentication)）。复制 **KEY 1** 或 **KEY 2**，以及 **Endpoint**，例如 `https://example.openai.azure.com`。以 `.services.ai.azure.com` 或 `.cognitiveservices.azure.com` 结尾的端点也可以，一并粘贴的 `/openai/v1` 会被去掉。粘贴密钥和端点。Kaeso 把密钥放在 `api-key` 中发送。
- **Microsoft Entra ID。** 适用于关闭了密钥访问的资源。在 [Microsoft Entra 管理中心](https://entra.microsoft.com/)的 **App registrations** 下注册应用并为其添加客户端密码；在资源上为该应用分配 **Cognitive Services OpenAI User** 角色。填写**目录（租户）ID**（或租户的某个域名）、**应用程序（客户端）ID**、客户端密码的值以及资源的端点。Kaeso 通过[客户端凭据授予](https://learn.microsoft.com/en-us/entra/identity-platform/v2-oauth2-client-creds-grant-flow)用密码换取访问令牌，范围为 `https://cognitiveservices.azure.com/.default`，除非您选择 `https://ai.azure.com/.default`，并把每个令牌作为 Bearer 发送。令牌在过期前五分钟续期。Entra ID 拒绝密码时（例如密码已过期），该密钥显示**已退出登录**，可以更改服务商密钥的人会收到邮件，**替换**可以填写新的密码。

Kaeso 调用该资源的 OpenAI v1 API，即 `{endpoint}/openai/v1`。请求指定的是该资源的部署：Kaeso 发送模型 ID，部署名称不同时发送模型的**服务商模型 ID**（[更改模型的参数](models-and-aliases.md#更改模型的参数)）。

密钥的侧滑面板显示端点的主机名；对于服务主体，还会显示租户和客户端 ID 的最后四个字符。要把密钥改到其他资源，请在其菜单中选择**编辑**并填写另一个资源的端点；同一资源的新密钥会保留端点。

## 使用账户登录

OpenAI 和 SpaceX 也接受个人套餐来代替 API 账户：您用 ChatGPT 或 Grok 账户登录，其请求就会使用该套餐。

> [!WARNING]
> 只使用您自己的账户；共享账户违反 OpenAI 和 SpaceX 的条款。Grok 账户属于实验性功能：xAI 可能会更改其登录方式。

### 使用 ChatGPT 账户登录

对于 OpenAI，服务商密钥也可以是一个 ChatGPT 账户。其请求随后使用该账户的 ChatGPT 套餐，而不是 OpenAI API 账户，并受套餐限额约束。

1. 在**服务商**页面上选择**添加服务商密钥**，然后选择 **OpenAI**。
2. 选择 **ChatGPT 账户**。如果 OpenAI 已有默认密钥，选择该账户是否成为默认密钥。
3. 为密钥命名并选择**继续使用 ChatGPT**。ChatGPT 会在新标签页中打开（从 Kaeso 应用登录时，在您的浏览器中打开）：登录并批准 Kaeso。
4. 该标签页随后会转到一个以 `http://127.0.0.1` 开头、无法加载的地址。这是正常的。从地址栏复制该地址。
5. 将其粘贴到**页面地址**中，然后选择**添加账户**。

请在十分钟内由发起者本人完成。Kaeso 会检查该地址，向 OpenAI 登录该账户，并像其他密钥一样加密保存其令牌。Kaeso 会在令牌过期前自动续期；如果该账户在过去一周内用过，会提前在后台续期，因此请求不必等待 OpenAI。如果 OpenAI 提前拒绝令牌，Kaeso 会续期一次并重新发送请求。

ChatGPT 账户按 OpenAI 的套餐使用规则处理请求：

- 每个请求都以 OpenAI 不保存的流的形式发送到 `https://api.openai.com/v1/responses`，与实例为 OpenAI 设置的基础 URL 无关。对于需要单个回复的应用，Kaeso 会把流合并为一个回复。
- Kaeso 会省略套餐拒绝的字段：`temperature`、`top_p`、输出和工具调用的限额、`metadata`、`truncation`、用户 ID 以及其他[预览版限制](https://developers.openai.com/siwc/token-sharing-open-source/preview-limitations)。
- 应用的输出上限依然有效：估算的输出一旦达到上限，Kaeso 就会自行结束回复，如同模型在 `max_tokens` 处停止一样，并停止套餐在该回复上的工作。
- 图片、语音合成、转写、嵌入和 Token 计数需要 API 密钥；Kaeso 会在发送任何内容之前为该账户拒绝这些请求，并在错误中说明原因。
- Codex 的子智能体可以正常工作：套餐的路由会拒绝智能体之间的消息，Kaeso 会把它们变成该路由接受的项（[Codex 智能体消息](../development/kpp/codex.md#智能体消息)）。
- 套餐在对话中接受文本、图片和文件。含有音频、生成的图片或加密工具输出的对话会转到项目的下一个密钥，例如 API 密钥；没有其他密钥时，应用会收到 OpenAI 的错误。
- ChatGPT 会限制每个应用可以使用多少套餐的每周用量。要更改 Kaeso 的份额，请在 ChatGPT 中打开 **Settings > Usage**，然后在 **App limits** 下为 Kaeso 选择 **Manage limits**。Kaeso 无法看到该份额。在 ChatGPT Business 工作区中，管理员也可以设置上限，只有管理员才能提高它。
- 套餐达到用量上限或 Kaeso 的份额用完时，请求会转到项目的下一个密钥。没有其他密钥时，应用会收到 `429`，其中说明这两种原因并链接到 [ChatGPT 的用量设置](https://chatgpt.com/settings/usage)。
- **检查可用性**只提供该账户在其套餐中列出的模型。

### 使用 Grok 账户登录

对于 SpaceX，服务商密钥也可以是一个 Grok 账户。只要其套餐包含 API 访问权限，其请求随后就使用该账户的 Grok 套餐，而不是 xAI API 账户。

1. 在**服务商**页面上选择**添加服务商密钥**，然后选择 **SpaceX**。
2. 选择标有**实验性**的 **Grok 账户**。如果 SpaceX 已有默认密钥，选择该账户是否成为默认密钥。
3. 为密钥命名并选择**获取登录代码**。对话框会显示一个代码、一个指向 xAI 登录页面的链接以及该链接的二维码。
4. 在任意设备上打开该页面，登录 Grok 并输入代码。
5. 您批准后，Kaeso 会自动添加该密钥。如果您拒绝或代码过期，请选择**获取新代码**。

请在十分钟内由发起者本人完成。Kaeso 会像其他密钥一样加密保存该账户的令牌，并在令牌过期前自动续期：如果该账户在过去一周内用过，会提前在后台续期，否则在最后两分钟内续期。如果 xAI 提前拒绝令牌，Kaeso 会续期一次并重新发送请求。

Grok 账户像 xAI API 密钥一样处理请求，使用该账户的令牌发送到 `https://api.x.ai/v1`，与实例为 SpaceX 设置的基础 URL 无关。如果 xAI 因套餐不含 API 访问权限而拒绝该账户，该密钥会显示**无 API 访问权限**，其请求会失败。

## 选择项目使用的密钥

每个服务商有一个默认密钥，所有未分配密钥的项目都使用它。为服务商添加的第一个密钥会成为默认密钥。要更换默认密钥，在另一个密钥的菜单中选择**设为默认**。

要让部分项目使用其他密钥，在该密钥的菜单中选择**分配给项目**并选择项目。这些项目随后会用该密钥而非默认密钥调用该服务商。

一个项目可以使用同一服务商的多个密钥，例如速率限制可以叠加的多个账户，或位于多个区域的 Azure 资源：把每个密钥都分配给它即可。之后 Kaeso 会把项目的请求分配到这些密钥上，或依次使用它们：

- **每个调用方固定使用一个密钥。** 每个调用方（按其 API 密钥、服务账户或成员）会抽取项目的一个密钥并一直使用它，使服务商的提示缓存继续生效。
- **优先级。** 每个调用方都从**在 … 中的优先级**（1 到 100）数字最小的密钥开始。当这些密钥都无法应答时，由数字更大的密钥应答。要先用完一个密钥再用下一个，请将第一个的优先级设为 1，第二个设为 2，依此类推。
- **权重。** 在同一优先级的密钥中，**在 … 中的权重**（1 到 100）更高的密钥会被更多调用方抽中，按权重成比例。
- **故障转移。** 某个密钥被拒绝、已退出登录、余额不足或受到速率限制时，请求会先转到项目的下一个密钥，然后别名才会回退到其他模型。该密钥随后会等待：速率限制时等到服务商的 `retry-after`，其他情况等五分钟。余额不足的密钥仍可用于免费模型（所有价格均为 `0`）；达到某个免费模型限制的密钥只对该模型等待。密钥的账户不支持的请求（例如使用 ChatGPT 套餐请求嵌入）也会转到下一个密钥，且不需要等待。
- **所有网关保持一致。** 同一安装中的每个网关看到相同的抽取结果和相同的等待中的密钥。
- **较长的工作固定使用一个密钥。** 视频任务、批处理和实时会话始终使用项目的第一个密钥：优先级数字最小的密钥，有多个时为最先分配的那个。

## 替换、重命名或删除密钥

列表按服务商显示密钥及其最后四个字符（账户则显示其套餐），以及每个密钥的上次使用时间。有多个密钥的服务商列在这些密钥上方，并显示合计。供所有项目使用的密钥不作说明；仅供部分项目使用的密钥会注明项目名称或数量，无人使用的密钥显示**无项目**。与组织同名的密钥，其名称只显示在其侧滑面板中。

选择一个密钥即可打开其侧滑面板：哪些项目在使用它、费用是多少、上次使用时间、由谁添加，以及它的登录方式，例如账户的电子邮件地址、区域或端点。Grok 账户在此标记为**实验性**。

如果您有权查看组织的用量和费用，列表还会显示每个密钥最近 30 天的费用，费用最高的服务商排在最前。**$0.00** 表示密钥已使用但没有产生费用，短横线表示没有请求。没有这些权限时，列表按名称排序。需要处理的密钥始终排在最前。

密钥菜单位于其侧滑面板中，在较宽的窗口中也位于列表中，提供以下操作：

- **测试密钥。** 用该密钥读取服务商的模型列表，询问服务商是否接受该密钥：显示服务商接受该密钥及其列出的模型数量，或显示服务商的拒绝信息，该信息随后也会反映在密钥所在的行中。不产生任何费用。如果服务商在密钥调用的位置不列出模型（例如 Amazon Bedrock），则无法判断；只有模型请求才能确认该密钥。
- **替换。** 为同一个密钥换上新的密钥值，例如在服务商处轮换之后；服务账号密钥则换上新的 JSON 密钥文件。
- **重新登录。** 用于账户：重新登录同一个账户，例如在其显示**已退出登录**或**无 API 访问权限**之后，并结束其之前在 OpenAI 或 xAI 的会话。
- **管理用量。** 用于 ChatGPT 账户：打开 ChatGPT 的用量设置，账户所有者可在其中查看和限制 Kaeso 的用量。
- **重命名。** 更改控制台中显示的名称。服务账号密钥的这一项为**编辑**，还可以更改位置；Cloudflare AI Gateway 密钥的**编辑**还可以更改账户和网关，Amazon Bedrock 密钥的**编辑**还可以更改区域。
- **删除。** 移除密钥。其项目中没有该服务商其他密钥的改回使用默认密钥。对于账户，Kaeso 还会结束其在 OpenAI 或 xAI 的会话。

当服务商对请求答复密钥错误或已吊销时，该密钥会显示**已被拒绝**；旁边显示从何时开始，有权更改服务商密钥的人还会看到**替换**；其他人会看到可以向谁求助。缺少某个模型的权限、余额用尽或速率限制不算在内。替换密钥或通过**测试密钥**会立即清除该标记；否则由首个成功的请求清除，最早在被拒绝一分钟之后。

当服务商结束了账户的会话时，例如其所有者在 ChatGPT 中断开了 Kaeso，该账户会显示**已退出登录**。当 xAI 拒绝 Grok 账户的套餐时，该账户会显示**无 API 访问权限**。这两种情况下，账户的请求都会失败，直到拥有**更改服务商密钥**权限的人选择**重新登录**。

当服务商连续三次拒绝某个密钥，或结束某个账户的会话时，Kaeso 会给所有拥有**更改服务商密钥**权限的人发送邮件。邮件写明服务商、密钥及其末四位或账户、使用它的项目、服务商的回复、各次拒绝的时间以及密钥的最近使用时间，便于读者决定替换密钥、为账户充值还是重新登录（[选择接收的邮件](account.md#选择接收的邮件)）。

删除默认密钥时，该服务商最近添加的另一个密钥会成为默认密钥。如果没有其他密钥，对该服务商的请求将失败。对话框会说明具体情况。

> [!NOTE]
> 项目使用的密钥决定了服务商为其提供哪些模型。添加、替换、分配、删除密钥或将其设为默认，都会把该服务商的模型在所有项目中的[可用性](models-and-aliases.md#可用性)重置为**未检查**。

## 下一步

- [模型和别名](models-and-aliases.md)：添加项目可调用的模型。
- [API 密钥](api-keys.md)：创建应用调用 Kaeso 所用的密钥。
