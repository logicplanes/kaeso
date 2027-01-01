import { loadUiMessages as loadTasoMessages, resolveUiLocale, type UiMessages } from "@logicplanes/taso/i18n";

/** The words of both libraries in one catalog, Taso's and Kaeso's own, for `LocaleProvider`. */
export async function loadUiMessages(locale: string): Promise<UiMessages> {
  const tag = resolveUiLocale(locale);
  if (tag === "en") return {};
  const [taso, own] = await Promise.all([loadTasoMessages(tag), tag === "de" ? import("./locales/de.js") : import("./locales/zh-CN.js")]);
  return { ...taso, ...own.default };
}
