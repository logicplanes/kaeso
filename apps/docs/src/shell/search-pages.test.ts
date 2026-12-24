import { join } from "node:path";
import { describe, expect, it } from "vitest";
import type { Locale } from "~/i18n/locales";
import { buildDocs } from "../../scripts/content/docs.ts";
import { search, type Hit } from "./search-rank";
import { SEARCH_WORDS } from "./search-words";

const root = join(import.meta.dirname, "..", "..");
const { sites } = buildDocs(join(root, "content"), join(root, "..", ".."), "1.0.0", undefined, { dated: false });

// What people type, and the page or heading they are after: it is among the first three of its group, "Related" too.
const ASKED: Record<Locale, [query: string, address: string][]> = {
  en: [
    ["update", "/self-hosting/upgrades"],
    ["how to update kaeso", "/self-hosting/upgrades"],
    ["forgot password", "/console/account#change-your-password"],
    ["how do I reset my password?", "/console/account#change-your-password"],
    ["migrate from litellm", "/get-started/from-litellm"],
    ["local models", "/console/model-servers"],
    ["sso", "/console/single-sign-on"],
    ["invite a user", "/console/members-and-roles"],
    ["mfa", "/console/account#turn-on-two-factor-authentication"],
    ["uninstall", "/self-hosting/installation"],
    ["backup", "/self-hosting/backups"],
    ["streaming", "/api/model-api#streaming"],
    ["api key", "/console/api-keys"],
    ["budget", "/console/limits-and-budgets"],
    ["kaeso limit", "/cli/reference#kaeso-limit"],
    ["kaeso key", "/cli/reference#kaeso-key"],
    ["switch project", "/console/organizations-and-projects"],
    ["reset", "/self-hosting/installation#kaeso-instance-user-reset-2fa"],
    ["vision", "/api/images"],
    ["Using a provider", "/concepts/providers#using-a-provider"],
  ],
  de: [
    ["aktualisieren", "/de/self-hosting/upgrades"],
    ["passwort vergessen", "/de/console/account#passwort-ändern"],
    ["von litellm migrieren", "/de/get-started/from-litellm"],
    ["lokale modelle", "/de/console/model-servers"],
    ["benutzer einladen", "/de/console/members-and-roles"],
    ["ausgabenlimit", "/de/console/limits-and-budgets"],
    ["zwischenspeicher", "/de/console/response-cache"],
    ["sicherung", "/de/self-hosting/backups"],
    ["deinstallieren", "/de/self-hosting/installation"],
    ["wechselkurs", "/de/self-hosting/configuration#wechselkurse"],
    ["update", "/de/self-hosting/upgrades"],
    ["ausweichmodell", "/de/concepts/alias-routes#fallbacks"],
  ],
  "zh-CN": [
    ["更新", "/zh-CN/self-hosting/upgrades"],
    ["忘记密码", "/zh-CN/console/account#更改密码"],
    ["如何重置密码", "/zh-CN/console/account#更改密码"],
    ["本地模型", "/zh-CN/console/model-servers"],
    ["故障排查", "/zh-CN/self-hosting/troubleshooting"],
    ["邀请用户", "/zh-CN/console/members-and-roles"],
    ["卸载", "/zh-CN/self-hosting/installation"],
    ["备份", "/zh-CN/self-hosting/backups"],
    ["应用的密钥", "/zh-CN/api/automation#轮换应用的密钥"],
    ["Helm部署", "/zh-CN/self-hosting/platforms/kubernetes"],
    ["Docker部署", "/zh-CN/self-hosting/installation"],
    ["存储的回复", "/zh-CN/console/organizations-and-projects#存储的回复"],
  ],
};

const CONTRIBUTORS = /(^|\/)development(\/|$)/;
const LANGUAGES = Object.entries(sites) as [Locale, (typeof sites)[Locale]][];
const GROUPS = ["pages", "headings", "text", "related"] as const;
const paths = (hits: Hit[]) => hits.map((h) => h.path);

describe("the search over the real pages", () => {
  it.each(LANGUAGES)("finds every guide's headings by their own words (%s)", { timeout: 60_000 }, (locale, site) => {
    const headings = site.search
      .filter((e) => !CONTRIBUTORS.test(e.path))
      .flatMap((e) => e.sections.filter((s) => s.label && s.level === 2).map((s) => ({ path: e.path, label: s.label })));
    expect(headings.length).toBeGreaterThan(700);
    const lost = headings.filter(({ label }) => !search(site.search, label, locale).headings.some((h) => h.label === label));
    expect(lost.map((l) => `${l.path}: ${l.label}`)).toEqual([]);
  });

  it.each(LANGUAGES)("names pages that say a word differently only under Related while others have the word itself (%s)", (locale, site) => {
    const { same, near } = SEARCH_WORDS[locale];
    for (const word of Object.keys({ ...same, ...near }).map((key) => key.replace(/\*$/, ""))) {
      const own = site.search.filter((e) => {
        const all = [e.title, e.description, ...e.sections.flatMap((s) => [s.label, s.text, s.more])].join(" ").toLowerCase();
        return /^[a-z0-9äöüß]+$/.test(word) ? new RegExp(`(?<![\\p{L}\\p{N}])${word}`, "u").test(all) : all.includes(word);
      });
      const { pages, headings, text } = search(site.search, word, locale);
      if (own.length) expect([word, paths([...pages, ...headings, ...text]).filter((path) => !own.some((e) => e.path === path))]).toEqual([word, []]);
    }
  });

  it.each(LANGUAGES)("names the guides before the contributors' pages in every group (%s)", (locale, site) => {
    for (const query of ["update", "build", "test", "console", ...ASKED[locale].map(([asked]) => asked)]) {
      const found = search(site.search, query, locale);
      for (const group of GROUPS) {
        const mixed = paths(found[group]);
        expect([query, group, mixed]).toEqual([
          query,
          group,
          [...mixed.filter((path) => !CONTRIBUTORS.test(path)), ...mixed.filter((path) => CONTRIBUTORS.test(path))],
        ]);
      }
    }
  });

  it.each([
    ["en", "next steps"],
    ["de", "nächste schritte"],
    ["zh-CN", "下一步"],
  ] as const)("leaves out the headings over nothing but link cards (%s)", (locale, query) => {
    const found = search(sites[locale].search, query, locale);
    expect(GROUPS.flatMap((group) => found[group]).filter((h) => h.label.toLowerCase() === query && !CONTRIBUTORS.test(h.path))).toEqual([]);
  });

  for (const [locale, asked] of Object.entries(ASKED) as [Locale, [string, string][]][])
    it.each(asked)(`finds what "%s" is after (${locale})`, (query, address) => {
      const found = search(sites[locale].search, query, locale);
      const first = [found.pages, found.headings, found.related].flatMap((hits) => hits.slice(0, 3).map((h) => `${h.path}${h.id ? `#${h.id}` : ""}`));
      expect(first).toContain(address);
    });
});
