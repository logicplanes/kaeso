import { afterEach, describe, expect, it, vi } from "vitest";
import { formatDate, setFormatLocale } from "@logicplanes/kaeso-ui/format";
import { type Locale } from "~/i18n";
import { applyLanguage } from "~/test/language";
import { errorFromResponse } from "./errors";

const speak = async (l: Locale) => {
  await applyLanguage(l);
  setFormatLocale(l);
};
afterEach(() => speak("en"));

const refusal = (message: string) => new Response(JSON.stringify({ error: { type: "invalid_request", message } }), { status: 409 });

describe("a refusal that lists limits", () => {
  it("names each owner and amount in German, joined the German way", async () => {
    await speak("de");
    const error = await errorFromResponse(
      refusal("First lower the limits that allow more than this one: member usr_01 (1200), key key_1 (5), the project (8)."),
    );
    expect(error.message).toBe("Zuerst die Limits senken, die mehr erlauben als dieses: Mitglied usr_01 (1.200), Schlüssel key_1 (5) und Projekt (8).");
  });

  it("stays as the gateway wrote it when one owner is unknown", async () => {
    await speak("de");
    const message = "First lower the limits that allow more than this one: member usr_01 (1200), the moon (3).";
    expect((await errorFromResponse(refusal(message))).message).toBe(message);
  });
});

describe("a key that can't call models", () => {
  it.each([
    ["This key can't call models; use one that can to run evals.", "This key has no inference access; use a key with inference access to run evals."],
    ["This API key can't call models. Create one that can.", "This API key has Platform API access only. Create a key with inference access to call models."],
  ])("is refused in the person's language, by this gateway and by an older one: %s", async (now, before) => {
    for (const language of ["de", "zh-CN"] as const) {
      await speak(language);
      for (const message of [now, before]) expect((await errorFromResponse(refusal(message))).message).toMatch(language === "de" ? /Schlüssel/ : /密钥/);
    }
    await speak("en");
    expect((await errorFromResponse(refusal(before))).message).toBe(before);
  });
});

describe("a model name several aliases spell", () => {
  const two = "The model `Opus 5.5` does not exist or this key may not use it; it could mean `opus-5.5` or `Opus_5.5`.";
  const three = "The model `Opus 5.5` does not exist or this key may not use it; it could mean `opus-5.5`, `Opus_5.5` or `OPUS-5.5`.";
  const one = "The model `Opus 5.5` does not exist or this key may not use it; it could mean `opus-5.5`.";

  it("names the aliases joined the person's way", async () => {
    expect((await errorFromResponse(refusal(two))).message).toBe(two);
    expect((await errorFromResponse(refusal(three))).message).toBe(three);
    await speak("de");
    expect((await errorFromResponse(refusal(two))).message).toBe(
      "Das Modell `Opus 5.5` gibt es nicht, oder dieser Schlüssel darf es nicht nutzen; gemeint ist vielleicht `opus-5.5` oder `Opus_5.5`.",
    );
    expect((await errorFromResponse(refusal(one))).message).toBe(
      "Das Modell `Opus 5.5` gibt es nicht, oder dieser Schlüssel darf es nicht nutzen; gemeint ist vielleicht `opus-5.5`.",
    );
    await speak("zh-CN");
    expect((await errorFromResponse(refusal(three))).message).toBe("模型 `Opus 5.5` 不存在，或此密钥无权使用；可能是指 `opus-5.5`、`Opus_5.5` 或 `OPUS-5.5`。");
  });

  it("keeps an alias's own Chinese characters unspaced inside its code span", async () => {
    await speak("zh-CN");
    const message = "The model `快速 模型` does not exist or this key may not use it; it could mean `快速-模型` or `快速_模型`.";
    expect((await errorFromResponse(refusal(message))).message).toBe("模型 `快速 模型` 不存在，或此密钥无权使用；可能是指 `快速-模型` 或 `快速_模型`。");
  });

  it("refuses a name that only differs in case, `_` or `-` in German and Chinese", async () => {
    const message = "The alias `opus-5.5` differs from this name only in case, `_` or `-`; choose another name.";
    await speak("de");
    expect((await errorFromResponse(refusal(message))).message).toBe(
      "Der Alias `opus-5.5` unterscheidet sich von diesem Namen nur in Groß- und Kleinschreibung, `_` oder `-`; wählen Sie einen anderen Namen.",
    );
    await speak("zh-CN");
    expect((await errorFromResponse(refusal(message))).message).toBe("别名 `opus-5.5` 与此名称仅在大小写、`_` 或 `-` 上不同；请换一个名称。");
  });
});

