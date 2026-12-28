// Where the list of pages and the page itself stood. The router puts every page into a new document, and what is taken out
// of a document loses the scroll position of everything in it unless the browser can move it whole.

export const SIDEBAR_STORAGE_KEY = "docs-sidebar";
const LIST_PLACES = "kaeso:docs-list";
const READING_PLACES = "kaeso:docs-reading";
const REMEMBERED = 100;

export type ListKind = "beside" | "sheet";

export const groupId = (title: string) => title.toLowerCase();
const groupKey = (id: string) => `kaeso:${SIDEBAR_STORAGE_KEY}:group:${id}`;

export function closedByHand(title: string): boolean {
  try {
    return localStorage.getItem(groupKey(groupId(title))) === "false";
  } catch {
    return false;
  }
}

function stored(key: string): Record<string, number> {
  try {
    return JSON.parse(sessionStorage.getItem(key) ?? "{}") as Record<string, number>;
  } catch {
    return {};
  }
}

const browser = typeof document !== "undefined";
export const listPlaces: Partial<Record<ListKind, number>> = browser ? stored(LIST_PLACES) : {};

export function showCurrent(list: HTMLElement) {
  const row = list.querySelector('[aria-current="page"]');
  if (!row) return;
  const box = list.getBoundingClientRect();
  const own = row.getBoundingClientRect();
  if (own.top < box.top || own.bottom > box.bottom) list.scrollTop += own.top - box.top - (box.height - own.height) / 2;
}

const PANEL = "k-panel";
const reading = browser ? new Map(Object.entries(stored(READING_PLACES))) : new Map<string, number>();
const entry = () => {
  const state = history.state as { sequence?: string; index?: number } | null;
  return state?.sequence === undefined ? undefined : `${state.sequence}:${state.index}`;
};

/** The page starts at its top, and going back leads to where one had been reading: the router only knows the window's own scrolling. */
export function keepReadingPlace() {
  let shown = location.pathname;
  let traversing = false;
  const back = () => {
    const top = reading.get(entry() ?? "");
    const panel = document.getElementById(PANEL);
    if (panel && top !== undefined) panel.scrollTop = top;
  };
  // Every page counts from its first moment: the router uses the number of an entry again once one went back and on elsewhere.
  const remember = () => {
    const key = entry();
    if (key) reading.set(key, document.getElementById(PANEL)?.scrollTop ?? 0);
  };
  if (!reading.has(entry() ?? "")) remember();
  document.addEventListener(
    "scroll",
    (e) => {
      const key = entry();
      // Going back changes the address before the page: until then the panel still belongs to the page one leaves.
      if (!(e.target instanceof HTMLElement) || e.target.id !== PANEL || !key || location.pathname !== shown) return;
      reading.delete(key);
      reading.set(key, e.target.scrollTop);
    },
    { capture: true, passive: true },
  );
  window.addEventListener("popstate", (e) => {
    if (location.pathname !== shown) return;
    // The router tells of a link within the page this way too, without a state.
    if (e.state) back();
    else remember();
  });
  const keep = () => {
    const list = document.querySelector("[data-docs-list]");
    if (list?.clientHeight) listPlaces.beside = list.scrollTop;
    // A page left right after a scroll hasn't heard of it yet.
    if (location.pathname === shown) remember();
    try {
      sessionStorage.setItem(LIST_PLACES, JSON.stringify(listPlaces));
      sessionStorage.setItem(READING_PLACES, JSON.stringify(Object.fromEntries([...reading].slice(-REMEMBERED))));
    } catch {}
  };
  window.addEventListener("pagehide", keep);
  // Pressed before the sidebar's code is there, a row is a plain link: the island would come to life on another page's markup.
  document.addEventListener("astro:before-preparation", (e) => {
    if (!document.querySelector("astro-island[ssr] [data-docs-list]")) return;
    e.preventDefault();
    // Safari doesn't tell a page that it goes when it hadn't loaded whole.
    keep();
  });
  document.addEventListener("astro:before-swap", (e) => (traversing = e.navigationType === "traverse"));
  document.addEventListener("astro:after-swap", () => {
    shown = location.pathname;
    if (traversing) back();
    else remember();
  });
}

// Both run while the page is read in, before it is first painted and long before the sidebar's own code is there.

/** Closes the groups somebody closed and brings the current page into sight. */
export function listPlaceScript(titles: string[]): string {
  const keys = JSON.stringify(titles.map((title) => groupKey(groupId(title)))).replace(/</g, "\\u003c");
  return `(function(K){var l=document.querySelector("[data-docs-list]");if(!l)return;var c=l.querySelector('[aria-current="page"]');try{K.forEach(function(k,i){var g=l.children[i],b=g&&g.querySelector("button[aria-expanded]");if(b&&localStorage.getItem(k)==="false"&&!(c&&g.contains(c))){b.setAttribute("aria-expanded","false");if(b.nextElementSibling)b.nextElementSibling.hidden=true}});l.scrollTop=JSON.parse(sessionStorage.getItem("${LIST_PLACES}")||"{}").beside||0}catch(e){}if(!c)return;var x=l.getBoundingClientRect(),r=c.getBoundingClientRect();if(r.top<x.top||r.bottom>x.bottom)l.scrollTop+=r.top-x.top-(x.height-r.height)/2})(${keys});`;
}

/** Leads a page that is loaded anew, or come back to from another site, to where one had been reading. */
export const readingPlaceScript = `(function(){try{var s=history.state,t=s&&JSON.parse(sessionStorage.getItem("${READING_PLACES}")||"{}")[s.sequence+":"+s.index];if(t)document.getElementById("${PANEL}").scrollTop=t}catch(e){}})();`;
