import { afterEach, describe, expect, it, vi } from "vitest";
import type { AnyRouter } from "@tanstack/react-router";
import type { Catalog } from "./translated";

vi.mock("./library", () => ({ LocaleProvider: () => null, loadUiMessages: async (locale: string) => ({ "dialog.close": `close in ${locale}` }) }));

type BeforeLoad = (context: { matches: { routeId: string }[] }) => unknown;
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

function router(routes: FakeRoute[], at: FakeRoute[] = routes): AnyRouter {
  return {
    routesById: Object.fromEntries(routes.map((r) => [r.id, r])),
    latestLocation: { pathname: "/somewhere" },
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
    const catalog: Catalog = { shell: { "shell.home": "Start" }, errors: async () => ({ default: {} }), routes: { "/logs": logs.fetch } };
    let done = false;
    const loading = translate("de", Promise.resolve(catalog), () => [
      router([
        { id: "__root__", options: {} },
        { id: "/logs", options: {} },
      ]),
    ]).then((l) => {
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
    const catalog: Catalog = { shell: {}, errors: async () => ({ default: {} }), routes: { "/keys": keys.fetch, "/settings": settings.fetch } };
    apply(await translate("de", Promise.resolve(catalog), () => [router([root, keysRoute, settingsRoute], [root])]));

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
      await translate("de", Promise.resolve({ shell: {}, errors: async () => ({ default: {} }), routes: { "/keys": fetch } }), () => [router([route], [])]),
    );
    apply({ locale: "en", messages: {}, ui: {}, provider: undefined });

    expect(route.options.beforeLoad?.(lane("/keys"))).toBe("context");
    expect(fetch).not.toHaveBeenCalled();
  });

  it("keeps a route in English when its texts can't be fetched, and asks again on the next visit", async () => {
    const { translate, apply, t } = await fresh();
    const fetch = vi
      .fn<() => Promise<{ default: Record<string, string> }>>()
      .mockRejectedValueOnce(new Error("The chunk couldn't be fetched."))
      .mockResolvedValueOnce({ default: { "keys.title": "Schlüssel" } });
    const route: FakeRoute = { id: "/keys", options: {} };
    apply(
      await translate("de", Promise.resolve({ shell: {}, errors: async () => ({ default: {} }), routes: { "/keys": fetch } }), () => [router([route], [])]),
    );

    await route.options.beforeLoad?.(lane("/keys"));
    expect(t("keys.title", "Keys")).toBe("Keys");
    await route.options.beforeLoad?.(lane("/keys"));
    expect(t("keys.title", "Keys")).toBe("Schlüssel");
    expect(fetch).toHaveBeenCalledTimes(2);
  });

  it("loads a route's texts again in the language someone switches to, and wraps each route once", async () => {
    const { translate, apply, t } = await fresh();
    const original = vi.fn(() => undefined);
    const route: FakeRoute = { id: "/keys", options: { beforeLoad: original } };
    const german = vi.fn(async () => ({ default: { "keys.title": "Schlüssel" } }));
    const chinese = vi.fn(async () => ({ default: { "keys.title": "密钥" } }));
    const app = router([route]);
    apply(await translate("de", Promise.resolve({ shell: {}, errors: async () => ({ default: {} }), routes: { "/keys": german } }), () => [app]));
    expect(t("keys.title", "Keys")).toBe("Schlüssel");
    apply(await translate("zh-CN", Promise.resolve({ shell: {}, errors: async () => ({ default: {} }), routes: { "/keys": chinese } }), () => [app]));
    expect(t("keys.title", "Keys")).toBe("密钥");
    apply(await translate("de", Promise.resolve({ shell: {}, errors: async () => ({ default: {} }), routes: { "/keys": german } }), () => [app]));
    expect(t("keys.title", "Keys")).toBe("Schlüssel");
    expect(german).toHaveBeenCalledOnce();

    await route.options.beforeLoad?.(lane("/keys"));
    expect(original).toHaveBeenCalledOnce();
  });

  it("waits for the texts of every page a window's tabs show, in front or hidden", async () => {
    const { translate } = await fresh();
    const keys = gated({ "keys.title": "Schlüssel" });
    const limits = gated({ "limits.title": "Limits" });
    const root: FakeRoute = { id: "__root__", options: {} };
    const keysRoute: FakeRoute = { id: "/keys", options: {} };
    const limitsRoute: FakeRoute = { id: "/limits", options: {} };
    const all = [root, keysRoute, limitsRoute];
    let done = false;
    const loading = translate(
      "de",
      Promise.resolve({ shell: {}, errors: async () => ({ default: {} }), routes: { "/keys": keys.fetch, "/limits": limits.fetch } }),
      () => [router(all, [root, keysRoute]), router(all, [root, limitsRoute])],
    ).then((l) => {
      done = true;
      return l;
    });
    await vi.waitFor(() => expect(limits.fetch).toHaveBeenCalledOnce());
    keys.open();
    await Promise.resolve();
    expect(done).toBe(false);
    limits.open();
    expect((await loading).messages).toEqual({ "keys.title": "Schlüssel", "limits.title": "Limits" });
    expect(keys.fetch).toHaveBeenCalledOnce();
  });

  it("with no page on screen loads only the shell", async () => {
    const { translate } = await fresh();
    const fetch = vi.fn();
    const loaded = await translate(
      "de",
      Promise.resolve({ shell: { "shell.home": "Start" }, errors: async () => ({ default: {} }), routes: { "/keys": fetch } }),
      () => [],
    );
    expect(loaded.messages).toEqual({ "shell.home": "Start" });
    expect(fetch).not.toHaveBeenCalled();
  });
});