describe("a refusal with a budget or a rate", () => {
  it("shows the reset time in the person's format, and a time it can't read as written", async () => {
    await speak("de");
    const resets = await errorFromResponse(refusal("Budget used up: the project's monthly spend budget of 5 USD; it resets at 2026-11-01T00:00:00Z."));
    expect(resets.message).toBe(
      `Budget des Projekts aufgebraucht (Monats-Ausgabenbudget von 5 USD); es wird am ${formatDate("2026-11-01T00:00:00Z", { time: true })} zurückgesetzt.`,
    );
    const unreadable = await errorFromResponse(refusal("Budget used up: the project's monthly spend budget of 5 USD; it resets at soon."));
    expect(unreadable.message).toBe("Budget des Projekts aufgebraucht (Monats-Ausgabenbudget von 5 USD); es wird am soon zurückgesetzt.");
  });

  it("tells the person a request could cross a budget in their language", async () => {
    await speak("de");
    const error = await errorFromResponse(refusal("This request could exceed this key's monthly spend budget of 1 USD; ask for fewer output tokens."));
    expect(error.message).toBe(
      "Diese Anfrage könnte das Limit dieses Schlüssels (Monats-Ausgabenbudget von 1 USD) überschreiten; weniger Ausgabe-Token anfordern.",
    );
    const audio = await errorFromResponse(refusal("This request could exceed the project's daily spend budget of 0.01 USD; send shorter audio."));
    expect(audio.message).toBe("Diese Anfrage könnte das Limit des Projekts (Tages-Ausgabenbudget von 0,01 USD) überschreiten; kürzeres Audio senden.");
  });

  it("tells the person a session's limit is reached, and how to go on, in their language", async () => {
    const tools = "Session limit reached: the project's tool call budget of 300 tool calls per session; start a new session.";
    await speak("de");
    expect((await errorFromResponse(refusal(tools))).message).toBe(
      "Sitzungslimit des Projekts erreicht (Tool-Aufruf-Budget von 300 Tool-Aufrufen pro Sitzung); eine neue Sitzung starten.",
    );
    await speak("zh-CN");
    const spend = "Session limit reached: this key's spend budget of 5 USD per session; start a new session.";
    expect((await errorFromResponse(refusal(spend))).message).toBe("已达到此密钥的会话限额（每个会话 5 USD 的支出预算）；请开始新会话。");
    const minutes = "Session limit reached: the organization's duration of 120 minutes per session; start a new session.";
    expect((await errorFromResponse(refusal(minutes))).message).toBe("已达到组织的会话限额（每个会话 120 分钟的时长上限）；请开始新会话。");
  });

  it("translates every message about limits of each session", async () => {
    await speak("de");
    const said = async (m: string) => (await errorFromResponse(refusal(m))).message;
    expect(await said("Session limit reached: the member's token budget of 1000 tokens per session; start a new session.")).toBe(
      "Sitzungslimit des Mitglieds erreicht (Token-Budget von 1.000 Token pro Sitzung); eine neue Sitzung starten.",
    );
    expect(await said("Session limit reached: the project's request budget of 30 requests per session; start a new session.")).toBe(
      "Sitzungslimit des Projekts erreicht (Anfragebudget von 30 Anfragen pro Sitzung); eine neue Sitzung starten.",
    );
    expect(await said("Use `minute`, `hour`, `day`, `week`, `month`, `total` or `session`.")).toBe(
      "`minute`, `hour`, `day`, `week`, `month`, `total` oder `session` verwenden.",
    );
    expect(await said("Budgets are per `hour`, `day`, `week`, `month`, `total` or `session`.")).toBe(
      "Budgets gelten pro `hour`, `day`, `week`, `month`, `total` oder `session`.",
    );
    expect(await said("Tool call budgets and durations are per `session`.")).toBe("Tool-Aufruf-Budgets und Zeitlimits gelten pro `session`.");
    expect(await said("A duration counts the whole session; name no models or providers.")).toBe(
      "Ein Zeitlimit gilt für die ganze Sitzung; nennen Sie keine Modelle oder Anbieter.",
    );
    expect(await said("A session's duration is at most 10,080 minutes (7 days).")).toBe("Eine Sitzung dauert höchstens 10.080 Minuten (7 Tage).");
  });

  it("translates the messages about stopping a session", async () => {
    await speak("de");
    const said = async (m: string) => (await errorFromResponse(refusal(m))).message;
    expect(await said("This project already holds 1000 sessions stopped; resume some first.")).toBe(
      "Dieses Projekt hält bereits 1.000 Sitzungen gestoppt; setzen Sie zuerst einige fort.",
    );
    expect(await said("This session isn't stopped or slowed down.")).toBe("Diese Sitzung ist weder gestoppt noch gebremst.");
    expect(await said("`minutes` is 1 to 10080 (7 days).")).toBe("`minutes` liegt zwischen 1 und 10080 (7 Tage).");
    expect(await said("No request of this session goes through Kaeso, so it can't stop it.")).toBe(
      "Keine Anfrage dieser Sitzung läuft über Kaeso, daher kann Kaeso sie nicht stoppen.",
    );
  });

  it("translates every message about agent protection", async () => {
    await speak("de");
    const said = async (m: string) => (await errorFromResponse(refusal(m))).message;
    const cases: [string, string][] = [
      ["`repeats.after` is 3 to 1000 requests in a row.", "`repeats.after` beträgt 3 bis 1000 Anfragen hintereinander."],
      ["`bursts.per_minute` is 10 to 100000.", "`bursts.per_minute` beträgt 10 bis 100000."],
      ["`bursts.factor` is 2 to 100.", "`bursts.factor` beträgt 2 bis 100."],
      ["`slow_seconds` is 1 to 60.", "`slow_seconds` beträgt 1 bis 60."],
      ["Use `off`, `alert`, `slow` or `stop`.", "`off`, `alert`, `slow` oder `stop` verwenden."],
      ["Use `repeats`, `errors`, `stalls` or `bursts`.", "`repeats`, `errors`, `stalls` oder `bursts` verwenden."],
      ["The project is archived; its agent protection cannot change.", "Das Projekt ist archiviert; sein Agent-Schutz kann sich nicht ändern."],
      [
        "This agent protection was changed since you loaded it; reload it and try again.",
        "Dieser Agent-Schutz wurde geändert, seit Sie ihn geladen haben; laden Sie ihn neu und versuchen Sie es erneut.",
      ],
      [
        "Session stopped: it repeated the same tool calls 8 times; start a new session.",
        "Sitzung gestoppt: Sie hat dieselben Tool-Aufrufe 8-mal wiederholt; eine neue Sitzung starten.",
      ],
      [
        "Session stopped: it got the same error 6 times in a row; start a new session.",
        "Sitzung gestoppt: Sie hat 6-mal hintereinander denselben Fehler erhalten; eine neue Sitzung starten.",
      ],
      [
        "Session stopped: 8 replies in a row added nothing; start a new session.",
        "Sitzung gestoppt: 8 Antworten hintereinander brachten nichts Neues; eine neue Sitzung starten.",
      ],
      [
        "Session stopped: it sent 60 requests in a minute; start a new session.",
        "Sitzung gestoppt: Sie hat 60 Anfragen in einer Minute gesendet; eine neue Sitzung starten.",
      ],
    ];
    for (const [english, german] of cases) expect(await said(english)).toBe(german);
  });

  it("keeps an amount that isn't a number as the gateway wrote it", async () => {
    await speak("de");
    const error = await errorFromResponse(refusal("Rate limit reached: the project's request rate of many requests per minute; retry in 3 seconds."));
    expect(error.message).toBe("Ratenlimit des Projekts erreicht (Anfragerate von many Anfragen pro Minute); in 3 Sek. erneut versuchen.");
  });
});

