/** Every control on a window's title band is this tall and, for the buttons, this wide: the window's own buttons, each tab, + and the menu. */
export const WINDOW_TAB_CONTROL = 28;
export const WINDOW_TAB_MIN = 140;
export const WINDOW_TAB_MAX = 220;
export const WINDOW_TAB_GAP = 4;

export interface WindowTabsPlan {
  /** The places in the row of the tabs shown, in order; the others are in the menu. */
  shown: number[];
  /** Every shown tab's width, the same for all. */
  width: number;
  /** Whether some tabs are only in the menu. */
  overflow: boolean;
}

const EMPTY: WindowTabsPlan = { shown: [], width: 0, overflow: false };

/**
 * Shares `room` equally among the tabs, each between 140 and 220 wide, with + right after the last one. When they'd be
 * narrower, the tabs that don't fit go into the menu, which takes a button after +, and the one in front always stays in
 * the row. A compact row, in a narrow window, shows only the tab in front.
 */
export function planWindowTabs(count: number, current: number, room: number, compact = false): WindowTabsPlan {
  if (count <= 0 || room <= 0) return EMPTY;
  const at = Math.max(0, Math.min(current, count - 1));
  const button = WINDOW_TAB_CONTROL + WINDOW_TAB_GAP;
  const share = (n: number, menu: boolean) => Math.floor((room - button - (menu ? button : 0) - (n - 1) * WINDOW_TAB_GAP) / n);
  if (compact) {
    const menu = count > 1;
    return { shown: [at], width: Math.max(0, Math.min(WINDOW_TAB_MAX, share(1, menu))), overflow: menu };
  }
  const all = share(count, false);
  if (all >= WINDOW_TAB_MIN) return { shown: Array.from({ length: count }, (_, i) => i), width: Math.min(WINDOW_TAB_MAX, all), overflow: false };
  const fit = Math.min(count, Math.max(1, Math.floor((room - 2 * button + WINDOW_TAB_GAP) / (WINDOW_TAB_MIN + WINDOW_TAB_GAP))));
  const start = Math.max(0, at - fit + 1);
  const shown = Array.from({ length: fit }, (_, i) => start + i);
  return { shown, width: Math.max(0, Math.min(WINDOW_TAB_MAX, share(fit, true))), overflow: true };
}
