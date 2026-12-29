import { expect, test } from "@playwright/test";
import { componentPages, examplePages, growToContent, nextFrame, open } from "./support";

const pages = [...componentPages, ...examplePages];

test.describe("phone width", () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });
  for (const path of pages) {
    test(path, async ({ page }) => {
      await open(page, path);
      await growToContent(page, 390);
      const found = await page.evaluate(() => {
        const out: string[] = [];
        const overflow = document.documentElement.scrollWidth - innerWidth;
        if (overflow > 0) out.push(`the page scrolls sideways by ${overflow}px`);
        for (const pane of document.querySelectorAll("[data-preview]")) {
          const box = pane.getBoundingClientRect();
          for (const el of pane.querySelectorAll(".pv-stage *")) {
            const r = el.getBoundingClientRect();
            if (!r.width || !r.height) continue;
            const cs = getComputedStyle(el);
            if (el.tagName === "INPUT" && (cs.opacity === "0" || r.width <= 2)) continue;
            if (cs.position === "fixed") continue;
            let scroller = el.parentElement;
            let contained = false;
            while (scroller && scroller !== pane) {
              if (/(auto|scroll|hidden|clip)/.test(getComputedStyle(scroller).overflowX)) {
                contained = true;
                break;
              }
              scroller = scroller.parentElement;
            }
            if (contained) continue;
            if (r.right > box.right + 1 || r.left < box.left - 1) {
              out.push(
                `${pane.id || "preview"}: ${el.tagName.toLowerCase()} "${(el.textContent ?? "").trim().slice(0, 32)}" spans ${Math.round(r.left - box.left)}–${Math.round(r.right - box.left)} of ${Math.round(box.width)}px`,
              );
              break;
            }
          }
        }
        return out;
      });
      expect(found).toEqual([]);
    });
  }
});

for (const reducedMotion of ["no-preference", "reduce"] as const) {
  test.describe(`no resize loops with ${reducedMotion}`, () => {
    test.use({ reducedMotion });
    for (const path of pages) {
      test(path, async ({ page }) => {
        await page.addInitScript(() => {
          Object.assign(window, { resizeLoops: 0 });
          window.addEventListener("error", (event) => {
            if (String(event.message).includes("ResizeObserver loop")) {
              Object.assign(window, { resizeLoops: (window as unknown as { resizeLoops: number }).resizeLoops + 1 });
            }
          });
        });
        await open(page, path);
        for (const width of [1024, 390, 1440]) {
          await page.setViewportSize({ width, height: 900 });
          await nextFrame(page);
        }
        const triggers = page.locator("main [aria-haspopup='dialog']:not(:disabled, [aria-disabled=true], [inert] *):visible");
        const popups = page.locator(":is([role=dialog], [role=alertdialog]):visible");
        const count = Math.min(await triggers.count(), 6);
        for (let i = 0; i < count; i++) {
          const before = await popups.count();
          await triggers.nth(i).click({ timeout: 5000 });
          await expect.poll(() => popups.count()).toBeGreaterThan(before);
          await page.keyboard.type("g");
          await nextFrame(page);
          await page.keyboard.press("Escape");
          await page.keyboard.press("Escape");
          await expect(popups).toHaveCount(before);
        }
        expect(await page.evaluate(() => (window as unknown as { resizeLoops: number }).resizeLoops)).toBe(0);
      });
    }
  });
}

test("the home page counts the components the sidebar lists, each with its own page", async ({ page }) => {
  await open(page, "/");
  const listed = page.locator('nav[data-sidebar-root] a[href^="/components/"]');
  await expect(page.getByRole("heading", { level: 2, name: "Components" })).toContainText(String(componentPages.length));
  await expect(listed).toHaveCount(componentPages.length);
});