describe("a refusal of a feature a spend budget can't price", () => {
  it("keeps the feature as code in German and Chinese", async () => {
    const message = "The member has a spend budget that can't price `image_generation`; ask an admin.";
    await speak("de");
    expect((await errorFromResponse(refusal(message))).message).toBe(
      "Das Mitglied hat ein Ausgabenbudget, das `image_generation` nicht bepreisen kann; wenden Sie sich an einen Admin.",
    );
    await speak("zh-CN");
    expect((await errorFromResponse(refusal("This key has a spend budget that can't price `service_tier: priority`; ask an admin."))).message).toBe(
      "此密钥有支出预算，无法为 `service_tier: priority` 计价，请联系管理员。",
    );
  });
});

describe("a refusal of a web search whose model has no price per search", () => {
  it.each(["The organization", "The project", "The member", "This key", "Your group"])("says where to set it, in German and Chinese too: %s", async (who) => {
    const message = `${who} has a spend budget, so a web search needs a price in Models › Prices.`;
    await speak("en");
    expect((await errorFromResponse(refusal(message))).message).toBe(message);
    await speak("de");
    expect((await errorFromResponse(refusal(message))).message).toMatch(
      /hat ein Ausgabenbudget, daher braucht eine Websuche einen Preis unter Modelle › Preise\.$/,
    );
    await speak("zh-CN");
    expect((await errorFromResponse(refusal(message))).message).toMatch(/有支出预算，因此网页搜索需要在“模型 › 价格”中设置价格。$/);
  });
});

