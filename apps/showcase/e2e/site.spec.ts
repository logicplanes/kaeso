import AxeBuilder from "@axe-core/playwright";
import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, test } from "@playwright/test";
import { componentPages, open, overviewPages } from "./support";

const SITE = "https://ui.kaeso.app";
const dist = fileURLToPath(new URL("../dist/", import.meta.url));
const { version } = JSON.parse(readFileSync(fileURLToPath(new URL("../../../package.json", import.meta.url)), "utf8")) as { version: string };
// The commit the site was built from: a pre-release build has components that no release tag contains yet.
const COMMIT = execFileSync("git", ["rev-parse", "HEAD"], { encoding: "utf8" }).trim();
const REBUILT = "the site names another commit than HEAD: build it again after committing";
const LANGS = ["en", "de", "zh-CN"] as const;
const at = (lang: (typeof LANGS)[number], path: string) => (lang === "en" ? path : path === "/" ? `/${lang}` : `/${lang}${path}`);

function builtFiles(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const full = join(dir, name);
    return statSync(full).isDirectory() ? builtFiles(full) : /\.(html|txt|json|js)$/.test(name) ? [full] : [];
  });
}

test.describe("links to the source", () => {
  for (const lang of LANGS) {
    test(`View source opens the component's file at the build's commit in ${lang}`, async ({ request }) => {
      const links = async (slug: string) =>
        [...(await (await request.get(at(lang, `/components/${slug}`))).text()).matchAll(/href="(https:\/\/github\.com\/[^"]+)"/g)].map((m) => m[1]);
      expect(await links("select"), REBUILT).toContain(`https://github.com/logicplanes/kaeso/blob/${COMMIT}/packages/ui/src/components/select/select.tsx`);
      // A component written beside others opens their shared file, not a folder named after its page.
      expect(await links("alert-dialog"), REBUILT).toContain(`https://github.com/logicplanes/kaeso/blob/${COMMIT}/packages/ui/src/components/dialog/dialog.tsx`);
    });
  }

  test("every link into the repository names the build's commit, never a branch or a tag", () => {
    const pinned = /https:\/\/(?:github\.com\/logicplanes\/kaeso\/(?:tree|blob|raw)|raw\.githubusercontent\.com\/logicplanes\/kaeso)\/([^/"\s)]+)/g;
    const refs = new Set<string>();
    for (const file of builtFiles(dist)) for (const m of readFileSync(file, "utf8").matchAll(pinned)) refs.add(m[1] ?? "");
    expect([...refs], REBUILT).toEqual([COMMIT]);
  });

  test("llms.txt points at the build's commit", async ({ request }) => {
    expect(await (await request.get("/llms.txt")).text(), REBUILT).toContain(`- Source: https://github.com/logicplanes/kaeso/tree/${COMMIT}/packages/ui\n`);
  });
});

test.describe("the changelog", () => {
  const words = { en: "Changelog", de: "Änderungen", "zh-CN": "更新日志" } as const;
  for (const lang of LANGS) {
    test(`the sidebar's changelog leads to kaeso.app in ${lang}`, async ({ page }) => {
      await open(page, at(lang, "/"));
      const site = lang === "en" ? "https://kaeso.app" : `https://kaeso.app/${lang}`;
      await expect(page.getByRole("navigation").getByRole("link", { name: words[lang], exact: true })).toHaveAttribute("href", `${site}/changelog`);
    });
  }

  test("the package version on the start page leads to its release on kaeso.app", async ({ page }) => {
    await open(page, "/de");
    await expect(page.getByRole("link", { name: `Version ${version}` })).toHaveAttribute("href", `https://kaeso.app/de/changelog/${version}`);
  });

  test("the site keeps no changelog of its own", async ({ request }) => {
    for (const path of ["/changelog", "/de/changelog", "/zh-CN/changelog"]) expect((await request.get(path)).status(), path).toBe(404);
  });
});

test.describe("legal pages", () => {
  const words = { en: ["Legal", "Legal notice", "Privacy"], de: ["Rechtliches", "Impressum", "Datenschutz"], "zh-CN": ["法律信息", "法律声明", "隐私政策"] } as const;
  for (const lang of LANGS) {
    for (const path of ["/", "/components/button", "/installation", "/404"]) {
      test(`the foot of ${path} links to the legal notice and the privacy policy in ${lang}`, async ({ page }) => {
        await open(page, at(lang, path));
        const [label, notice, privacy] = words[lang];
        const legal = page.getByRole("navigation", { name: label, exact: true });
        await legal.scrollIntoViewIfNeeded();
        await expect(legal).toBeVisible();
        const site = lang === "en" ? "https://kaeso.app" : `https://kaeso.app/${lang}`;
        await expect(legal.getByRole("link", { name: new RegExp(`^${notice}`) })).toHaveAttribute("href", `${site}/impressum`);
        await expect(legal.getByRole("link", { name: new RegExp(`^${privacy}`) })).toHaveAttribute("href", `${site}/datenschutz`);
      });
    }
  }
});

test.describe("for search engines and link previews", () => {
  test("robots.txt allows everything and names the sitemap", async ({ request }) => {
    expect(await (await request.get("/robots.txt")).text()).toBe(`User-agent: *\nAllow: /\n\nSitemap: ${SITE}/sitemap.xml\n`);
  });

  test("the sitemap lists every page in every language with its alternates, and nothing that isn't indexed", async ({ request }) => {
    const xml = await (await request.get("/sitemap.xml")).text();
    const locs = [...xml.matchAll(/<loc>([^<]+)<\/loc>/g)].map((m) => (m[1] ?? "").slice(SITE.length) || "/");
    const pages = [...overviewPages, ...componentPages];
    expect(new Set(locs)).toEqual(new Set(LANGS.flatMap((lang) => pages.map((p) => at(lang, p)))));
    expect(locs.filter((l) => /\/(examples|states|404)$/.test(l))).toEqual([]);
    const button = /<url>\s*<loc>https:\/\/ui\.kaeso\.app\/de\/components\/button<\/loc>([\s\S]*?)<\/url>/.exec(xml)?.[1] ?? "";
    expect([...button.matchAll(/hreflang="([^"]+)" href="([^"]+)"/g)].map((m) => [m[1], m[2]])).toEqual([
      ["en", `${SITE}/components/button`],
      ["de", `${SITE}/de/components/button`],
      ["zh-CN", `${SITE}/zh-CN/components/button`],
      ["x-default", `${SITE}/components/button`],
    ]);
    const dated = [...xml.matchAll(/<loc>[^<]+<\/loc>\s*<lastmod>(\d{4}-\d{2}-\d{2})<\/lastmod>/g)];
    expect(dated).toHaveLength(locs.length);
  });

  test("a page names itself, its languages and its preview image", async ({ page }) => {
    await page.goto("/de/components/button");
    const head = page.locator("head");
    const content = (selector: string) => head.locator(selector).getAttribute("content");
    await expect(page).toHaveTitle("Button · Kaeso UI");
    await expect(head.locator('link[rel="canonical"]')).toHaveAttribute("href", `${SITE}/de/components/button`);
    expect(await content('meta[property="og:url"]')).toBe(`${SITE}/de/components/button`);
    expect(await content('meta[property="og:site_name"]')).toBe("Kaeso UI");
    expect(await content('meta[property="og:locale"]')).toBe("de_DE");
    expect(await head.locator('meta[property="og:locale:alternate"]').evaluateAll((els) => els.map((e) => e.getAttribute("content")))).toEqual(["en_US", "zh_CN"]);
    expect(await content('meta[property="og:image"]')).toBe(`${SITE}/og.png`);
    expect(await content('meta[name="twitter:card"]')).toBe("summary_large_image");
    expect(await content('meta[name="description"]')).toBe(await content('meta[property="og:description"]'));
    expect(await head.locator('meta[name="robots"]').count()).toBe(0);
    expect(await head.locator('script[type="application/ld+json"]').count()).toBe(0);
  });

  test("the home page describes the site as a website in its language", async ({ page }) => {
    await page.goto("/zh-CN");
    const data = JSON.parse((await page.locator('head script[type="application/ld+json"]').textContent()) ?? "{}");
    expect(data).toEqual({
      "@context": "https://schema.org",
      "@type": "WebSite",
      name: "Kaeso UI",
      url: `${SITE}/zh-CN`,
      inLanguage: "zh-CN",
      description: "构成 Kaeso 的 React 组件：纯白或纯黑，沉静，适合人们整天使用的工具。",
    });
  });

  for (const path of ["/404", "/de/404", "/components/button/examples", "/zh-CN/components/button/states"]) {
    test(`${path} is kept out of search results`, async ({ request }) => {
      const html = await (await request.get(path)).text();
      expect(html).toContain('<meta name="robots" content="noindex">');
      expect(html).not.toContain('rel="canonical"');
    });
  }

  test("the address of a removed component gets the page for unknown addresses, with the search and every component beside it", async ({ page }) => {
    const answer = await page.goto("/components/client-button");
    expect(answer?.status()).toBe(404);
    await expect(page.getByRole("heading", { name: "This page doesn't exist." })).toBeVisible();
    await expect(page.getByRole("link", { name: "Go to the overview" })).toBeVisible();
    await expect(page.getByRole("button", { name: "Search" })).toBeVisible();
    await expect(page.getByRole("navigation").getByRole("link", { name: "Button", exact: true })).toBeVisible();
  });

  test("the manifest, the icons and the preview image are served", async ({ request }) => {
    const manifest = (await (await request.get("/site.webmanifest")).json()) as { name: string; icons: { src: string }[] };
    expect(manifest.name).toBe("Kaeso UI");
    for (const src of ["/favicon.svg", "/favicon-32.png", "/favicon-dark-32.png", "/apple-touch-icon.png", ...manifest.icons.map((i) => i.src)])
      expect((await request.get(src)).status(), src).toBe(200);
    const png = Buffer.from(await (await request.get("/og.png")).body());
    expect([png.readUInt32BE(16), png.readUInt32BE(20)]).toEqual([1200, 630]);
  });
});

test.describe("search beyond names", () => {
  const cases = {
    en: {
      section: "Buttons and links",
      reasons: [
        ["beside selects", "Example: In a bar"],
        ["cancel create", "Example: In a form"],
        ["others stay quiet", "Description"],
        ["pressed", "Prop: pressed"],
      ],
    },
    de: {
      section: "Buttons und Links",
      reasons: [
        ["neben auswahlfeldern", "Beispiel: In einer Leiste"],
        ["cancel create", "Beispiel: In einem Formular"],
        ["speichert ein Formular", "Beschreibung"],
        ["pressed", "Prop: pressed"],
      ],
    },
    "zh-CN": {
      section: "按钮与链接",
      reasons: [
        ["选择框旁边", "示例：在工具栏中"],
        ["cancel create", "示例：在表单中"],
        ["其余保持安静", "描述"],
        ["pressed", "属性：pressed"],
      ],
    },
  } as const;

  for (const lang of LANGS) {
    test(`finds a component by an example, the words it shows, its description and a prop, and says why, in ${lang}`, async ({ page }) => {
      const c = cases[lang];
      await open(page, at(lang, "/installation"));
      await page.keyboard.press("ControlOrMeta+k");
      const dialog = page.getByRole("dialog");
      const input = dialog.getByRole("combobox");
      const button = dialog.getByRole("option", { name: /^Button\W/ });
      for (const [query, reason] of c.reasons) {
        await input.fill(query);
        await expect(button.getByText(reason)).toBeVisible();
      }
      await input.fill("butt");
      await expect(button.getByText(c.section)).toBeVisible();
      await input.fill(`${c.section} pressed`);
      await expect(button.getByText(c.reasons[3]![1])).toBeVisible();
      await dialog.getByRole("option", { name: /^Button\W/ }).click();
      await expect(page).toHaveURL(at(lang, "/components/button"));
    });
  }
});

test.describe("search on a phone", () => {
  test.use({ viewport: { width: 375, height: 812 }, hasTouch: true, isMobile: true });

  const words = {
    en: { search: "Search", nav: "Open navigation", placeholder: "Search pages, components, props and examples" },
    de: { search: "Suchen", nav: "Navigation öffnen", placeholder: "Seiten, Komponenten, Props und Beispiele suchen" },
    "zh-CN": { search: "搜索", nav: "打开导航", placeholder: "搜索页面、组件、属性和示例" },
  } as const;

  for (const lang of LANGS) {
    test(`opens from the header in ${lang}`, async ({ page }) => {
      const w = words[lang];
      await open(page, at(lang, "/components/button"));
      const header = page.locator("header").filter({ has: page.getByRole("button", { name: w.nav }) });
      const search = header.getByRole("button", { name: w.search });
      await expect(search).toBeVisible();
      await expect(search).toHaveAttribute("aria-haspopup", "dialog");
      const [searchBox, navBox] = [await search.boundingBox(), await header.getByRole("button", { name: w.nav }).boundingBox()];
      expect(searchBox && navBox && searchBox.x + searchBox.width <= navBox.x && searchBox.y === navBox.y).toBe(true);
      await search.click();
      const input = page.getByPlaceholder(w.placeholder);
      await expect(input).toBeFocused();
      await input.fill("Select");
      await page.getByRole("option", { name: /^Select(?!\w)/ }).click();
      await expect(page).toHaveURL(at(lang, "/components/select"));
    });
  }

  test("the keyboard shortcut still opens it", async ({ page }) => {
    await open(page, "/");
    await page.keyboard.press("ControlOrMeta+k");
    await expect(page.getByPlaceholder(words.en.placeholder)).toBeFocused();
  });

  for (const theme of ["light", "dark"] as const) {
    test(`the header passes axe in ${theme}`, async ({ page }) => {
      await page.emulateMedia({ colorScheme: theme });
      await open(page, "/de/installation");
      const { violations } = await new AxeBuilder({ page }).include("header").withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"]).analyze();
      expect(violations.map((v) => v.id)).toEqual([]);
    });
  }
});
