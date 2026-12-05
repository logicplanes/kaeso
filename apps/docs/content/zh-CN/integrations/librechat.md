---
title: LibreChat
description: 在 LibreChat 中以自定义端点提供项目中的模型。
---

[LibreChat](https://www.librechat.ai/docs) 可以在其 `librechat.yaml` 中把 Kaeso 作为自定义端点。先把密钥以 `KAESO_API_KEY` 写入 LibreChat 的 `.env`，再添加端点：

```yaml
version: 1.3.19
cache: true
endpoints:
  custom:
    - name: "Kaeso"
      apiKey: "${KAESO_API_KEY}"
      baseURL: "https://kaeso.example.com/v1"
      models:
        default: ["claude-haiku-4-5"]
        fetch: true
      titleConvo: true
      titleModel: "claude-haiku-4-5"
      modelDisplayLabel: "Kaeso"
```

重启 LibreChat。模型菜单中会出现 **Kaeso**，列出该密钥可调用的每个模型。回复随模型生成以流式显示，LibreChat 用 `titleModel` 为每个会话命名。使用 Docker 时，按 [LibreChat 指南](https://www.librechat.ai/docs/configuration/librechat_yaml)挂载该文件。

## 选择模型

`fetch: true` 会列出 Kaeso [`GET /v1/models`](../api/model-api.md#列出模型) 返回的模型：先是该密钥可调用的目录模型，再是项目的别名。`default` 是 LibreChat 无法获取列表时显示的模型。

若要少提供一些模型，可在[创建密钥](../console/api-keys.md#创建密钥)时把它限制为这些模型。也可以设置 `fetch: false`，在 `default` 中列出模型。

## 在日志中查找会话

每条消息都是项目[请求日志](../console/request-logs.md)中的一个请求，带有模型、Token 和费用。LibreChat 生成标题的调用也是请求，模型为 `titleModel`。给 LibreChat 一个专用密钥，让它的用量和限额与其他应用分开。

## 下一步

- [API 密钥](../console/api-keys.md)：为 LibreChat 创建密钥，并限制为它提供的模型。
- [限额和预算](../console/limits-and-budgets.md)：限制 LibreChat 的花费上限。
- [别名路由](../concepts/alias-routes.md)：提供一个模型名称，第一个模型失败时回退到另一个模型。