describe("a refusal of a spend budget that is too large", () => {
  it("is translated in German and Chinese", async () => {
    const message = "The amount must be positive and worth at most 1,000,000,000 USD.";
    await speak("de");
    expect((await errorFromResponse(refusal(message))).message).toBe("Der Betrag muss positiv sein und höchstens 1.000.000.000 USD wert.");
    await speak("zh-CN");
    expect((await errorFromResponse(refusal(message))).message).toBe("数额必须为正数，且价值不超过 1,000,000,000 USD。");
  });
});

describe("a refusal of an API the project's account can't call", () => {
  it("names the provider, the API and the account in German and Chinese", async () => {
    const message = "OpenAI's Images API needs an API key; this project's key for it is a ChatGPT account.";
    await speak("de");
    expect((await errorFromResponse(refusal(message))).message).toBe(
      "Die Images API von OpenAI braucht einen API-Schlüssel; der Schlüssel dieses Projekts dafür ist ein ChatGPT-Konto.",
    );
    await speak("zh-CN");
    expect((await errorFromResponse(refusal(message))).message).toBe("OpenAI 的 Images API 需要 API 密钥；此项目为其使用的密钥是 ChatGPT 账户。");
  });

  it("says what the account can't do, as the model API wrote it, in German and Chinese", async () => {
    const said = (what: string) => `A ChatGPT account can't ${what}. Use an API key for OpenAI in this project instead.`;
    const instead = "Stattdessen in diesem Projekt einen API-Schlüssel für OpenAI verwenden.";
    await speak("de");
    for (const [what, german] of [
      ["make images", "keine Bilder erstellen"],
      ["create speech", "keine Sprachausgabe erstellen"],
      ["transcribe audio", "kein Audio transkribieren"],
      ["serve this endpoint", "diesen Endpunkt nicht bedienen"],
    ] as const) {
      expect((await errorFromResponse(refusal(said(what)))).message).toBe(`Ein ChatGPT-Konto kann ${german}. ${instead}`);
    }
    await speak("zh-CN");
    expect((await errorFromResponse(refusal(said("make images")))).message).toBe("ChatGPT 账户无法生成图片。请改为在此项目中使用 OpenAI 的 API 密钥。");
  });
});

