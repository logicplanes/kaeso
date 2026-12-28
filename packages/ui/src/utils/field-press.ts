import type { MouseEvent } from "react";

/** A press on what stands around an input, its icon and its unit too, goes to the input, with the cursor at the end it was beside. */
export function focusInputOnPress(e: MouseEvent<HTMLElement>) {
  const own = (e.target as Element).closest("input, button, a");
  if (e.button !== 0 || (own && own !== e.currentTarget && e.currentTarget.contains(own))) return;
  const input = e.currentTarget.querySelector<HTMLInputElement>("input:not([type=hidden])");
  if (!input || input.disabled) return;
  e.preventDefault();
  // An email or a number field has no cursor to set.
  if (input.selectionStart !== null) {
    const { left, right } = input.getBoundingClientRect();
    if (e.clientX < left) input.setSelectionRange(0, 0);
    else if (e.clientX > right) input.setSelectionRange(input.value.length, input.value.length);
  }
  input.focus();
}
