import { LOCALES, LOCALE_STORAGE_KEY, type Locale } from "./locales.ts";

export function rememberLocale(locale: Locale): void {
  try {
    localStorage.setItem(LOCALE_STORAGE_KEY, locale);
  } catch {
    return;
  }
}

// Runs as the head script, before the English page is painted, so it can use nothing from outside its own body:
// a reader who chose a language, or whose browser asks for one, opens that language's page instead.
export function openPreferredLocale(win: Window, locales: readonly string[], storageKey: string): void {
  const { pathname, search, hash } = win.location;
  const first = (pathname.split("/")[1] ?? "").toLowerCase();
  if (locales.some((locale) => locale.toLowerCase() === first)) return;
  let preferred = "";
  try {
    const stored = win.localStorage.getItem(storageKey);
    if (stored !== null && locales.includes(stored)) preferred = stored;
  } catch {
    preferred = "";
  }
  for (const tag of preferred ? [] : (win.navigator.languages ?? [])) {
    const lower = tag.trim().toLowerCase();
    const found = locales.find((locale) => {
      const base = (locale.split("-")[0] ?? locale).toLowerCase();
      return lower === base || lower.startsWith(`${base}-`);
    });
    if (found) {
      preferred = found;
      break;
    }
  }
  if (!preferred || preferred === locales[0]) return;
  const within = pathname.replace(/\/+$/, "");
  win.location.replace(`/${preferred}${within}${search}${hash}`);
}

export const localeScript = `(${openPreferredLocale.toString()})(window,${JSON.stringify(LOCALES)},${JSON.stringify(LOCALE_STORAGE_KEY)});`;