describe("a role change that would leave its holders without a right they need", () => {
  it("names the right, its need and the holders in German and Chinese", async () => {
    const keep = "`members.invite` needs `members.view` for 1200 of this role's holders; keep it in the role.";
    const restore = "`members.invite` needs `members.view`, removed from 3 of this role's holders; restore it.";
    await speak("de");
    expect((await errorFromResponse(refusal(keep))).message).toBe(
      "Für 1.200 Träger dieser Rolle setzt `members.invite` das Recht `members.view` voraus; es in der Rolle behalten.",
    );
    expect((await errorFromResponse(refusal(restore))).message).toBe(
      "`members.invite` setzt `members.view` voraus, das 3 Trägern dieser Rolle entzogen wurde; es wiederherstellen.",
    );
    await speak("zh-CN");
    expect((await errorFromResponse(refusal(keep))).message).toBe("此角色有 1,200 个持有者的 `members.invite` 需要 `members.view`；请在角色中保留它。");
    expect((await errorFromResponse(refusal(restore))).message).toBe("此角色有 3 个持有者被移除了 `members.invite` 所需的 `members.view`；请先恢复。");
  });
});

describe("a refusal in English", () => {
  it("keeps the gateway's own numbers, dates and lists exactly as written", async () => {
    const limits = "First lower the limits that allow more than this one: member usr_01 (1200), key key_1 (5), the project (8).";
    expect((await errorFromResponse(refusal(limits))).message).toBe(limits);
    const budget = "Budget used up: the project's monthly spend budget of 5000 USD; it resets at 2026-11-01T00:00:00Z.";
    expect((await errorFromResponse(refusal(budget))).message).toBe(budget);
  });
});

describe("a field of the wrong type", () => {
  it("lists the values the field takes the language's way", async () => {
    const message = "`auth` must be one of `bearer`, `x_api_key`, `none`, `null`.";
    await speak("en");
    expect((await errorFromResponse(refusal(message))).message).toBe(message);
    await speak("de");
    expect((await errorFromResponse(refusal(message))).message).toBe("`auth` muss `bearer`, `x_api_key`, `none` oder `null` sein.");
    await speak("zh-CN");
    expect((await errorFromResponse(refusal(message))).message).toBe("`auth` 必须是 `bearer`、`x_api_key`、`none` 或 `null` 之一。");
    expect((await errorFromResponse(refusal("`modes` must be an array."))).message).toBe("`modes` 必须是数组。");
  });
});

describe("a refusal from the Playground's capability checks", () => {
  it("joins the effort levels the language's way and keeps the codes", async () => {
    const message = "The model `gpt-5` supports the effort levels `low`, `medium`, `high`; `max` is not one of them.";
    await speak("de");
    expect((await errorFromResponse(refusal(message))).message).toBe(
      "Das Modell `gpt-5` unterstützt die Aufwandsstufen `low`, `medium` und `high`; `max` gehört nicht dazu.",
    );
    await speak("zh-CN");
    expect((await errorFromResponse(refusal(message))).message).toBe("模型 `gpt-5` 支持的推理强度为 `low`、`medium` 和 `high`，`max` 不在其中。");
    const plain = "The model `gpt-5` supports the effort levels low, high; `max` is not one of them.";
    expect((await errorFromResponse(refusal(plain))).message).toBe(plain);
  });

  it("tells which thinking budget the model takes, with the numbers in the language's format", async () => {
    const message = "A `budget_tokens` of 2048 means `low`; `mistral-small-latest` needs at least 16384.";
    await speak("de");
    expect((await errorFromResponse(refusal(message))).message).toBe(
      "`budget_tokens` von 2.048 ergibt `low`; `mistral-small-latest` braucht mindestens 16.384.",
    );
    await speak("zh-CN");
    expect((await errorFromResponse(refusal("A `budget_tokens` of 2048 means `low`; `gpt-5` needs `thinking` off."))).message).toBe(
      "`budget_tokens` 为 2,048 即 `low`；`gpt-5` 需要关闭 `thinking`。",
    );
  });

  it("translates the named tool choice and keeps a choice written as code", async () => {
    await speak("de");
    const named = "The model `o3` does not accept a named function in `tool_choice`; send `auto` and name the tool in the prompt.";
    expect((await errorFromResponse(refusal(named))).message).toBe(
      "Das Modell `o3` nimmt eine benannte Funktion in `tool_choice` nicht an; senden Sie `auto` und nennen Sie das Tool im Prompt.",
    );
    const code = "The model `o3` does not accept `tool_choice` `required`; send `auto` and name the tool in the prompt.";
    expect((await errorFromResponse(refusal(code))).message).toBe(
      "Das Modell `o3` nimmt `tool_choice` `required` nicht an; senden Sie `auto` und nennen Sie das Tool im Prompt.",
    );
    const unknown = "The model `o3` does not accept a brand new choice; send `auto` and name the tool in the prompt.";
    expect((await errorFromResponse(refusal(unknown))).message).toBe(unknown);
  });
});

