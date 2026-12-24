import { join } from "node:path";
import { describe, expect, it } from "vitest";
import type { Locale } from "~/i18n/locales";
import { buildDocs } from "../../scripts/content/docs.ts";
import { search } from "./search-rank";

const root = join(import.meta.dirname, "..", "..");
const { sites } = buildDocs(join(root, "content"), join(root, "..", ".."), "1.0.0", undefined, { dated: false });

// What people type, and the page or heading they are after: it is among the first three of its group.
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
    ["存储的回复", "/zh-CN/console/organizations-and-projects#存储的回复"],
  ],
};

describe("the search over the real pages", () => {
  it("finds every guide's headings by their own words", () => {
    for (const [locale, site] of Object.entries(sites) as [Locale, (typeof sites)[Locale]][]) {
      const lost = site.search
        .filter((e) => !/(^|\/)development(\/|$)/.test(e.path))
        .flatMap((e) => e.sections.filter((s) => s.label && s.level === 2).map((s) => ({ path: e.path, label: s.label })))
        .filter(({ label }, i) => i % 5 === 0 && label)
        .filter(({ label }) => !search(site.search, label, locale).headings.some((h) => h.label === label));
      expect(lost.map((l) => `${l.path}: ${l.label}`)).toEqual([]);
    }
  });

  for (const [locale, asked] of Object.entries(ASKED) as [Locale, [string, string][]][])
    it.each(asked)(`finds what "%s" is after (${locale})`, (query, address) => {
      const found = search(sites[locale].search, query, locale);
      const first = [found.pages, found.headings].flatMap((hits) => hits.slice(0, 3).map((h) => `${h.path}${h.id ? `#${h.id}` : ""}`));
      expect(first).toContain(address);
    });
});
