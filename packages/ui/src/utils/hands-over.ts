import { followFocus } from "./stand-in.js";

/** A ref for what holds an action that can move: when it leaves the page with the focus in it, the focus goes on to the action's new place. */
export const handsOver = (holder: Element | null) => () => {
  const held = document.activeElement;
  if (held && holder?.contains(held)) followFocus(held, held.closest("body > *"));
};
