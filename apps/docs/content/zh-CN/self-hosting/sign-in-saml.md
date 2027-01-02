---
title: SAML 单点登录
nav: SAML
description: 通过 SAML 2.0 连接组织的身份提供商，附 Okta、Microsoft Entra ID 和 Google Workspace 的设置步骤。
order: 10
---

组织的单点登录连接使用 OpenID Connect 或 SAML 2.0。本页介绍 SAML 特有的内容。登录之后的一切对两者都相同：已验证的邮箱域名、新成员的角色、组规则、**要求单点登录**、SCIM 和受管理的账户（[登录和单点登录](sign-in.md)）。

## 在身份提供商处登记什么

组织的**安全**页面会显示两个地址，在您连接任何内容之前就会显示：

| Kaeso 中 | 身份提供商处 | 示例 |
| --- | --- | --- |
| **ACS URL** | 断言使用者服务、回复 URL 或单点登录 URL | `https://kaeso.example.com/platform/v1/auth/saml/org_…/acs` |
| **实体 ID** | 受众、标识符或 SP 实体 ID | `https://kaeso.example.com/platform/v1/auth/saml/org_…/metadata` |

实体 ID 的地址也提供 Kaeso 自己的元数据，供需要导入的身份提供商使用。Kaeso 通过 HTTP-Redirect 发送未签名的登录请求，并通过 HTTP-POST 接收答复。它要求断言经过签名。

## 连接身份提供商

在**安全**下选择**身份提供商**旁的**连接**，然后选择 **SAML 2.0**：

1. **您的身份提供商在哪里？** 将 **ACS URL** 和**实体 ID** 复制到身份提供商的应用中。
2. **身份提供商的元数据在哪里？** 输入应用的元数据 URL，或粘贴其元数据 XML。
3. **哪些值标识用户？** 按下文选择名称 ID 格式和属性。
4. 邮箱域名、新成员的角色和登录按钮，与 OpenID Connect 相同（[单点登录](../console/single-sign-on.md)）。

请在身份提供商处选择与 Kaeso 中相同的名称 ID 格式。Kaeso 会在每个请求中注明其格式，Okta 和 Google Workspace 会拒绝格式与应用不符的请求。

| 名称 ID 格式 | 适用情况 |
| --- | --- |
| **电子邮件地址** | 名称 ID 就是用户的地址。这是默认值。 |
| **持久 ID** | 身份提供商有一个永不变化的 ID。此时请同时指定电子邮件属性。 |
| **未指定** | 身份提供商发送其他类型的名称 ID。 |

