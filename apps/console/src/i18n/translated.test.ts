import { afterEach, describe, expect, it, vi } from "vitest";
import type { AnyRouter } from "@tanstack/react-router";
import type { Catalog } from "./translated";

vi.mock("./library", () => ({ LocaleProvider: () => null, loadUiMessages: async (locale: string) => ({ "dialog.close": `close in ${locale}` }) }));

type BeforeLoad = (context: { matches: { routeId: string }[]; preload?: boolean }) => unknown;
interface FakeRoute {
  id: string;
  options: { beforeLoad?: BeforeLoad };
}

function gated<T>(value: T) {
  let open!: () => void;
  const opened = new Promise<void>((resolve) => (open = resolve));
  const fetch = vi.fn(() => opened.then(() => ({ default: value })));
  return { fetch, open };
}

function router(routes: FakeRoute[], at: FakeRoute[] = routes, shown: FakeRoute[] = []): AnyRouter {
  return {
    routesById: Object.fromEntries(routes.map((r) => [r.id, r])),
    latestLocation: { pathname: "/somewhere" },
    state: { matches: shown.map((r) => ({ routeId: r.id })) },
    subscribe: () => () => undefined,
    getMatchedRoutes: () => [at, {}, at.at(-1)],
  } as unknown as AnyRouter;
}

const lane = (...ids: string[]) => ({ matches: ids.map((routeId) => ({ routeId })) });

async function fresh() {
  vi.resetModules();
  const i18n = await import("./index");
  const translated = await import("./translated");
  return { ...i18n, ...translated };
}

afterEach(() => vi.resetModules());