test("table rows keep their padding when text and links wrap, and one-line rows stay 40px, like DataTable's", async ({ page }) => {
  await open(page, "/components/table/states");
  const rows = await page.locator("main table tbody tr").evaluateAll((trs) =>
    trs.map((tr) => {
      const cells = [...tr.querySelectorAll("td")];
      return {
        height: tr.getBoundingClientRect().height,
        wraps: cells.some((td) => {
          const range = document.createRange();
          range.selectNodeContents(td);
          return range.getBoundingClientRect().height > parseFloat(getComputedStyle(td).lineHeight) * 1.5;
        }),
        padding: cells.map((td) => {
          const range = document.createRange();
          range.selectNodeContents(td);
          const text = range.getBoundingClientRect();
          const box = td.getBoundingClientRect();
          return Math.min(text.top - box.top, box.bottom - text.bottom);
        }),
      };
    }),
  );
  expect(rows.some((r) => r.wraps)).toBe(true);
  for (const row of rows) {
    if (!row.wraps) expect(row.height).toBe(40);
    for (const padding of row.padding) expect(padding).toBeGreaterThanOrEqual(10);
  }
  const links = await page
    .locator("main table a")
    .evaluateAll((as) => as.map((a) => ({ display: getComputedStyle(a).display, fragments: a.getClientRects().length })));
  expect(links.every((l) => l.display === "inline")).toBe(true);
  expect(links.some((l) => l.fragments > 1)).toBe(true);
});

test("a name beside a provider's mark stands on the line of its row's figures, and every row of a table ends on a line", async ({ page }) => {
  await open(page, "/components/table/states");
  const table = page.getByRole("table", { name: "Prices per million tokens" }).first();
  const rows = await table.locator("tbody tr").evaluateAll((trs) =>
    trs.map((tr) => {
      const middles = [...tr.querySelectorAll("td")].map((td) => {
        const words = document.createTreeWalker(td, NodeFilter.SHOW_TEXT);
        const range = document.createRange();
        range.selectNodeContents(words.nextNode()!);
        const box = range.getBoundingClientRect();
        return (box.top + box.bottom) / 2;
      });
      return { off: Math.max(...middles) - Math.min(...middles), lines: [...tr.querySelectorAll("td")].every((td) => getComputedStyle(td).boxShadow !== "none") };
    }),
  );
  expect(rows.length).toBeGreaterThan(3);
  for (const row of rows) {
    expect(row.off).toBeLessThanOrEqual(1);
    expect(row.lines).toBe(true);
  }
});

test("an id that copies itself shows in full beside a settings row when the row has room", async ({ page }) => {
  await open(page, "/components/settings-group/states");
  const text = page.locator("main button.cursor-copy", { hasText: "org_01m5btmm86ee096rh834eenxs1" }).first().locator("span").first();
  await expect(text).toBeVisible();
  const { scroll, client } = await text.evaluate((el) => ({ scroll: el.scrollWidth, client: el.clientWidth }));
  expect(scroll).toBeLessThanOrEqual(client);
});

test("a list row in a card keeps a third of its width for the title, and a long badge marked to shrink gives way", async ({ page }) => {
  await open(page, "/components/list/states");
  const row = page.getByRole("grid", { name: "Invitations, a long project" }).locator("[data-row]").first();
  const sizes = await row.evaluate((el) => {
    const cut = (e: Element) => (e as HTMLElement).scrollWidth > (e as HTMLElement).clientWidth + 1;
    const byText = (text: string) => [...el.querySelectorAll<HTMLElement>("span")].find((s) => s.textContent === text && !s.querySelector("span"))!;
    const box = el.getBoundingClientRect();
    const title = byText("priya.raman@northwind.example");
    const subtitle = byText("Invited by Ada Okafor · expires in 21 days");
    const lineHeight = parseFloat(getComputedStyle(subtitle).lineHeight);
    return {
      titleCut: cut(title),
      titleWidth: title.parentElement!.getBoundingClientRect().width / box.width,
      subtitleLines: Math.round(subtitle.getBoundingClientRect().height / lineHeight),
      memberCut: cut(byText("Member")),
      projectCut: cut(byText("Checkout assistant · Developer with production keys")),
      outside: [...el.querySelectorAll("*")].filter((e) => {
        const r = e.getBoundingClientRect();
        return r.width > 1 && (r.left < box.left - 1 || r.right > box.right + 1);
      }).length,
    };
  });
  expect(sizes.titleCut).toBe(false);
  expect(sizes.titleWidth).toBeGreaterThanOrEqual(0.3);
  expect(sizes.subtitleLines).toBeLessThanOrEqual(2);
  expect(sizes.memberCut).toBe(false);
  expect(sizes.projectCut).toBe(true);
  expect(sizes.outside).toBe(0);
});

