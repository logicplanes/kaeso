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

/** A file that doesn't arrive is asked for once more. */
export const twice = <T>(get: () => Promise<T>): Promise<T> => get().catch(get);

export interface Loaded {
  locale: Locale;
  messages: UiMessages;
  ui: UiMessages;
  provider: typeof LocaleProvider | undefined;
}

let provider: typeof LocaleProvider | undefined;
let routes: AnyRouter | undefined;
// What was asked for last. The console shows English instead while the texts for it can't be loaded.
let wanted: Locale = "en";
let show: (next: Locale, instead?: "en") => Promise<void> = async () => undefined;

export const missing = (): boolean => current !== wanted;

/** Shows the whole console in the language that was asked for last, loaded anew, or in English instead until the next page. */
export const showAgain = (instead?: "en"): Promise<void> => show(wanted, instead);

export function showsWith(run: typeof show): void {
  show = run;
}

export function translateRoutes(router: AnyRouter): void {
  routes = router;
}

/** Remembers a choice in this browser and shows the console in it. */
export function change(choice: LocaleChoice): Promise<void> {
  storeChoice(choice);
  return show(resolve(choice));
}

export async function load(next: Locale, instead?: "en"): Promise<Loaded> {
  wanted = next;
  const english: Loaded = { locale: "en", messages: {}, ui: {}, provider };
  if (next === "en" || instead) return english;
  try {
    const translated = twice(() => import("./translated"));
    const own = twice(catalogs[next]).catch(() => undefined);
    const loaded = await (await translated).translate(next, own, routes);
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
