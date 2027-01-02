import { readFileSync } from "node:fs";
import { join } from "node:path";
import "~/api/early";
import { afterEach, describe, expect, it, onTestFinished, vi } from "vitest";
import { outlineOf } from "~/shell/page-pending";
import { ORG_AREA_PAGES, orgPath, PROJECT_PAGES, projectPath } from "~/shell/pages";

const script = readFileSync(join(process.cwd(), "src/boot.js"), "utf8");
const html = readFileSync(join(process.cwd(), "index.html"), "utf8");
const root = document.documentElement;

function open(path: string): string[] {
  window.history.replaceState(null, "", path);
  // Kept out of the document, which would fetch them.
  const asked: string[] = [];
  const append = vi.spyOn(document.head, "append").mockImplementation((...links) => {
    for (const link of links) if (link instanceof HTMLLinkElement) asked.push(link.getAttribute("href") ?? "");
  });
  // The page runs it as a file of its own.
  new Function(script)();
  append.mockRestore();
  return asked;
}

const API = "/platform/v1";
const ORG = `${API}/orgs/org_1`;
const PROJECT = `${ORG}/projects/proj_1`;

/** What is asked for early at an address, once the rights are known; `rights` are what the session and the project say one holds. */
async function askedEarly(path: string, rights: string[], meanwhile: () => void = () => undefined, zone = "UTC"): Promise<string[]> {
  const answers: Record<string, unknown> = {
    [`${API}/auth/session`]: {
      memberships: [
        { org_id: "org_1", rights },
        { org_id: "org_2", rights: ["usage.org.view", "costs.org.view"] },
      ],
    },
    [`${PROJECT}/my-rights`]: { rights: rights.map((right) => ({ right })) },
  };
  vi.stubGlobal("fetch", (href: string) =>
    Promise.resolve(Response.json(answers[href] ?? {}, { status: rights.length ? 200 : 401, headers: { "kaeso-time-zone": zone } })),
  );
  open(path);
  meanwhile();
  await new Promise((done) => setTimeout(done, 20));
  return [...(window.kaesoEarly?.keys() ?? [])];
}

