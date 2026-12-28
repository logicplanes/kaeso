import en from "./locales/en.json";
import de from "./locales/de.json";
import zh from "./locales/zh-CN.json";
import type { Snapshot } from "./types";

export type Locale = "en" | "de" | "zh-CN";
export type TextKey = keyof typeof en;
export type Translate = (key: TextKey, values?: Record<string, string | number>) => string;

const catalogs: Record<Locale, Record<TextKey, string>> = { en, de, "zh-CN": zh };

export function localeOf(tag: string): Locale {
  return tag === "de" || tag === "zh-CN" ? tag : "en";
}

// A sentence that Windows says in its own way, such as "this PC", stands beside the other one under the same key.
export function translator(locale: Locale, platform: Snapshot["platform"]): Translate {
  const catalog: Record<string, string> = catalogs[locale];
  const own = (key: TextKey) => (platform === "windows" ? catalog[`${key}.windows`] : undefined) ?? catalog[key] ?? key;
  return (key, values = {}) => own(key).replace(/\{(\w+)\}/g, (whole, name: string) => String(values[name] ?? whole));
}
