import { t } from "~/i18n";

type Part = { type?: unknown; text?: unknown };
type Message = { role?: unknown; content?: unknown };

const textOf = (content: unknown): string =>
  typeof content === "string"
    ? content
    : Array.isArray(content)
      ? (content as Part[])
          .filter((p) => typeof p?.text === "string")
          .map((p) => p.text as string)
          .join(" ")
      : "";

/** The text of the request's last user message, which names an item in lists. */
export function itemTitle(input: unknown): string {
  const messages = (input as { messages?: unknown } | null)?.messages;
  const users = Array.isArray(messages) ? (messages as Message[]).filter((m) => m?.role === "user") : [];
  const text = textOf(users.at(-1)?.content).replace(/\s+/g, " ").trim();
  return text || t("project.datasets.noText", "A request without text");
}

/** What an item expects, as text: text stays as it is, any other JSON is written out. */
export function expectedText(expected: unknown): string {
  if (expected === null || expected === undefined) return "";
  return typeof expected === "string" ? expected : JSON.stringify(expected, null, 2);
}

/** The line of an upload an error names, from its `param` such as `lines[4].input`; 1-based. */
export function uploadLine(param: string | null | undefined): number | undefined {
  const m = /^lines\[(\d+)\]/.exec(param ?? "");
  return m ? Number(m[1]) + 1 : undefined;
}