describe("what runs before the console's code is in", () => {
  afterEach(() => {
    root.removeAttribute("data-boot");
    root.removeAttribute("data-theme");
    window.history.replaceState(null, "", "/");
    window.kaesoEarly = undefined;
    vi.unstubAllGlobals();
    vi.useRealTimers();
  });

  it("asks at once who is signed in and marks the shape of its page", () => {
    // Nothing the console takes only once someone is signed in: a refusal would wait for the page after the sign-in.
    expect(open("/orgs/org_1/projects/proj_1/keys")).toEqual(["/platform/v1/me/memberships"]);
    expect(window.kaesoEarly?.has("/platform/v1/auth/session")).toBe(true);
    expect(root.dataset["boot"]).toBe("tabs filters head rows");
    open("/orgs/org_1/projects/proj_1");
    expect(root.dataset["boot"]).toBe("overview");
  });

  it("marks the outline the console itself draws for a page that takes longer, for every page", () => {
    const [org, project] = [orgPath("org_1"), projectPath("org_1", "proj_1")];
    const marks = Object.fromEntries(
      [
        "/",
        org,
        `${org}/`,
        ...ORG_AREA_PAGES.filter(({ path }) => path).map(({ path }) => `${org}/${path}`),
        ...PROJECT_PAGES.map(({ path }) => (path ? `${project}/${path}` : project)),
        `${project}/analytics/members`,
        "/settings",
        "/settings/orgs/org_1/members",
      ].map((path) => {
        open(path);
        expect(root.dataset["boot"], path).toBe(outlineOf(path));
        return [path.replace(/^\/orgs\/org_1(\/projects\/proj_1)?/, (_, inside) => (inside ? "project" : "org")), root.dataset["boot"]];
      }),
    );
    expect(marks).toMatchObject({
      "/": "overview",
      org: "overview",
      "org/analytics": "name",
      "org/providers": "tabs head marks rows",
      project: "overview",
      "project/analytics": "name",
      "project/analytics/members": "name",
      "project/playground": "name",
      "project/logs": "filters",
      "project/models": "tabs filters head group marks rows",
      "project/keys": "tabs filters head rows",
      "project/limits": "tabs filters group rows",
      "project/settings": "settings",
      "/settings/orgs/org_1/members": "settings",
    });
  });

  it("leaves the sidebar's panel the room it will have, until the first page is drawn", async () => {
    localStorage.clear();
    onTestFinished(() => localStorage.clear());
    const panel = () => [root.dataset["bootPanel"], root.style.getPropertyValue("--boot-width")];
    const keep = (what: string, value: unknown) => localStorage.setItem(`kaeso:kaeso:sidebar:${what}`, JSON.stringify(value));
    const drawn = async () => {
      root.removeAttribute("data-boot");
      await Promise.resolve();
      expect(panel()).toEqual([undefined, ""]);
    };
    open("/orgs/org_1");
    expect(panel(), "where the window has room for it").toEqual(["", "248px"]);
    await drawn();
    keep("width", 900);
    open("/orgs/org_1");
    expect(panel(), "no wider than it can be").toEqual(["", "280px"]);
    await drawn();
    for (const [collapsed, mark] of [
      [true, "hidden"],
      [false, "shown"],
    ] as const) {
      keep("collapsed", collapsed);
      open("/orgs/org_1");
      expect(panel(), "as the person chose").toEqual([mark, "280px"]);
      await drawn();
    }
  });

  it("takes the outline away once it is known that nobody is signed in, and keeps it when only the answer fails", async () => {
    const answered = async (session: () => Promise<Response>) => {
      vi.stubGlobal("fetch", session);
      open("/orgs/org_1");
      expect(root.dataset["boot"]).toBe("overview");
      await new Promise((done) => setTimeout(done));
      return root.hasAttribute("data-boot");
    };
    expect(await answered(() => Promise.resolve(Response.json({}, { status: 401 })))).toBe(false);
    expect(await answered(() => Promise.resolve(Response.json({}, { status: 502 })))).toBe(true);
    expect(await answered(() => Promise.reject(new TypeError("Failed to fetch")))).toBe(true);
    expect(await answered(() => Promise.resolve(Response.json({ memberships: [] })))).toBe(true);
  });

  it("takes the outline away when the console fails before it has drawn anything, and not for a picture that is missing", () => {
    onTestFinished(() => void (document.body.innerHTML = ""));
    document.body.innerHTML = '<div id="root"></div><img />';
    open("/orgs/org_1");
    document.querySelector("img")?.dispatchEvent(new Event("error"));
    expect(root).toHaveAttribute("data-boot");
    window.dispatchEvent(new ErrorEvent("error", { message: "x is not a function" }));
    expect(root).not.toHaveAttribute("data-boot");
    document.body.innerHTML = '<div id="root"><main></main></div>';
    open("/orgs/org_1");
    window.dispatchEvent(new ErrorEvent("error", { message: "x is not a function" }));
    expect(root).toHaveAttribute("data-boot");
  });

  it("keeps the room of a release's banner over an organization's board where one stood at the last visit", async () => {
    onTestFinished(() => localStorage.clear());
    open("/orgs/org_1");
    expect(root).not.toHaveAttribute("data-boot-banner");
    localStorage.setItem("kaeso:release-banner", "1");
    open("/orgs/org_1/projects/proj_1");
    expect(root).not.toHaveAttribute("data-boot-banner");
    open("/orgs/org_1");
    expect(root).toHaveAttribute("data-boot-banner");
    root.removeAttribute("data-boot");
    await Promise.resolve();
    expect(root).not.toHaveAttribute("data-boot-banner");
  });

  it("lets the bars that come after the outline go on where its own were", async () => {
    vi.useFakeTimers({ toFake: ["performance"] });
    open("/orgs/org_1");
    root.dispatchEvent(new Event("animationstart"));
    vi.advanceTimersByTime(700);
    document.body.innerHTML = '<i class="animate-skeleton"></i>';
    root.removeAttribute("data-boot");
    await Promise.resolve();
    expect(document.querySelector<HTMLElement>(".animate-skeleton")?.style.getPropertyValue("--k-skeleton-delay")).toBe("-700ms");
    document.body.innerHTML = "";
  });

  it("does neither on the pages outside the console, such as sign-in and a shared link", () => {
    for (const path of ["/sign-in", "/share/abc", "/invite", "/setup"]) {
      expect(open(path)).toEqual([]);
      expect(root).not.toHaveAttribute("data-boot");
    }
  });

  describe("what the overview and Analytics ask for", () => {
    const now = () => vi.useFakeTimers({ now: new Date("2026-03-01T00:30:00Z"), toFake: ["Date"] });
    const usage = (of: string, groups: string, by: string) =>
      `${of}/usage/split?from=2026-01-31&to=2026-03-01&step=day&${groups}&then_top=8&top=20&top_by=${by}&time_zone=instance`;

    it("goes out as soon as the rights to it are known, and as the page would ask with them", async () => {
      now();
      expect(await askedEarly("/orgs/org_1/projects/proj_1", ["usage.view"])).toContain(`${PROJECT}/overview`);
      expect(await askedEarly("/orgs/org_1/projects/proj_1/analytics", ["usage.view", "costs.view"])).toContain(usage(PROJECT, "by=model&then=member", "cost"));
      expect(await askedEarly("/orgs/org_1/projects/proj_1/analytics", ["usage.view"])).toContain(usage(PROJECT, "by=model&then=member", "requests"));
      expect(await askedEarly("/orgs/org_1/analytics", ["usage.org.view", "costs.org.view"])).toContain(usage(ORG, "by=project&then=model", "cost"));
      expect(await askedEarly("/orgs/org_1/analytics", ["usage.org.view"])).toContain(usage(ORG, "by=project&then=model", "requests"));
    });

    it("ends with the install's day, which begins before UTC's or after it", async () => {
      const last = async (zone: string, at: string) => {
        vi.useFakeTimers({ now: new Date(at), toFake: ["Date"] });
        const asked = await askedEarly("/orgs/org_1/analytics", ["usage.org.view"], undefined, zone);
        return /from=([\d-]+)&to=([\d-]+)/.exec(asked.join())?.slice(1);
      };
      expect(await last("Europe/Berlin", "2026-01-14T23:30:00Z")).toEqual(["2025-12-17", "2026-01-15"]);
      expect(await last("Europe/Berlin", "2026-07-14T22:30:00Z")).toEqual(["2026-06-16", "2026-07-15"]);
      expect(await last("America/Los_Angeles", "2026-07-15T03:00:00Z")).toEqual(["2026-06-15", "2026-07-14"]);
    });

    it("doesn't go out for somebody without the right to it, nor for nobody", async () => {
      for (const rights of [["project.view", "costs.view", "org.view", "costs.org.view"], []])
        for (const path of ["/orgs/org_1/projects/proj_1", "/orgs/org_1/projects/proj_1/analytics", "/orgs/org_1/analytics"])
          expect(
            (await askedEarly(path, rights)).filter((href) => /overview|split/.test(href)),
            `${path} with ${rights.join()}`,
          ).toEqual([]);
    });

    it("doesn't go out for an address that says more, whose question the page alone knows", async () => {
      const all = ["usage.view", "costs.view", "usage.org.view", "costs.org.view"];
      for (const path of [
        "/orgs/org_1/analytics/models",
        "/orgs/org_1/analytics?period=7d",
        "/orgs/org_1/projects/proj_1/analytics/keys",
        "/orgs/org_1/projects/proj_1/keys",
        "/orgs/org_1",
      ])
        expect(
          (await askedEarly(path, all)).filter((href) => /overview|split/.test(href)),
          path,
        ).toEqual([]);
    });

    it("doesn't go out once what was asked for before is nobody's any more", async () => {
      expect(await askedEarly("/orgs/org_1/projects/proj_1", ["usage.view"], () => (window.kaesoEarly = undefined))).toEqual([]);
    });

    it("leaves the console the whole answer it read the rights from", async () => {
      await askedEarly("/orgs/org_1/projects/proj_1", ["usage.view"]);
      const mine = await window.kaesoEarly?.get(`${PROJECT}/my-rights`)?.answer;
      expect(await mine?.json()).toEqual({ rights: [{ right: "usage.view" }] });
    });
  });

  it("keeps no connection for an answer nobody takes: a refusal is read at once, and what is left after half a minute is let go", async () => {
    vi.useFakeTimers();
    const ended = vi.fn();
    const refusal = Response.json({ error: { type: "not_found" } }, { status: 404, headers: { "x-from": "the gateway" } });
    const left = new Response(new ReadableStream({ cancel: ended }));
    vi.stubGlobal("fetch", (href: string) =>
      href.endsWith("/aliases/al_gone")
        ? Promise.resolve(refusal)
        : href.endsWith("/models")
          ? Promise.resolve(left)
          : Promise.reject(new TypeError("Failed to fetch")),
    );
    open("/orgs/org_1/projects/proj_1/models/aliases/al_gone");
    await vi.advanceTimersByTimeAsync(0);
    expect(refusal.bodyUsed).toBe(true);
    const handed = await window.kaesoEarly?.get(`${PROJECT}/aliases/al_gone`)?.answer;
    expect([handed?.status, handed?.headers.get("x-from"), await handed?.json()]).toEqual([404, "the gateway", { error: { type: "not_found" } }]);
    await vi.advanceTimersByTimeAsync(29_000);
    expect(ended).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(2_000);
    expect(ended).toHaveBeenCalledOnce();
  });

  it("asks on Models for what is in the list, and in the route editor only for the alias its address names", () => {
    const models = "/orgs/org_1/projects/proj_1/models";
    const asked = (path: string) => {
      open(path);
      return [...(window.kaesoEarly?.keys() ?? [])].filter((href) => /\/(models|aliases)/.test(href)).map((href) => href.slice(PROJECT.length));
    };
    vi.stubGlobal("fetch", () => Promise.resolve(Response.json({}, { status: 401 })));
    expect(asked(models)).toEqual(["/models", "/aliases"]);
    expect(asked(`${models}/`)).toEqual(["/models", "/aliases"]);
    expect(asked(`${models}/aliases/al_1`)).toEqual(["/models", "/aliases/al_1"]);
    expect(asked(`${models}/aliases/new`)).toEqual(["/models"]);
    expect(asked(`${models}/aliases`), "no page").toEqual(["/models"]);
  });

  const colours = () => [...document.querySelectorAll<HTMLMetaElement>('meta[name="theme-color"]')].map((m) => m.content);
  it("colours the strip behind a phone's clock like the theme chosen here", async () => {
    // The two the page ships with, for the device's light and dark.
    const metas = html.match(/<meta name="theme-color"[^>]*>/g) ?? [];
    document.head.insertAdjacentHTML("beforeend", metas.join(""));
    const shipped = colours();
    expect(new Set(shipped).size).toBe(2);
    open("/sign-in");
    root.dataset["theme"] = "dark";
    await new Promise((done) => setTimeout(done));
    const [light, dark] = shipped;
    expect(colours()).toEqual([dark, dark]);
    root.removeAttribute("data-theme");
    await new Promise((done) => setTimeout(done));
    expect(colours()).toEqual([light, dark]);
    document.querySelectorAll('meta[name="theme-color"]').forEach((m) => m.remove());
  });
});
