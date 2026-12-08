import { describe, expect, it } from "vitest";
import de from "./locales/de.json";
import en from "./locales/en.json";
import zh from "./locales/zh-CN.json";
import { localeOf, translator } from "./text";

const placeholders = (text: string) => [...text.matchAll(/\{(\w+)\}/g)].map((match) => match[1]).sort();

describe("the app's words", () => {
  it("reads in English unless the system speaks German or Chinese", () => {
    expect(localeOf("de")).toBe("de");
    expect(localeOf("zh-CN")).toBe("zh-CN");
    expect(localeOf("fr")).toBe("en");
    expect(localeOf("")).toBe("en");
  });

  it("puts values into a sentence and leaves an unknown placeholder as written", () => {
    expect(translator("en")("connecting", { name: "Work" })).toBe("Connecting to Work…");
    expect(translator("de")("connecting", { name: "Work" })).toBe("Verbindung mit Work wird hergestellt …");
    expect(translator("zh-CN")("problem.gateway.hint", { status: 502 })).toContain("502");
    expect(translator("en")("connecting")).toBe("Connecting to {name}…");
  });

  it.each([
    ["German", de],
    ["Chinese", zh],
  ])("has every English sentence in %s, with the same values", (_, catalog: Record<string, string>) => {
    expect(Object.keys(catalog).sort()).toEqual(Object.keys(en).sort());
    for (const [key, text] of Object.entries(en)) {
      expect(catalog[key]?.trim(), key).not.toBe("");
      expect(placeholders(catalog[key] ?? ""), key).toEqual(placeholders(text));
    }
  });

  it("addresses people formally in German", () => {
    const informal = Object.entries(de).filter(([, text]) => /\b(du|dein|deine|deinen|deiner|dir|dich)\b/i.test(text));
    expect(informal).toEqual([]);
  });
});
