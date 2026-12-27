// Where the list of pages and the page itself stood, for as long as the tab is open.

export const LIST_KEY = "kaeso-docs:list";
export const READING_KEY = "kaeso-docs:reading";
const REMEMBERED = 100;

function stored(key: string): Map<string, number> {
  try {
    return new Map(Object.entries(JSON.parse(sessionStorage.getItem(key) ?? "{}") as Record<string, number>));
  } catch {
    return new Map();
  }
}

/** The list beside the page and the one in the phone's sheet, each by its name. */
export const listPlaces = stored(LIST_KEY);
/** How far a page was read, by its entry in the browser's history. */
export const readingPlaces = stored(READING_KEY);

/** Lets every entry of the history be found again, and leaves the way back to it to `useReadingPlace`. */
export function keepEntries(): void {
  // Going back, the browser would lead to the heading of an address that names one.
  history.scrollRestoration = "manual";
  // A link within the page makes an entry without a name, and the router then gives it another one each time it is asked.
  const name = () => {
    if (history.state !== null) return;
    const key = Math.random().toString(36).slice(2);
    // Not the router's own replaceState, which would load the page again for it.
    History.prototype.replaceState.call(history, { key, __TSR_key: key }, "");
  };
  window.addEventListener("popstate", name);
}

export function savePlaces(): void {
  const keep = (key: string, places: Map<string, number>) => sessionStorage.setItem(key, JSON.stringify(Object.fromEntries([...places].slice(-REMEMBERED))));
  try {
    keep(LIST_KEY, listPlaces);
    keep(READING_KEY, readingPlaces);
  } catch {
    return;
  }
}

export function showCurrent(list: HTMLElement): void {
  const row = list.querySelector('[aria-current="page"]');
  if (!row) return;
  const box = list.getBoundingClientRect();
  const own = row.getBoundingClientRect();
  if (own.top < box.top || own.bottom > box.bottom) list.scrollTop += own.top - box.top - (box.height - own.height) / 2;
}

// Runs as a head script, so it can use nothing from outside its own body: the page arrives rendered, and its list and its
// text stand where they belong in the first frame that has them, long before React takes over.
export function placeRendered(win: Window, listKey: string, readingKey: string): void {
  const { document } = win;
  const place = (key: string, name: string | undefined) => {
    try {
      return (JSON.parse(win.sessionStorage.getItem(key) ?? "{}") as Record<string, number>)[name ?? ""] ?? 0;
    } catch {
      return 0;
    }
  };
  let listed = false;
  const look = () => {
    const list = document.querySelector("[data-docs-list]");
    if (!listed && list?.nextElementSibling) {
      listed = true;
      list.scrollTop = place(listKey, "beside");
      const row = list.querySelector('[aria-current="page"]')?.getBoundingClientRect();
      const box = list.getBoundingClientRect();
      if (row && (row.top < box.top || row.bottom > box.bottom)) list.scrollTop += row.top - box.top - (box.height - row.height) / 2;
    }
    if (document.readyState === "loading") {
      win.requestAnimationFrame(look);
      return;
    }
    const state = win.history.state as { __TSR_key?: string } | null;
    const read = place(readingKey, state?.__TSR_key);
    const page = document.querySelector("[data-frame-body]");
    if (read && page) page.scrollTop = read;
  };
  win.requestAnimationFrame(look);
}

export const placesScript = `(${placeRendered.toString()})(window,${JSON.stringify(LIST_KEY)},${JSON.stringify(READING_KEY)});`;
