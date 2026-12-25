// What apps for Mac from before the sidebar had a rail bring along, built into them, so no release of the console can change it:
// their stylesheet whole, and the parts of their script that press the sidebar's button and report its state to the window.
/* eslint-disable kaeso/no-color -- the colours are theirs */
export const OLDER_MAC_APP = `
:root[data-shell]:not([data-shell-sidebar="solid"]):has([data-app-frame="screen"]),
:root[data-shell]:not([data-shell-sidebar="solid"]):has([data-app-frame="screen"]) body,
:root[data-shell]:not([data-shell-sidebar="solid"]) [data-app-frame="screen"] {
  background-color: transparent !important;
}

:root[data-shell] {
  --shell-fill-1: rgb(0 0 0 / 0.045);
  --shell-fill-2: rgb(0 0 0 / 0.08);
  --shell-edge: rgb(0 0 0 / 0.09);
  --shell-edge-strong: rgb(0 0 0 / 0.12);
  --shell-raised: #ffffff;
}
:root[data-shell][data-theme="dark"] {
  --shell-fill-1: rgb(255 255 255 / 0.06);
  --shell-fill-2: rgb(255 255 255 / 0.1);
  --shell-edge: rgb(255 255 255 / 0.09);
  --shell-edge-strong: rgb(255 255 255 / 0.13);
  --shell-raised: rgb(255 255 255 / 0.12);
}
@media (prefers-color-scheme: dark) {
  :root[data-shell]:not([data-theme="light"]) {
    --shell-fill-1: rgb(255 255 255 / 0.06);
    --shell-fill-2: rgb(255 255 255 / 0.1);
    --shell-edge: rgb(255 255 255 / 0.09);
    --shell-edge-strong: rgb(255 255 255 / 0.13);
    --shell-raised: rgb(255 255 255 / 0.12);
  }
}

/* The window's title bar is --k-shell-titlebar tall, its buttons on its centre line and the window's own controls up to
   --k-shell-leading; the page's content starts below it. The sidebar's first row, docked or opened over the page in a narrow
   window, starts there; the console's own collapse button gives way to the window's. */
:root[data-shell] .sidebar-motion [data-sidebar-root],
:root[data-shell] [data-nav-sheet] [data-sidebar-root] {
  padding-top: calc(var(--k-shell-titlebar, 52px) - 8px);
}
:root[data-shell] [data-sidebar-collapse] {
  display: none !important;
}
:root[data-shell] [data-sidebar-root] > div:has([data-sidebar-collapse]) {
  padding-right: 12px !important;
  gap: 0 !important;
}

/* Translucent and glass: the sidebar lies on the window's material. Its fills and lines are translucent too, or the line
   over the account would vanish into the material's grey. */
:root[data-shell]:not([data-shell-sidebar="solid"]) .sidebar-motion [data-sidebar-root] {
  background-color: transparent !important;
  box-shadow: none !important;
  --k-fill-1: var(--shell-fill-1);
  --k-fill-2: var(--shell-fill-1);
  --k-fill-3: var(--shell-fill-2);
  --k-line: var(--shell-edge);
  --k-line-strong: var(--shell-edge-strong);
  --k-bg-raised: var(--shell-raised);
}

/* The console's tabs stand on the title band, on the window's material like the sidebar, with fills and lines as translucent. */
/* On the window's material the tab in front stands out as the raised control does on a solid fill: lighter than the band,
   in dark too, where the solid control's own grey would read as a hole in it. */
:root[data-shell]:not([data-shell-sidebar="solid"]) [data-frame-band] {
  --k-fill-1: var(--shell-fill-1);
  --k-fill-2: var(--shell-fill-1);
  --k-fill-3: var(--shell-fill-2);
  --k-line: var(--shell-edge);
  --k-line-strong: var(--shell-edge-strong);
  --k-control-on-fill: var(--shell-raised);
}

/* Every control on the title band is as tall as the window's own buttons whatever the page's zoom: the tabs, + and the menu. */
:root[data-shell] [data-frame-band] [data-window-control] {
  height: var(--k-shell-control, 28px) !important;
}
:root[data-shell] [data-frame-band] button[data-window-control]:not([role="tab"]) {
  width: var(--k-shell-control, 28px) !important;
}

/* The page is a card below the title bar and 8px inside the window's other edges, beside the sidebar, so its header shares the
   line of the sidebar's first row (ChromeLayout). The app sets the card itself, so an install whose console pads the page
   instead looks the same. */
:root[data-shell] [data-app-frame="screen"] > [data-sidebar-follows] {
  padding-top: 0 !important;
}
@media (min-width: 64rem) {
  :root[data-shell] [data-app-frame="screen"] > [data-sidebar-follows] {
    margin: var(--k-shell-titlebar, 52px) 8px 8px 0;
    border-radius: 14px;
    box-shadow:
      0 0 0 0.5px var(--shell-edge),
      0 1px 2px rgb(0 0 0 / 0.04),
      0 6px 20px rgb(0 0 0 / 0.05);
  }
  :root[data-shell] [data-app-frame="screen"]:not(:has(.sidebar-motion:not([data-collapsed]))) > [data-sidebar-follows] {
    margin-left: 8px;
  }
}

/* Glass: the sidebar is a pane floating 8px inside the window, over the window's material like the card. */
:root[data-shell][data-shell-sidebar="glass"] .sidebar-motion [data-sidebar-root] {
  padding-left: 6px;
  padding-right: 6px;
  padding-bottom: 8px;
}

/* With the sidebar collapsed the window's own sidebar button, on the title bar, brings it back. */
:root[data-shell] [data-sidebar-expand] {
  display: none !important;
}

/* Narrow windows show the console's phone bar; the window buttons stand at its start and its actions at its end, and the
   window's sidebar button opens the navigation. */
:root[data-shell] [data-phone-bar] > div {
  margin-top: 0 !important;
  height: var(--k-shell-titlebar, 52px) !important;
  padding-left: var(--k-shell-leading, 194px) !important;
  justify-content: flex-end !important;
}
:root[data-shell] [data-phone-bar] button[aria-haspopup="dialog"] {
  display: none !important;
}

/* Older consoles still put the wordmark first in the phone bar and, outside every organization, in the sidebar's first row. */
:root[data-shell] [data-phone-bar] > div > :is(a, svg),
:root[data-shell] [data-sidebar-root] > :first-child > :is(a, svg) {
  display: none !important;
}

/* A sheet in a narrow window reaches the window buttons, so it opens under the bar; in a wide one it stays clear of them on the right. */
@media (width < 64rem) {
  :root[data-shell] .sheet-motion[data-side="right"],
  :root[data-shell] .sheet-motion[data-side="left"]:not([data-nav-sheet]) {
    top: var(--k-shell-titlebar, 52px) !important;
  }
}

/* A centered dialog as tall as a short window would rise into the title band under the window buttons. */
:root[data-shell] .dialog-limits:not(.dialog-limits-top) {
  max-height: calc(100dvh - 2 * var(--k-shell-titlebar, 52px));
}

/* Sign-in pages: the window already says Kaeso and names the instance in its title bar. */
:root[data-shell] .min-h-dvh > .absolute.top-0.left-0:first-child {
  display: none !important;
}
`;

