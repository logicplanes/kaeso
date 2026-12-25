import { lazyRouteComponent as routersOwn } from "@tanstack/react-router";

const CANCELLED = "Importing a module script failed.";
const LEAVES_WITHIN = 5_000;

// Asked past the browser's cache, which can still hold a file the server no longer has. Another server than Kaeso's may
// answer with the console's page instead of 404.
const isThere = (address: URL) =>
  fetch(address, { method: "HEAD", cache: "no-store", signal: AbortSignal.timeout(LEAVES_WITHIN) }).then(
    (answer) => answer.ok && !!answer.headers.get("content-type")?.includes("javascript"),
    () => false,
  );

// One wait for every file: whoever hasn't left by its end stays.
let leaving: Promise<void> | undefined;
const left = () => (leaving ??= new Promise((resolve) => setTimeout(resolve, LEAVES_WITHIN)));

/**
 * Loads a route's file, and asks once more when that fails. The router reloads the console for a file that can't be loaded,
 * since after an update the old ones are gone. But WebKit also cancels what still loads the moment someone leaves, and the
 * reload would take the place of the page they are going to. It loads a file it cancelled again, but not one whose own
 * imports it cancelled: then a file that is still there says that someone is leaving, and the reload waits.
 */
export const routeFile =
  <T>(load: () => Promise<T>) =>
  (): Promise<T> =>
    load()
      .catch(load)
      .catch(async (error: Error) => {
        const path = error.message === CANCELLED && /import\(.([^"'`$]+)/.exec(String(load))?.[1];
        if (!path) throw error;
        if (await isThere(new URL(path, import.meta.url))) await left();
        // The router reloads once for each message until the tab closes, and WebKit's is always the same. This one names the
        // running build, by its entry: once for every update.
        throw new TypeError(`${CANCELLED} ${import.meta.url}`);
      });

/** The router's function of this name, through `routeFile`. The build gives it to every route in place of the router's. */
export const lazyRouteComponent: typeof routersOwn = (load, name) => routersOwn(routeFile(load), name);