属性是可选的。**电子邮件属性**指定地址的来源；留空时，名称 ID 即为地址。**姓名属性**为新账户提供显示名称。**组属性**为[组规则](../console/single-sign-on.md#根据身份提供方的组授予角色和项目)提供数据；留空时，Kaeso 读取与规则声明同名的属性。

Kaeso 将账户与身份提供商的实体 ID 和用户的名称 ID 关联，而不是与地址关联。临时名称 ID 每次登录都会变化，因此 Kaeso 会拒绝它。以后更改格式会改变所有人的名称 ID，成员需要重新关联账户。在 OpenID Connect 和 SAML 之间切换，或换成另一个实体 ID，效果相同，并会结束旧连接登录的会话。

## 证书和元数据

Kaeso 从身份提供商的元数据中读取登录地址和签名证书。元数据的来源决定证书更换如何到达 Kaeso：

- **来自地址**时，Kaeso 会在保存时、每六小时一次，以及答复签名无法验证时（最多每五分钟一次）读取元数据。因此新证书无需您操作即可生效。审计日志将每次更改记录为 `security.sso_update`，并带有 `"by": "metadata"`。
- **粘贴的元数据**不会自行更改。请由所有者在身份提供商同时列出旧证书和新证书时、在它改用新证书签名之前，粘贴新的元数据。

证书决定谁的登录有效。因此，只有所有者可以为已连接的身份提供商添加证书或其他元数据地址；从已存储地址读取的更改无需任何人操作。如果由不是所有者的管理员连接 SAML 身份提供商，成员需要重新关联账户，即使该实体 ID 是组织以前用过的。

实体 ID 不同的元数据来自另一个身份提供商，因此 Kaeso 不会从地址接受它；请重新保存连接。一个连接最多保留四个签名证书。**安全**页面会显示每个证书的 SHA-256 指纹和到期日期。Kaeso 依据密钥而不是到期日期检查签名，因为 SAML 身份提供商常用自签名证书签名。

Kaeso 会拒绝要求签名请求的元数据（`WantAuthnRequestsSigned="true"`），因为它不对自己的请求签名。从私有网络地址读取元数据需要 [`auth.oidc_allow_private_networks`](configuration.md#登录)，与 OpenID Connect 发现相同。

## Kaeso 检查什么

每个答复都必须通过以下全部检查，否则登录页会显示 `answer_unverified`：

- 断言或包含它的响应由连接的某个证书签名：RSA 或 ECDSA，配合 SHA-256、SHA-384 或 SHA-512，一个封装引用，排他规范化。Kaeso 拒绝 SHA-1、HMAC 签名和任何其他转换。答复中的每个签名都必须通过验证。
- 答复只包含一个断言，且没有其他签名。Kaeso 拒绝会带入实体的 `DOCTYPE` 和加密断言。
- `Destination` 和 `Recipient` 为 **ACS URL**，受众为**实体 ID**，颁发者为身份提供商的实体 ID。
- `InResponseTo` 指向 Kaeso 从此浏览器发送的请求。没有对应请求的答复需要下文的开关。
- 断言当前有效（允许一分钟的时钟偏差），且在过去五分钟内签发。
- 每个断言只能让人登录一次。Kaeso 会在断言过期前记住其 ID，并在实例的所有网关间共享。

Kaeso 将名称 ID 和属性值作为完整文本读取，因此值中的注释无法截断地址。

## 从身份提供商发起的登录

身份提供商的应用启动器（例如 Okta 仪表板或 Google 的应用网格）会发送一个并非由 Kaeso 请求的答复。除非连接开启了**允许从身份提供商的应用启动器登录**，否则 Kaeso 会拒绝它。这样的答复从任何浏览器发送都有效。持有答复的人可以把它发送到另一个人的浏览器中，让对方以持有者的身份登录。请仅在用户需要启动器中的图块时开启。

Kaeso 会晚一步设置会话：在同一浏览器中由其自身网站发出的请求上设置。因此，从其他网站发送的答复绝不会替换浏览器中另一账户的会话；登录页会改为显示 `signed_in_as_other`。

## 近期登录

对于需要近期登录的操作，Kaeso 会请身份提供商重新登录该用户（`ForceAuthn="true"`）。只有当答复的 `AuthnInstant` 最多早于其 `IssueInstant` 11 分钟时（两者都按身份提供商的时钟），答复才算数。沿用较早登录的身份提供商无法确认，与 OpenID Connect 相同（[近期登录](sign-in.md#近期登录)）。

在[退出登录之后](sign-in.md#退出登录之后)的第一次登录中，Kaeso 也会发送 `ForceAuthn`。从身份提供商处发起的登录此时会回到那里一次，以重新登录该用户。Google Workspace 仍会沿用自己的登录，因此那里的用户在退出登录之后需在 Kaeso 的登录页面输入自己的地址。

## Okta

1. 在 Admin Console 中，前往 **Applications** › **Applications**，选择 **Create App Integration**。选择 **SAML 2.0**。
2. 将 **ACS URL** 填入 **Single sign-on URL**，将**实体 ID** 填入 **Audience URI (SP Entity ID)**。保留 **Use this for Recipient URL and Destination URL**。
3. 将 **Name ID format** 设为 `EmailAddress`，**Application username** 设为 `Email`，并在 Kaeso 中选择**电子邮件地址**。
4. 添加属性声明 `email`（`user.email`）和 `displayName`（`user.displayName`）。如需组规则，添加带筛选条件的组属性声明 `groups`。
5. 在应用的 **Sign On** 选项卡上，将 **Metadata URL** 复制到 Kaeso，并在 **Assignments** 选项卡上分配用户。

## Microsoft Entra ID

1. 在 Microsoft Entra 管理中心，前往 **Enterprise applications** › **New application** › **Create your own application**。选择 **Integrate any other application you don't find in the gallery (Non-gallery)**。
2. 打开 **Single sign-on**，选择 **SAML** 并编辑 **Basic SAML Configuration**。将**实体 ID** 填入 **Identifier (Entity ID)**，将 **ACS URL** 填入 **Reply URL (Assertion Consumer Service URL)**。
3. 在 **Attributes & Claims** 下，名称 ID 默认是用户主体名称，它不一定是地址。请在 Kaeso 中将 `http://schemas.xmlsoap.org/ws/2005/05/identity/claims/emailaddress` 填为**电子邮件属性**。
4. 对于姓名，将 `http://schemas.microsoft.com/identity/claims/displayname` 填为**姓名属性**。如需组规则，添加组声明，并将 `http://schemas.microsoft.com/ws/2008/06/identity/claims/groups` 填为**组属性**。Entra 发送的是组的对象 ID，因此请用它们编写规则。
5. 在 **SAML Certificates** 下，将 **App Federation Metadata Url** 复制到 Kaeso，并在 **Users and groups** 下分配用户。

## Google Workspace

1. 在 Google 管理控制台中，前往 **Apps** › **Web and mobile apps** › **Add app** › **Add custom SAML app**。
2. 在 **Google Identity Provider details** 页面上下载元数据。Google 不提供元数据地址，因此请将文件中的 XML 粘贴到 Kaeso。
3. 在 **Service provider details** 中，输入 **ACS URL** 和**实体 ID**。将 **Name ID format** 设为 `EMAIL`，将 **Name ID** 设为 **Basic Information** › **Primary email**。
4. 在 **Attribute mapping** 下，将 **Primary email** 映射到 `email`。如需组规则，在 **Group membership** 下选择群组，并将应用属性命名为 `groups`。
5. 在 **User access** 下，为登录 Kaeso 的用户开启该应用。

Google 只发送您在第 4 步中选择的群组。如需更换其证书，请在应用设置中添加新证书，然后由所有者重新粘贴元数据。

## 下一步

- [登录和单点登录](sign-in.md)：谁通过身份提供商登录，以及登录后可以打开什么。
- [组织和项目](../console/organizations-and-projects.md)：验证您的邮箱域名并设置组规则。
- [SCIM 预配](../api/scim.md)：让身份提供商添加和移除它所管理的账户。
