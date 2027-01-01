import type { AnyRoute, AnyRouter } from "@tanstack/react-router";
import { locale, missing, showAgain, t, twice, type Loaded, type Locale } from "./index";
import { lateWindows } from "./late";
import { LocaleProvider, loadUiMessages } from "./library";

export type Catalog = typeof import("virtual:kaeso-catalog/de");

interface Language {
  catalog: Catalog;
  messages: Record<string, string>;
  routes: Map<string, Promise<boolean>>;
  errors: Promise<boolean> | undefined;
  late: Promise<boolean> | undefined;
}

const languages = new Map<Locale, Language>();
// Once an error needed its texts, a change of language brings them along.
let errorsUsed = false;
const following = new WeakSet<AnyRoute>();
const followed = new WeakSet<AnyRouter>();

// A route's texts merge into its language's messages, which `t` reads once that language is applied; whether they are in.
// After a catalog that can't be fetched, the next visit asks again.
function routeTexts(of: Locale, id: string): Promise<boolean> | undefined {
  const language = languages.get(of);
  const fetch = language?.catalog.routes[id];
  if (!language || !fetch) return undefined;
  let loading = language.routes.get(id);
  if (!loading) {
    loading = twice(fetch).then(
      (texts) => !!Object.assign(language.messages, texts.default),
      () => !language.routes.delete(id),
    );
    language.routes.set(id, loading);
  }
  return loading;
}

// Merged into its language's messages as a route's texts are; whether they are in.
function partOf(language: Language, part: "errors" | "late"): Promise<boolean> {
  language[part] ??= twice(language.catalog[part]).then(
    (texts) => {
      Object.assign(language.messages, texts.default);
      return true;
    },
    () => {
      language[part] = undefined;
      return false;
    },
  );
  return language[part];
}

async function partTexts(part: "errors" | "late"): Promise<boolean> {
  const language = languages.get(locale());
  return language ? partOf(language, part) : false;
}

/** Loads the texts of the gateway's errors, which only an error needs, in the console's language; whether they are in. */
export const errorTexts = (): Promise<boolean> => {
  errorsUsed = true;
  return partTexts("errors");
};

/** Loads the texts of the frame's windows that open late, in the console's language; whether they are in. */
export const lateTexts = (): Promise<boolean> => partTexts("late");

/** A gateway message in the console's language, or as the gateway wrote it when the translations can't load. */
export async function gatewayMessage(message: string, type?: string): Promise<string> {
  // Everyone who opens the console signed out gets this one, which is no reason to load the others.
  if ((!type || type === "authentication") && message === "Sign in first.") return t("errors.signInFirst", "Sign in first.");
  try {
    const { loadGatewayErrors } = await import("~/api/gateway-rules");
    const { rules, language } = await loadGatewayErrors();
    return rules.translateMessage(message, language ? type : undefined);
  } catch {
    return message;
  }
}

type BeforeLoad = (context: { matches: readonly { routeId: string }[]; preload?: boolean }) => unknown;

// The page whose texts couldn't be loaded last, so it isn't tried again as long as it shows.
let tried: string | undefined;

// Every route waits for its texts before its own beforeLoad, so nothing it draws, its pending and error views included,
// is drawn in English first; the first route of a change of page also starts the texts of all the routes it reaches.
// Without them the whole console turns English, and asks for the language again once another page has taken this one's place.
function follow(router: AnyRouter): void {
  if (!followed.has(router)) {
    followed.add(router);
    router.subscribe("onResolved", ({ toLocation }) => {
      if (!missing() || toLocation.pathname === tried) return;
      tried = toLocation.pathname;
      void showAgain();
    });
  }
  for (const route of Object.values(router.routesById as Record<string, AnyRoute>)) {
    if (following.has(route)) continue;
    following.add(route);
    const before = route.options.beforeLoad as BeforeLoad | undefined;
    const beforeLoad: BeforeLoad = (context) => {
      const { matches, preload } = context;
      const go = () => before?.(context);
      const current = locale();
      for (const match of matches) void routeTexts(current, match.routeId);
      const own = routeTexts(current, route.id);
      if (!own) return go();
      return own
        .then((loaded) => {
          if (loaded || preload) return undefined;
          tried = router.latestLocation.pathname;
          return showAgain("en");
        })
        .then(go);
    };
    route.options.beforeLoad = beforeLoad;
  }
}

// The routes on their way and, until those are there, the ones that still show.
const reached = (router: AnyRouter): string[] => [
  ...new Set([...router.getMatchedRoutes(router.latestLocation.pathname)[0].map((route) => route.id), ...router.state.matches.map((match) => match.routeId)]),
];

// Someone may open another page while the texts load, and its route went by while the console was still in the language
// before, so this ends only once the texts of the routes of that moment are in.
async function pageTexts(next: Locale, router: AnyRouter | undefined): Promise<void> {
  if (!router) return;
  let asked = "";
  for (let ids = reached(router); ids.join() !== asked; ids = reached(router)) {
    asked = ids.join();
    if ((await Promise.all(ids.map((id) => routeTexts(next, id)))).includes(false)) throw new Error(`the ${next} texts of ${asked} couldn't be fetched`);
  }
}

async function withRoutes(next: Locale, catalog: Catalog, router: AnyRouter | undefined): Promise<Record<string, string>> {
  let language = languages.get(next);
  if (!language) {
    language = { catalog, messages: { ...catalog.shell }, routes: new Map(), errors: undefined, late: undefined };
    languages.set(next, language);
  }
  await Promise.all([errorsUsed && partOf(language, "errors"), lateWindows.opened && partOf(language, "late"), pageTexts(next, router)]);
  return language.messages;
}

// The library's texts load beside the console's: neither waits for the other.
export async function translate(next: Locale, own: Promise<Catalog | undefined>, router: AnyRouter | undefined): Promise<Loaded> {
  if (router) follow(router);
  const [messages, ui] = await Promise.all([
    own.then((catalog) => {
      if (!catalog) throw new Error(`the ${next} catalog couldn't be fetched`);
      return withRoutes(next, catalog, router);
    }),
    twice(() => loadUiMessages(next)),
  ]);
  await pageTexts(next, router);
  return { locale: next, messages, ui, provider: LocaleProvider };
}
