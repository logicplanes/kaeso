import type { ReactNode } from "react";
import type { IconData } from "../icon/icon.js";
import { SCATTERED, itemMatch, type Matchable } from "../command-list/match.js";
import { ProviderBadge, providerName } from "./identity.js";

export interface ProviderPickerOption {
  id: string;
  name?: string | undefined;
  connected?: boolean | undefined;
  hint?: ReactNode | undefined;
  icon?: IconData | undefined;
  keywords?: readonly string[] | undefined;
  disabled?: boolean | undefined;
  /** What fits when nothing else does, such as any other server: it stays last, whatever is searched. */
  fallback?: boolean | undefined;
  "data-force"?: string | undefined;
}

/** What people type for a provider whose name says something else: its models, its owner, the name it had. */
const ALSO: Readonly<Record<string, readonly string[]>> = {
  "amazon-bedrock": ["aws"],
  anthropic: ["claude"],
  azure: ["microsoft", "foundry"],
  "gemini-agent-platform": ["google cloud", "vertex ai", "gcp"],
  google: ["gemini"],
  moonshotai: ["kimi"],
  openai: ["gpt", "chatgpt"],
  perplexity: ["sonar"],
  qianfan: ["ernie"],
  "tencent-tokenhub": ["hunyuan"],
  volcengine: ["doubao", "bytedance"],
  xai: ["grok"],
  zai: ["glm", "zhipu"],
};

export interface ProviderEntry extends Matchable {
  option: ProviderPickerOption;
  keywords: readonly string[];
}

/** The providers in the order they are shown: connected ones first, each half from A to Z or as given, the fallbacks last. */
export function providerEntries(providers: readonly ProviderPickerOption[], ordered: boolean | undefined, locale: string) {
  const all = providers.map((option): ProviderEntry => ({
    option,
    label: providerName(option.id, option.name),
    keywords: [option.id, ...(option.keywords ?? [])],
  }));
  const byName = (a: ProviderEntry, b: ProviderEntry) => (ordered ? 0 : a.label.localeCompare(b.label, locale, { sensitivity: "base" }));
  const last = (e: ProviderEntry) => Number(!!e.option.fallback);
  all.sort((a, b) => last(a) - last(b) || byName(a, b));
  return { connected: all.filter((e) => e.option.connected), rest: all.filter((e) => !e.option.connected) };
}

const packed = (text: string) => text.toLowerCase().replace(/\s/g, "");
// Two letters begin too many words to say that one of these is meant.
const calls = (id: string, query: string) => query.trim().length > 2 && !!ALSO[id]?.some((word) => packed(word).startsWith(packed(query)));

/** How well a search finds a provider: by its name or id, then by what else it is called; what always fits comes last. */
export const providerScore = (item: Matchable, query: string, { id, fallback }: Pick<ProviderPickerOption, "id" | "fallback">) =>
  Math.max(itemMatch(item, query), calls(id, query) ? SCATTERED + 1 : 0) || (fallback ? 0.1 : 0);

/** Its mark beside its written name, which says it already. */
export const providerMark = ({ id, name, icon }: ProviderPickerOption, size: "md" | "xl" = "md") => (
  <span aria-hidden className="flex">
    <ProviderBadge provider={id} name={name} icon={icon} size={size} />
  </span>
);
