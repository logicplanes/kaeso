import { apply, load, type Locale } from "~/i18n";

const catalogs = {
  de: () => import("virtual:kaeso-catalog/de"),
  "zh-CN": () => import("virtual:kaeso-catalog/zh-CN"),
};

// Code tested outside a page may write any route's texts, so the language loads whole: its shell, the
// gateway's errors and every route's.
export async function applyLanguage(locale: Locale): Promise<void> {
  const loaded = await load(locale);
  if (locale !== "en") {
    const { errors, routes } = await catalogs[locale]();
    for (const texts of await Promise.all([errors, ...Object.values(routes)].map((piece) => piece()))) Object.assign(loaded.messages, texts.default);
  }
  apply(loaded);
}