export interface OlderMacApp {
  /** What "Hide Sidebar" and "Show Sidebar" press. */
  toggleSidebar: () => void;
  /** What the window hears; `collapsed` names the menu's entry and the button. */
  /** Whether something is open that a quiet update would interrupt; those apps wait until nothing is. */
  busyCheck: () => boolean;
  sendFrame: () => { present: boolean; collapsed: boolean; width: number; content: [number, number] | null };
}

export const olderMacApp = new Function(`
const wide = () => window.matchMedia("(min-width: 1024px)").matches;
const toggleSidebar = () => {
  const button = wide()
    ? document.querySelector("[data-sidebar-root] [data-sidebar-collapse]") || document.querySelector("[data-sidebar-expand]")
    : document.querySelector('[data-phone-bar] button[aria-haspopup="dialog"]');
  if (button) button.click();
};
// The visible parts of the sidebar's first row, its picture, name and symbols, from the leftmost to the rightmost.
const edges = (row) => {
  if (!row) return null;
  let left = Infinity;
  let right = -Infinity;
  for (const part of row.querySelectorAll("*")) {
    if (part.firstElementChild) continue;
    const box = part.getBoundingClientRect();
    if (box.width < 4 || box.height < 4) continue;
    left = Math.min(left, box.left);
    right = Math.max(right, box.right);
  }
  return left < right ? [Math.round(left), Math.round(right)] : null;
};
const sendFrame = () => {
  const screen = document.querySelector('[data-app-frame="screen"]');
  const column = screen && screen.querySelector(".sidebar-motion");
  const present = !!screen;
  const collapsed = !!column && column.hasAttribute("data-collapsed");
  const width = column && wide() ? Math.round(column.getBoundingClientRect().width) : 0;
  const content = width && !collapsed ? edges(column.querySelector("[data-sidebar-root] > :first-child")) : null;
  return { present, collapsed, width, content };
};
const busyCheck = () => {
  if (document.querySelector('[role="dialog"], [role="alertdialog"]')) return true;
  const field = document.activeElement;
  if (!field) return false;
  if (field.isContentEditable) return (field.textContent || "").trim() !== "";
  if (field instanceof HTMLTextAreaElement) return field.value !== "";
  const notText = ["button", "checkbox", "color", "file", "hidden", "image", "radio", "range", "reset", "submit"];
  return field instanceof HTMLInputElement && !notText.includes(field.type) && field.value !== "";
};
return { toggleSidebar, sendFrame, busyCheck };
`) as () => OlderMacApp;
