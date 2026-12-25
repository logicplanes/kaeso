import type { AnyRoute, AnyRouter } from "@tanstack/react-router";
import { locale, t, type Loaded, type Locale } from "./index";
import { LocaleProvider, loadUiMessages } from "./library";

export type Catalog = typeof import("virtual:kaeso-catalog/de");

interface Language {
  catalog: Catalog;
  messages: Record<string, string>;
  routes: Map<string, Promise<void>>;
  errors: Promise<boolean> | undefined;
}

const languages = new Map<Locale, Language>();
// Once an error needed its texts, a change of language brings them along.
let errorsUsed = false;
const following = new WeakSet<AnyRoute>();

// A route's texts merge into its language's messages, which `t` reads once that language is applied. A catalog that
// can't be fetched leaves the route in English, and the next visit asks again.
function routeTexts(of: Locale, id: string): Promise<void> | undefined {
  const language = languages.get(of);
  const fetch = language?.catalog.routes[id];
  if (!language || !fetch) return undefined;
  let loading = language.routes.get(id);
  if (!loading) {
    loading = fetch().then(
      (texts) => void Object.assign(language.messages, texts.default),
      () => void language.routes.delete(id),
    );
    language.routes.set(id, loading);
  }
  return loading;
}

// Merged into its language's messages as a route's texts are; whether they are in.
function errorsOf(language: Language): Promise<boolean> {
  language.errors ??= language.catalog.errors().then(
    (texts) => {
      Object.assign(language.messages, texts.default);
      return true;
    },
    () => {
      language.errors = undefined;
      return false;
    },
  );
  return language.errors;
}

/** Loads the texts of the gateway's errors, which only an error needs, in the console's language; whether they are in. */
export async function errorTexts(): Promise<boolean> {
  errorsUsed = true;
  const language = languages.get(locale());
  return language ? errorsOf(language) : false;
}

/** A gateway message in the console's language, or as the gateway wrote it when the translations can't load. */
export async function gatewayMessage(message: string): Promise<string> {
  // Everyone who opens the console signed out gets this one, which is no reason to load the others.
  if (message === "Sign in first.") return t("errors.signInFirst", "Sign in first.");
  try {
    const { loadGatewayErrors } = await import("~/api/gateway-rules");
    return (await loadGatewayErrors()).rules.translateMessage(message);
  } catch {
    return message;
  }
}

type BeforeLoad = (context: { matches: readonly { routeId: string }[] }) => unknown;

// Every route waits for its texts before its own beforeLoad, so nothing it draws, its pending and error views included,
// is drawn in English first; the first route of a change of page also starts the texts of all the routes it reaches.
function follow(router: AnyRouter): void {
  for (const route of Object.values(router.routesById as Record<string, AnyRoute>)) {
    if (following.has(route)) continue;
    following.add(route);
    const before = route.options.beforeLoad as BeforeLoad | undefined;
    const beforeLoad: BeforeLoad = (context) => {
      const current = locale();
      for (const match of context.matches) void routeTexts(current, match.routeId);
      const own = routeTexts(current, route.id);
      return own ? own.then(() => before?.(context)) : before?.(context);
    };
    route.options.beforeLoad = beforeLoad;
  }
}

async function withRoutes(next: Locale, catalog: Catalog, router: AnyRouter | undefined): Promise<Record<string, string>> {
  let language = languages.get(next);
  if (!language) {
    language = { catalog, messages: { ...catalog.shell }, routes: new Map(), errors: undefined };
    languages.set(next, language);
  }
  const texts: (Promise<unknown> | undefined)[] = errorsUsed ? [errorsOf(language)] : [];
  if (router) {
    follow(router);
    const [reached] = router.getMatchedRoutes(router.latestLocation.pathname);
    texts.push(...reached.map((route) => routeTexts(next, route.id)));
  }
  await Promise.all(texts);
  return language.messages;
}

// The library's texts load beside the console's: neither waits for the other.
export async function translate(next: Locale, own: Promise<Catalog | undefined>, router: AnyRouter | undefined): Promise<Loaded> {
  const [messages, ui] = await Promise.all([
    own.then((catalog) => {
      if (!catalog) throw new Error(`the ${next} catalog couldn't be fetched`);
      return withRoutes(next, catalog, router);
    }),
    loadUiMessages(next),
  ]);
  return { locale: next, messages, ui, provider: LocaleProvider };
}
