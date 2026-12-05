---
title: Promptfoo
description: 在 Promptfoo 评估中比较项目中的模型。
---

[Promptfoo](https://www.promptfoo.dev/docs/intro/) 通过其 OpenAI 服务商调用 Kaeso。把要比较的每个模型列为一个服务商，并填入 Kaeso 的基础 URL；Promptfoo 从 `KAESO_API_KEY` 读取密钥：

```yaml
prompts:
  - "Answer in one short sentence: {{question}}"
providers:
  - id: openai:chat:claude-haiku-4-5
    config:
      apiBaseUrl: https://kaeso.example.com/v1
      apiKeyEnvar: KAESO_API_KEY
  - id: openai:chat:gpt-5-mini
    config:
      apiBaseUrl: https://kaeso.example.com/v1
      apiKeyEnvar: KAESO_API_KEY
tests:
  - vars:
      question: What is the capital of France?
    assert:
      - type: icontains
        value: Paris
```

把它保存为 `promptfooconfig.yaml`，然后运行评估：

```bash
npx promptfoo@latest eval
```

Promptfoo 会输出一张表格，列出每个模型的回答以及是否通过。`npx promptfoo@latest view` 在浏览器中打开结果。

## 比较不同服务商的模型

`openai:chat:` 之后的部分是该模型在项目中的名称：别名、`provider/model` 或模型 ID。Kaeso 以 OpenAI 的格式提供每个模型，因此一份配置就能并排比较不同服务商的模型。用[别名](../concepts/alias-routes.md)可以按应用实际调用的方式测试一条路由。

## 为评估请求打标签

在每个服务商的 `config` 中添加 `kaeso-tags` 请求头，把评估的请求和应用的流量区分开：

```yaml
config:
  apiBaseUrl: https://kaeso.example.com/v1
  apiKeyEnvar: KAESO_API_KEY
  headers:
    kaeso-tags: eval-capitals
```

之后在[请求日志](../console/request-logs.md#查找请求)中用**标签**筛选器即可找到评估的请求。标签由 1 到 64 个小写字母、数字、`.`、`_`、`:` 和 `-` 组成。其他标签会被 Kaeso 以 400 拒绝，Promptfoo 会在每个测试中显示该错误。

## 下一步

- [模型和别名](../console/models-and-aliases.md)：把要比较的模型加入项目的目录。
- [评估](../console/evals.md)：改为在 Kaeso 内用数据集为模型打分。
- [限额和预算](../console/limits-and-budgets.md)：限制评估所用密钥的花费上限。
