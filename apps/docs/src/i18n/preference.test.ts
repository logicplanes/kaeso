import { afterEach, describe, expect, it, vi } from "vitest";
import { LOCALES, LOCALE_STORAGE_KEY } from "./locales";
import { localeScript, openPreferredLocale, rememberLocale } from "./preference";

afterEach(() => {
  vi.unstubAllGlobals();
  localStorage.clear();
});

const fakeWindow = (pathname: string, languages: string[], stored: string | null = null, search = "", hash = "") => {
  const replace = vi.fn();
  const getItem = vi.fn((key: string) => (key === LOCALE_STORAGE_KEY ? stored : null));
  return {
    win: { location: { pathname, search, hash, replace }, navigator: { languages }, localStorage: { getItem } } as unknown as Window,
    replace,
  };
};

const opens = (pathname: string, languages: string[], stored: string | null = null) => {
  const { win, replace } = fakeWindow(pathname, languages, stored);
  openPreferredLocale(win, LOCALES, LOCALE_STORAGE_KEY);
  return replace.mock.calls[0]?.[0] as string | undefined;
};

describe("the language preference", () => {
  it("remembers a choice", () => {
    rememberLocale("de");
    expect(localStorage.getItem(LOCALE_STORAGE_KEY)).toBe("de");
  });

  it("keeps working when storage is unavailable", () => {
    const blocked = () => {
      throw new Error("blocked");
    };
    vi.stubGlobal("localStorage", { getItem: blocked, setItem: blocked });
    expect(() => rememberLocale("de")).not.toThrow();
    const { win, replace } = fakeWindow("/api", ["de-DE"]);
    Object.defineProperty(win, "localStorage", { get: blocked });
    openPreferredLocale(win, LOCALES, LOCALE_STORAGE_KEY);
    expect(replace).toHaveBeenCalledWith("/de/api");
  });

  it("opens an English address in the browser's language, and leaves the others alone", () => {
    expect(opens("/self-hosting", ["de-DE"])).toBe("/de/self-hosting");
    expect(opens("/api/errors/", ["fr-FR", "zh-TW"])).toBe("/zh-CN/api/errors");
    expect(opens("/", ["zh"])).toBe("/zh-CN");
    expect(opens("/self-hosting", ["en-US", "de"])).toBeUndefined();
    expect(opens("/self-hosting", ["fr-FR"])).toBeUndefined();
    expect(opens("/de/api", ["zh-CN"])).toBeUndefined();
    expect(opens("/zh-cn/api", ["de"])).toBeUndefined();
  });

  it("prefers the remembered choice over the browser's languages, and ignores anything that isn't a language", () => {
    expect(opens("/api", ["zh-TW"], "de")).toBe("/de/api");
    expect(opens("/api", ["zh-TW"], "en")).toBeUndefined();
    expect(opens("/api", ["zh-TW"], "klingon")).toBe("/zh-CN/api");
  });

  it("keeps the query and the heading when it opens another address", () => {
    const { win, replace } = fakeWindow("/guides/keys", ["de-DE"], null, "?from=mail", "#rate-limits");
    openPreferredLocale(win, LOCALES, LOCALE_STORAGE_KEY);
    expect(replace).toHaveBeenCalledWith("/de/guides/keys?from=mail#rate-limits");
  });

  it("runs as a script of its own, needing nothing from outside its body", () => {
    const { win, replace } = fakeWindow("/self-hosting", ["de-DE"]);
    new Function("window", localeScript)(win);
    expect(replace).toHaveBeenCalledWith("/de/self-hosting");
  });
});
