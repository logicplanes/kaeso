import { useState } from "react";

/** Whether a finger is what points here, asked once. */
export const isTouch = (): boolean => !!globalThis.matchMedia?.("(pointer: coarse)").matches;

const TYPED = "textarea, [contenteditable], input:not([type=checkbox], [type=radio], [type=range], [type=file], [type=button], [type=hidden])";

/** Whether the focus on this field would bring up a keyboard on the screen, over half of what lies there. */
export const bringsKeyboard = (el: Element | null | undefined): boolean => !!el && isTouch() && el.matches(TYPED);

/**
 * For the box a layer opens with: on a touch screen it is inert while its content is put into the page, so a field with
 * `autoFocus` doesn't bring the keyboard up before a person asked to type. `arrived` ends that in the same frame.
 */
export function useNoKeyboardYet(): { inert: boolean; arrived: (el: HTMLElement | null) => void } {
  const [inert] = useState(isTouch);
  return { inert, arrived: arrive };
}
const arrive = (el: HTMLElement | null) => el?.removeAttribute("inert");