describe("a language's texts by route", () => {
  it("starts with the shell's texts and those of the routes the page is on, and waits for them", async () => {
    const { translate } = await fresh();
    const logs = gated({ "logs.title": "Protokolle" });
    const catalog: Catalog = {
      shell: { "shell.home": "Start" },
      errors: async () => ({ default: {} }),
      late: async () => ({ default: {} }),
      routes: { "/logs": logs.fetch },
    };
    let done = false;
    const loading = translate(
      "de",
      Promise.resolve(catalog),
      router([
        { id: "__root__", options: {} },
        { id: "/logs", options: {} },
      ]),
    ).then((l) => {
      done = true;
      return l;
    });
    await vi.waitFor(() => expect(logs.fetch).toHaveBeenCalledOnce());
    expect(done).toBe(false);
    logs.open();
    const loaded = await loading;
    expect(loaded.messages).toEqual({ "shell.home": "Start", "logs.title": "Protokolle" });
    expect(loaded.ui).toEqual({ "dialog.close": "close in de" });
    expect(loaded.locale).toBe("de");
  });

  it("holds a route's own beforeLoad until its texts are in, and starts every route of the change of page at once", async () => {
    const { translate, apply, t } = await fresh();
    const keys = gated({ "keys.title": "Schlüssel" });
    const settings = gated({ "org.title": "Einstellungen" });
    const order: string[] = [];
    const root: FakeRoute = { id: "__root__", options: {} };
    const keysRoute: FakeRoute = {
      id: "/keys",
      options: {
        beforeLoad: () => {
          order.push(t("keys.title", "Keys"));
          return { gate: "passed" };
        },
      },
    };
    const settingsRoute: FakeRoute = { id: "/settings", options: {} };
    const catalog: Catalog = {
      shell: {},
      errors: async () => ({ default: {} }),
      late: async () => ({ default: {} }),
      routes: { "/keys": keys.fetch, "/settings": settings.fetch },
    };
    apply(await translate("de", Promise.resolve(catalog), router([root, keysRoute, settingsRoute], [root])));

    const started = root.options.beforeLoad?.(lane("__root__", "/settings", "/keys"));
    expect(started).toBeUndefined();
    expect(keys.fetch).toHaveBeenCalledOnce();
    expect(settings.fetch).toHaveBeenCalledOnce();

    const passed = keysRoute.options.beforeLoad?.(lane("__root__", "/settings", "/keys"));
    await Promise.resolve();
    expect(order).toEqual([]);
    keys.open();
    expect(await passed).toEqual({ gate: "passed" });
    expect(order).toEqual(["Schlüssel"]);
    expect(keys.fetch).toHaveBeenCalledOnce();
  });

  it("leaves English pages as they were", async () => {
    const { translate, apply } = await fresh();
    const original = vi.fn(() => "context");
    const route: FakeRoute = { id: "/keys", options: { beforeLoad: original } };
    const fetch = vi.fn(async () => ({ default: { "keys.title": "Schlüssel" } }));
    apply(
      await translate(
        "de",
        Promise.resolve({
          shell: {},
          errors: async () => ({ default: {} }),
          late: async () => ({ default: {} }),
          late: async () => ({ default: {} }),
          routes: { "/keys": fetch },
        }),
        router([route], []),
      ),
    );
    apply({ locale: "en", messages: {}, ui: {}, provider: undefined });

    expect(route.options.beforeLoad?.(lane("/keys"))).toBe("context");
    expect(fetch).not.toHaveBeenCalled();
  });

  const down = () => Promise.reject(new Error("The chunk couldn't be fetched."));
  const errors = async () => ({ default: {} });

  it("asks once more for a route's texts that don't arrive, before anything of the route is drawn", async () => {
    const { translate, apply, showsWith, t } = await fresh();
    const show = vi.fn(async () => undefined);
    showsWith(show);
    const fetch = vi
      .fn<() => Promise<{ default: Record<string, string> }>>()
      .mockImplementationOnce(down)
      .mockResolvedValueOnce({ default: { "keys.title": "Schlüssel" } });
    const route: FakeRoute = { id: "/keys", options: { beforeLoad: () => t("keys.title", "Keys") } };
    apply(await translate("de", Promise.resolve({ shell: {}, errors, routes: { "/keys": fetch } }), router([route], [])));

    expect(await route.options.beforeLoad?.(lane("/keys"))).toBe("Schlüssel");
    expect(fetch).toHaveBeenCalledTimes(2);
    expect(show).not.toHaveBeenCalled();
  });

  it("turns the whole console English before a route without its texts is drawn, but not for a page that is only pointed at", async () => {
    const { translate, apply, showsWith } = await fresh();
    const order: string[] = [];
    showsWith(async (next, instead) => void order.push(`all of it in ${instead ?? next}`));
    const route: FakeRoute = { id: "/keys", options: { beforeLoad: () => void order.push("the route") } };
    apply(await translate("de", Promise.resolve({ shell: {}, errors, routes: { "/keys": down } }), router([route], [])));

    await route.options.beforeLoad?.({ ...lane("/keys"), preload: true });
    expect(order).toEqual(["the route"]);
    await route.options.beforeLoad?.(lane("/keys"));
    expect(order).toEqual(["the route", "all of it in en", "the route"]);
  });

  it("isn't there without the texts of a page that shows", async () => {
    const { translate } = await fresh();
    const keys: FakeRoute = { id: "/keys", options: {} };
    const home: FakeRoute = { id: "/", options: {} };
    const catalog = { shell: {}, errors, routes: { "/keys": down, "/": async () => ({ default: { "home.title": "Start" } }) } };
    await expect(translate("de", Promise.resolve(catalog), router([keys, home], [home], [keys]))).rejects.toThrow("/keys");
    expect((await translate("de", Promise.resolve(catalog), router([keys, home], [home]))).messages).toEqual({ "home.title": "Start" });
  });

  it("waits for the texts of a page that was opened while it loads", async () => {
    const { translate } = await fresh();
    const home = gated({ "home.title": "Start" });
    const keys = gated({ "keys.title": "Schlüssel" });
    const at: FakeRoute[] = [{ id: "/", options: {} }];
    const app = router(
      [
        { id: "/", options: {} },
        { id: "/keys", options: {} },
      ],
      at,
    );
    const loading = translate("de", Promise.resolve({ shell: {}, errors, routes: { "/": home.fetch, "/keys": keys.fetch } }), app);
    await vi.waitFor(() => expect(home.fetch).toHaveBeenCalledOnce());
    at.splice(0, 1, { id: "/keys", options: {} });
    home.open();
    await vi.waitFor(() => expect(keys.fetch).toHaveBeenCalledOnce());
    keys.open();
    expect((await loading).messages).toEqual({ "home.title": "Start", "keys.title": "Schlüssel" });
  });

  it("loads a route's texts again in the language someone switches to, and wraps each route once", async () => {
    const { translate, apply, t } = await fresh();
    const original = vi.fn(() => undefined);
    const route: FakeRoute = { id: "/keys", options: { beforeLoad: original } };
    const german = vi.fn(async () => ({ default: { "keys.title": "Schlüssel" } }));
    const chinese = vi.fn(async () => ({ default: { "keys.title": "密钥" } }));
    const app = router([route]);
    apply(
      await translate(
        "de",
        Promise.resolve({
          shell: {},
          errors: async () => ({ default: {} }),
          late: async () => ({ default: {} }),
          late: async () => ({ default: {} }),
          routes: { "/keys": german },
        }),
        app,
      ),
    );
    expect(t("keys.title", "Keys")).toBe("Schlüssel");
    apply(
      await translate(
        "zh-CN",
        Promise.resolve({
          shell: {},
          errors: async () => ({ default: {} }),
          late: async () => ({ default: {} }),
          late: async () => ({ default: {} }),
          routes: { "/keys": chinese },
        }),
        app,
      ),
    );
    expect(t("keys.title", "Keys")).toBe("密钥");
    apply(
      await translate(
        "de",
        Promise.resolve({
          shell: {},
          errors: async () => ({ default: {} }),
          late: async () => ({ default: {} }),
          late: async () => ({ default: {} }),
          routes: { "/keys": german },
        }),
        app,
      ),
    );
    expect(t("keys.title", "Keys")).toBe("Schlüssel");
    expect(german).toHaveBeenCalledOnce();

    await route.options.beforeLoad?.(lane("/keys"));
    expect(original).toHaveBeenCalledOnce();
  });

  it("without a router loads only the shell", async () => {
    const { translate } = await fresh();
    const fetch = vi.fn();
    const loaded = await translate(
      "de",
      Promise.resolve({
        shell: { "shell.home": "Start" },
        errors: async () => ({ default: {} }),
        late: async () => ({ default: {} }),
        routes: { "/keys": fetch },
      }),
      undefined,
    );
    expect(loaded.messages).toEqual({ "shell.home": "Start" });
    expect(fetch).not.toHaveBeenCalled();
  });
});