test("a page header keeps a page's name whole beside more tabs than fit, and cuts only a title that would squeeze the tabs", async ({ page }) => {
  await open(page, "/components/page-header/states");
  const LONG = "Anfrageprotokolle für alle Projekte dieser Organisation";
  const header = async (title: string) =>
    (await page
      .locator("main header")
      .filter({ has: page.getByRole("heading", { name: title, exact: true }) })
      .first()
      .elementHandle())!;
  const [short, long] = [await header("Analytics"), await header(LONG)];
  const sizes = (el: typeof short) =>
    el.evaluate((el) => {
      const text = el.querySelector("h1 > *, h2 > *") as HTMLElement;
      const list = el.querySelector("[role=tablist]") as HTMLElement;
      const style = getComputedStyle(el);
      return {
        cut: text.scrollWidth > text.clientWidth,
        tabs: list.getBoundingClientRect().width,
        scrolls: list.scrollWidth > list.clientWidth,
        room: el.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight),
      };
    });
  // In a small header the tabs leave the title more: they keep 14% of it, and never less than 56px.
  expect(await sizes(short)).toMatchObject({ cut: false, scrolls: true });
  const small = await sizes(long);
  expect(small.room).toBeLessThan(600);
  expect(small.cut).toBe(true);
  expect(small.tabs).toBeCloseTo(Math.max(56, small.room * 0.14), 0);

  // In a wide one they keep what they fill, up to 160px, here beside a title whose words are set so far apart that it is longer than the header.
  for (const el of [short, long]) await el.evaluate((node) => void ((node as HTMLElement).style.width = "1200px"));
  await long.evaluate((node) => void ((node as HTMLElement).style.wordSpacing = "240px"));
  await nextFrame(page);
  expect((await sizes(short)).cut).toBe(false);
  const wide = await sizes(long);
  expect(wide.room).toBeGreaterThan(1143);
  expect(wide.cut).toBe(true);
  expect(wide.scrolls).toBe(false);
  expect(wide.tabs).toBeLessThanOrEqual(160);
});

test("a page header without room keeps the first letters of its name and every action inside its edge", async ({ page }) => {
  await open(page, "/components/page-header/states");
  const header = page
    .locator("main header")
    .filter({ has: page.getByRole("heading", { name: /^checkout-assistant/ }) })
    .first();
  const [box, title, save, tabs] = await Promise.all([
    header.boundingBox(),
    header.getByRole("heading").boundingBox(),
    header.getByRole("button", { name: "Save" }).boundingBox(),
    header.getByRole("tablist").boundingBox(),
  ]);
  expect(title!.width).toBeGreaterThanOrEqual(71);
  expect(tabs!.width).toBeGreaterThanOrEqual(55);
  expect(save!.x + save!.width).toBeLessThanOrEqual(box!.x + box!.width - 15);
});

test("a dashboard spreads its cells by its own width, keeps its metrics on one row, not the window's, and keeps every title whole", async ({ page }) => {
  await open(page, "/components/dashboard/examples");
  const grid = page.getByRole("group", { name: "Usage in the period" }).first();
  const at = async (width: number) => {
    await grid.evaluate((el, w) => {
      (el.parentElement as HTMLElement).style.width = `${w}px`;
    }, width);
    await nextFrame(page);
    return grid.evaluate((el) => {
      const columns = (e: Element) => getComputedStyle(e).gridTemplateColumns.split(" ").length;
      const cells = [...el.querySelectorAll(":scope > section")];
      return {
        columns: columns(el),
        tabRows: new Set([...el.querySelectorAll("[role=tab]")].map((t) => t.getBoundingClientRect().top)).size,
        fullWidth: cells.filter((c) => Math.abs(c.getBoundingClientRect().width - el.getBoundingClientRect().width) < 1).length,
        cells: cells.length,
        cut: [...el.querySelectorAll<HTMLElement>("h2, h2 *")].filter((h) => h.scrollWidth > h.clientWidth + 1).map((h) => h.textContent),
      };
    });
  };
  const narrow = await at(700);
  expect(narrow).toMatchObject({ columns: 1, tabRows: 1, cut: [] });
  expect(narrow.fullWidth).toBe(narrow.cells);
  const wide = await at(1000);
  expect(wide).toMatchObject({ columns: 2, tabRows: 1, cut: [] });
  expect(wide.fullWidth).toBeLessThan(wide.cells);
});

