import { formatMessage, preferredUiLocale, UI_LOCALES, type MessageValues, type UiLocale, type UiMessages } from "@logicplanes/kaeso-ui/i18n";
import type { LocaleProvider } from "@logicplanes/kaeso-ui/i18n";
import type { AnyRouter } from "@tanstack/react-router";
import type { Catalog } from "./translated";
import { readStored, writeStored } from "~/storage";

export type Locale = UiLocale;
export type LocaleChoice = "auto" | Locale;

export type { MessageValues };

let current: Locale = "en";
let messages: UiMessages = {};

export function t(key: string, english: string, values?: MessageValues): string {
  return formatMessage(messages[key] ?? english, values, current);
}

export function locale(): Locale {
  return current;
}

export function resolve(choice: LocaleChoice, preferred: readonly string[] = navigator.languages): Locale {
  return choice === "auto" ? preferredUiLocale(preferred) : choice;
}

const STORAGE_KEY = "kaeso:locale";

export function storedChoice(): LocaleChoice {
  const v = readStored(STORAGE_KEY);
  return UI_LOCALES.find((l) => l === v) ?? "auto";
}

export function storeChoice(choice: LocaleChoice): void {
  writeStored(STORAGE_KEY, choice === "auto" ? null : choice);
}

const catalogs: Record<Exclude<Locale, "en">, () => Promise<Catalog>> = {
  de: () => import("virtual:kaeso-catalog/de"),
  "zh-CN": () => import("virtual:kaeso-catalog/zh-CN"),
};

export interface Loaded {
  locale: Locale;
  messages: UiMessages;
  ui: UiMessages;
  provider: typeof LocaleProvider | undefined;
}

/** Set by code that writes the gateway's errors, so that a change of language loads their texts too. */
export const used = { errors: false };

let provider: typeof LocaleProvider | undefined;
let routes: () => readonly AnyRouter[] = () => [];

/** The routers whose pages are on screen, so a change of language loads their texts first: one, or a window's tabs. */
export function translateRoutes(routers: () => readonly AnyRouter[]): void {
  routes = routers;
}

/** `started` is the app's start, which names its routers: read before that, they would be none and their pages stay in English. */
export async function load(next: Locale, started?: Promise<unknown>): Promise<Loaded> {
  const english: Loaded = { locale: "en", messages: {}, ui: {}, provider };
  if (next === "en") return english;
  try {
    const translated = import("./translated");
    const own = Promise.all([catalogs[next](), started]).then(
      ([catalog]) => catalog,
      () => undefined,
    );
    const loaded = await (await translated).translate(next, own, () => routes());
    provider = loaded.provider;
    return loaded;
  } catch {
    return english;
  }
}

export function apply(loaded: Loaded): void {
  current = loaded.locale;
  messages = loaded.messages;
  document.documentElement.lang = loaded.locale;
}
