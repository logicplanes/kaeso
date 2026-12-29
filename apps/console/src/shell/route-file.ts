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
let leavesUntil = 0;
// WebKit says so before it cancels anything, and until the next page is there it refuses every question, also whether a file
// is still there.
addEventListener("beforeunload", () => {
  leavesUntil = Date.now() + LEAVES_WITHIN;
  leaving = undefined;
});
const left = () => (leaving ??= new Promise((resolve) => setTimeout(resolve, LEAVES_WITHIN)));

/**
 * Fetches a file, and asks once more when that fails. WebKit also cancels what still loads the moment someone leaves, and
 * that is no failure. It loads a file it cancelled again, but not one whose own imports it cancelled: then a file that is
 * still there says that someone is leaving, and the failure waits. Whoever was leaving and is still here after that, since
 * the link was a download or they came back, gets it with one more try.
 */
export const fetched = <T>(load: () => Promise<T>): Promise<T> =>
  load()
    .catch(load)
    .catch(async (error: Error) => {
      if (error.message === CANCELLED && Date.now() < leavesUntil) {
        await left();
        return load();
      }
      const path = error.message === CANCELLED && /import\(.([^"'`$]+)/.exec(String(load))?.[1];
      if (path && (await isThere(new URL(path, import.meta.url)))) await left();
      throw error;
    });

/**
 * Loads a route's file. The router reloads the console for one that can't be loaded, since after an update the old ones are
 * gone; for one that was only cancelled, the reload would take the place of the page someone is going to.
 */
export const routeFile =
  <T>(load: () => Promise<T>) =>
  (): Promise<T> =>
    fetched(load).catch((error: Error) => {
      // The router reloads once for each message until the tab closes, and WebKit's is always the same. This one names the
      // running build, by its entry: once for every update.
      throw error.message === CANCELLED ? new TypeError(`${CANCELLED} ${import.meta.url}`) : error;
    });

/** The router's function of this name, through `routeFile`. The build gives it to every route in place of the router's. */
export const lazyRouteComponent: typeof routersOwn = (load, name) => routersOwn(routeFile(load), name);