test("what ends the line of a dashboard card's heading ends where its rows and figures do, a word as well as an icon", async ({ page }) => {
  await open(page, "/components/dashboard/examples");
  const grid = page.getByRole("group", { name: "Usage in the period" }).first();
  const right = (el: Element) => {
    const range = document.createRange();
    range.selectNodeContents(el);
    return range.getBoundingClientRect().right;
  };
  const icon = await grid.getByRole("button", { name: "View as table" }).locator("svg").evaluate((el) => el.getBoundingClientRect().right);
  const lead = await grid.getByRole("tablist").evaluate((el) => el.closest("section")!.getBoundingClientRect().right);
  expect(lead - icon).toBeCloseTo(20, 0);
  const word = await grid.getByRole("button", { name: "All 7" }).evaluate(right);
  const figure = await grid.getByRole("list", { name: "Models by requests" }).getByRole("link").first().evaluate((el) => el.getBoundingClientRect().right - 12);
  expect(word).toBeCloseTo(figure, 0);
});

test("a ranking's bars end before its figures, which stand in columns, and a narrow one gives the share's room to the name", async ({ page }) => {
  await open(page, "/components/rank-list/examples");
  const list = page.getByRole("list", { name: "Models by requests" });
  const rows = () =>
    list.locator("li").evaluateAll((items) =>
      items.map((li) => {
        const cells = [...li.querySelectorAll<HTMLElement>(":scope > a > span:not([aria-hidden])")].map((c) => c.getBoundingClientRect());
        return { bar: li.querySelector(".width-motion")!.getBoundingClientRect().right, name: cells[0]!.width, ends: cells.map((c) => Math.round(c.right)), figures: cells[1]! };
      }),
    );
  const wide = await rows();
  for (const row of wide) {
    expect(row.bar).toBeLessThan(row.figures.left);
    expect(row.ends.slice(1), "every column ends where the first row's does").toEqual(wide[0]!.ends.slice(1));
  }
  await expect(list.getByText("53%")).toBeVisible();
  await page.setViewportSize({ width: 390, height: 844 });
  await expect(list.getByText("53%")).toBeHidden();
  await expect(list.getByText("31,425")).toBeVisible();
  for (const row of await rows()) expect(row.name).toBeGreaterThan(140);
});

for (const at of ["", "/de", "/zh-CN"])
  test(`a share bar's parts stand whole on one line or in rows that end with the bar ${at}`, async ({ page }) => {
    await open(page, `${at}/components/share-bar`);
    const bar = page.getByRole("img", { name: /^Tokens?[:：]/ }).first();
    const legend = bar.locator("xpath=../../ul");
    await legend.scrollIntoViewIfNeeded();
    const stands = async () => {
      const end = (await bar.boundingBox())!;
      const items = await legend.locator("li").evaluateAll((all) =>
        all.map((li) => {
          const box = li.getBoundingClientRect();
          const words = [...li.querySelectorAll<HTMLElement>("span")];
          return { top: Math.round(box.top), right: Math.round(box.right), cut: words.some((w) => w.scrollWidth > w.clientWidth && getComputedStyle(w).overflow !== "visible") };
        }),
      );
      expect(items).toHaveLength(5);
      return {
        cut: items.filter((i) => i.cut).length,
        lines: new Set(items.map((i) => i.top)).size,
        inside: items.every((i) => i.right <= Math.round(end.x + end.width)),
        flush: items.every((i) => i.right === Math.round(end.x + end.width)),
      };
    };
    await expect.poll(stands).toMatchObject({ cut: 0, inside: true, lines: 1 });
    await page.setViewportSize({ width: 390, height: 844 });
    await expect.poll(stands).toMatchObject({ cut: 0, flush: true, lines: 5 });
  });

test("in forced colors a dashboard's figures stand on the system's ground, not on the colour of their own text", async ({ page }) => {
  await page.emulateMedia({ forcedColors: "active" });
  await open(page, "/components/dashboard/examples");
  const cells = await page
    .getByRole("group", { name: "Usage in the period" })
    .first()
    .locator(":scope > section")
    .evaluateAll((all) => all.map((el) => [getComputedStyle(el).backgroundColor, getComputedStyle(el.querySelector("h2")!).color]));
  expect(cells).toHaveLength(3);
  for (const [ground, words] of cells) expect(ground).not.toBe(words);
});
