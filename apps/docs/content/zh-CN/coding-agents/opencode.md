---
title: 连接 OpenCode
nav: OpenCode
description: 用项目中的模型将 OpenCode 连接到您的实例。
order: 4
---

OpenCode 可以把 Kaeso 作为兼容 OpenAI 的服务商，并使用项目中的模型。一条命令即可连接：

```bash
kaeso setup opencode --instance kaeso.example.com
```

## 用一条命令设置

`kaeso setup opencode` 会为 OpenCode 创建密钥并写入 `~/.config/opencode/opencode.json`：一个包含项目聊天模型的 `kaeso` 服务商，以及通过 `{file:…}` 从仅您可读的文件中读取的密钥（[连接编程工具](../cli/setup.md)）。它使用带 `npm` 和 `options` 的 `provider` 形式，OpenCode 1 和 2 都能读取。它还会在旁边写入插件 `plugin/kaeso-repository.js`，用于指明您所在的仓库和分支。`kaeso setup --undo` 会将这些文件恢复原样。

## 手动设置

[OpenCode](https://opencode.ai/docs/providers/) 可以把 Kaeso 作为服务商。下面的示例使用 OpenCode 2 自己的形式，即带 `package` 和 `settings` 的 `providers`，它还能标记决策模型。用空条目列出聊天模型。OpenCode 以 System One 格式调用决策模型，Kaeso 在 `/v1/systemone` 提供该格式，因此请用 `type: "decision"` 标记每个[决策模型](../api/decisions.md)：

```jsonc
{
  "$schema": "https://opencode.ai/config.json",
  "providers": {
    "kaeso": {
      "name": "Kaeso",
      "env": ["KAESO_API_KEY"],
      "package": "@opencode/ai/providers/openai-compatible",
      "settings": { "baseURL": "https://kaeso.example.com/v1" },
      "models": {
        "claude-sonnet-5-5": {},
        "jev-latest": {
          "type": "decision",
          "compatibility": { "mediaInput": "assets" },
        },
      },
    },
  },
}
```

模型的键是它在 Kaeso 项目中的名称。`mediaInput: "assets"` 让 OpenCode 以 System One 资源的形式发送图片，这是 Kaeso 读取的形式；Kaeso 会把图片放到模型服务商要求的位置。

## Kaeso 记录的内容

OpenCode 在 `x-opencode-session-id` 中指明会话。子智能体的会话还会在 `x-opencode-parent-session-id` 中指明启动它的会话，因此子智能体的请求会显示为该会话中的一个智能体（[跟踪会话](../console/request-logs.md#跟踪会话)）。

OpenCode 1 会加载 `kaeso setup` 写入的插件。该插件最多每分钟运行一次 `kaeso setup headers`，并且只为发往 `kaeso` 服务商的请求添加仓库和分支。OpenCode 2 不会加载它。

## 预算提醒

OpenCode 会显示 Kaeso 限额的拒绝消息，其中注明限额及其重置时间：

```text
Error: Budget used up: this key's daily request budget of 20 requests; it resets at …
```

OpenCode 不显示限额请求头，因此不会在拒绝之前提醒。

## 模型列表

OpenCode 列出的是其设置中的模型，而不是实例的模型列表。`kaeso setup` 会写入项目中该密钥可调用的聊天模型；如果您尚未选择模型，还会把第一个设为 OpenCode 的模型。项目的模型变化后，请再次运行该命令。

## 下一步

- [连接编程工具](../cli/setup.md)：查看 `kaeso setup` 写入的每个文件，并撤销这些更改。
- [限额和预算](../console/limits-and-budgets.md)：限制工具可以消耗的 Token 数量或金额。
- [决策 API](../api/decisions.md)：了解 Kaeso 如何以 System One 格式提供决策模型。
