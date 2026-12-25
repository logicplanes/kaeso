let moving = false;

/** Puts the focus somewhere on a person's behalf. Its ring shows as ever, but no tooltip opens for it: nobody asked what this is. */
export function moveFocus(to: HTMLElement | null | undefined, options?: FocusOptions): void {
  moving = true;
  to?.focus(options);
  moving = false;
}

/** Whether the focus event being heard comes from `moveFocus`. */
export const focusMoves = () => moving;