describe("a refusal while Kaeso updates", () => {
  it("is translated from the gateway and from the proxy in front of it", async () => {
    await speak("de");
    expect((await errorFromResponse(refusal("An update is already running; wait for it to finish."))).message).toBe(
      "Ein Update läuft bereits; warten Sie, bis es abgeschlossen ist.",
    );
    await speak("zh-CN");
    expect((await errorFromResponse(refusal("Kaeso is being updated; try again in a minute."))).message).toBe("Kaeso 正在更新，请一分钟后重试。");
    expect((await errorFromResponse(refusal("10 log deletions are still waiting; try again once they have run."))).message).toBe(
      "仍有 10 个日志删除任务在等待，请在其完成后重试。",
    );
  });
});

describe("the model API's messages, as request logs show them", () => {
  it("translate with the stage a provider ran out of time in", async () => {
    const { translateMessage, knownMessage } = await import("./gateway-errors");
    await speak("de");
    expect(translateMessage("The provider did not answer in time (time to first byte). Kaeso does not retry; try again or raise the model's timeout.")).toBe(
      "Der Anbieter hat nicht rechtzeitig geantwortet (Zeit bis zum ersten Byte). Kaeso wiederholt nicht; erneut versuchen oder das Zeitlimit des Modells erhöhen.",
    );
    expect(translateMessage("The provider did not answer in time (lunch). Kaeso does not retry; try again or raise the model's timeout.")).toBe(
      "The provider did not answer in time (lunch). Kaeso does not retry; try again or raise the model's timeout.",
    );
    await speak("zh-CN");
    expect(translateMessage("The app closed the connection before the reply was complete.")).toBe("回复完成前，应用关闭了连接。");
    expect(translateMessage("The app stopped reading the stream for too long; Kaeso ended it.")).toBe("应用过长时间未读取流，Kaeso 已将其结束。");
    expect(translateMessage("The request body is larger than 1048576 bytes.")).toBe("请求体超过 1,048,576 字节。");
    expect(knownMessage("Provider returned error")).toBeUndefined();
  });

  it("ask a person to open Kaeso at its own address", async () => {
    await speak("de");
    const message = "Open Kaeso at https://kaeso.example.com; it refuses requests from pages at other addresses.";
    expect((await errorFromResponse(new Response(JSON.stringify({ error: { type: "permission_denied", message } }), { status: 403 }))).message).toBe(
      "Kaeso unter https://kaeso.example.com öffnen; Anfragen von Seiten unter anderen Adressen lehnt es ab.",
    );
  });
});

