import en from "./locales/en.json";
import de from "./locales/de.json";
import zh from "./locales/zh-CN.json";

export type Locale = "en" | "de" | "zh-CN";
export type TextKey = keyof typeof en;
export type Translate = (key: TextKey, values?: Record<string, string | number>) => string;

const catalogs: Record<Locale, Record<TextKey, string>> = { en, de, "zh-CN": zh };

export function localeOf(tag: string): Locale {
  return tag === "de" || tag === "zh-CN" ? tag : "en";
}

export function translator(locale: Locale): Translate {
  const catalog = catalogs[locale];
  return (key, values = {}) => catalog[key].replace(/\{(\w+)\}/g, (whole, name: string) => String(values[name] ?? whole));
}