describe("a refusal to create an account or an organization", () => {
  const refused = (message: string) => new Response(JSON.stringify({ error: { type: "permission_denied", message } }), { status: 403 });

  it("tells the person in German and Chinese whom to ask", async () => {
    await speak("de");
    expect((await errorFromResponse(refused("Accounts on this install are by invitation only; ask an administrator to invite you."))).message).toBe(
      "Konten gibt es in dieser Installation nur auf Einladung; bitten Sie einen Administrator um eine Einladung.",
    );
    expect((await errorFromResponse(refused("Only instance admins can create organizations on this install."))).message).toBe(
      "In dieser Installation können nur Instanz-Admins Organisationen erstellen.",
    );
    await speak("zh-CN");
    expect((await errorFromResponse(refused("This email address can't create an account here; ask an administrator to invite you."))).message).toBe(
      "此邮箱地址无法在此创建账户，请让管理员邀请您。",
    );
    expect((await errorFromResponse(refused("Your email address can't create organizations here; ask an instance admin."))).message).toBe(
      "您的邮箱地址无法在此创建组织，请联系实例管理员。",
    );
  });
});

describe("a refusal of a usage grouping or filter", () => {
  it("is translated in German and Chinese", async () => {
    await speak("de");
    expect((await errorFromResponse(refusal("Use `project`, `billed_to` or what a project's usage groups by, such as `day`."))).message).toBe(
      "`project`, `billed_to` oder eine Gruppierung der Projektnutzung wie `day` verwenden.",
    );
    expect((await errorFromResponse(refusal("Group by a field of the request log, such as `model`, `status` or `response_cache`."))).message).toBe(
      "Gruppieren Sie nach einem Feld des Anfrageprotokolls, etwa `model`, `status` oder `response_cache`.",
    );
    expect((await errorFromResponse(refusal("`member` must be a `key` that grouping by `member` returns."))).message).toBe(
      "`member` muss ein `key` sein, wie ihn die Gruppierung nach `member` liefert.",
    );
    expect((await errorFromResponse(refusal("`key` must be an API key's id or `source:` and a source's id."))).message).toBe(
      "`key` muss die ID eines API-Schlüssels sein oder `source:` und die ID einer Quelle.",
    );
    await speak("zh-CN");
    expect((await errorFromResponse(refusal("Use a grouping the usage API lists, such as `day`, `model`, `key` or `source`."))).message).toBe(
      "请使用用量 API 列出的分组，例如 `day`、`model`、`key` 或 `source`。",
    );
    expect((await errorFromResponse(refusal("Group by `project` or a field of the request log, such as `model` or `status`."))).message).toBe(
      "请按 `project` 或请求日志的字段分组，例如 `model` 或 `status`。",
    );
    expect((await errorFromResponse(refusal("`route` must be a `key` that grouping by `route` returns."))).message).toBe(
      "`route` 必须是按 `route` 分组时返回的 `key`。",
    );
  });

  it("stays as the gateway wrote it when the two fields differ", async () => {
    await speak("de");
    const message = "`key` must be a `key` that grouping by `member` returns.";
    expect((await errorFromResponse(refusal(message))).message).toBe(message);
  });
});

describe("a refusal of a timeline's range or step", () => {
  it("is translated in German and Chinese", async () => {
    await speak("de");
    expect((await errorFromResponse(refusal("Use `minute` or `hour`."))).message).toBe("`minute` oder `hour` verwenden.");
    expect((await errorFromResponse(refusal("By minute, `from` and `to` are at most 2 days apart; use `hour`."))).message).toBe(
      "Pro Minute liegen `from` und `to` höchstens 2 Tage auseinander; `hour` verwenden.",
    );
    await speak("zh-CN");
    expect((await errorFromResponse(refusal("By hour, `from` and `to` are at most 62 days apart; use the daily usage."))).message).toBe(
      "按小时统计时，`from` 与 `to` 最多相隔 62 天，请使用每日用量。",
    );
  });
});

describe("a provider's own message", () => {
  afterEach(() => vi.restoreAllMocks());

  it("is shown as written, after only the rules whose words frame it ran their patterns", async () => {
    const { knownMessage, rules } = await import("./gateway-errors");
    const message = "The engine is currently overloaded, please try again later.";
    knownMessage(message);
    const ran = vi.spyOn(RegExp.prototype, "exec");
    expect(knownMessage(message)).toBeUndefined();
    expect(rules().length).toBeGreaterThan(500);
    expect(ran.mock.calls.length).toBeLessThan(10);
  });
});
