import { bringsKeyboard } from "../../utils/keyboard-field.js";
import { moveFocus } from "../../utils/move-focus.js";
import { KAESO_BUTTON_VARIANTS } from "../button/button.js";

const DIALOG_FIELD =
  'input:not([type=hidden]):not([tabindex="-1"]):not([aria-hidden="true"]), textarea, select, [role=combobox]:not([tabindex="-1"]), [role=radio][tabindex="0"], [role=checkbox]:not([tabindex="-1"]), [role=switch]:not([tabindex="-1"]), [role=listbox]:not([tabindex="-1"]), [role=grid] [data-index][tabindex="0"], button[data-picker]';
const FOCUSABLE = 'a[href], button, input:not([type=hidden]), select, textarea, [tabindex]:not([tabindex="-1"])';

const usable = (el: HTMLElement) => !el.closest("[hidden], [inert]") && !el.matches(":disabled, [aria-disabled=true]");
const firstUsable = (scope: ParentNode, selector: string) => [...scope.querySelectorAll<HTMLElement>(selector)].find(usable) ?? null;

/** The dialog as a whole, which takes the focus where no control should have it. */
const whole = (frame: HTMLElement) => frame.closest<HTMLElement>("[data-phone-layer]");

/** What a person came for in `scope`: its first field, else the first thing that can be pressed. */
export const firstControl = (scope: ParentNode) => firstUsable(scope, "[data-autofocus]") ?? firstUsable(scope, DIALOG_FIELD) ?? firstUsable(scope, FOCUSABLE);

export function initialDialogControl(frame: HTMLElement, scope?: HTMLElement | undefined): HTMLElement | null {
  const content = scope ?? frame.querySelector<HTMLElement>("[data-dialog-body]");
  // A text to read has it itself: the keys scroll it, and Enter presses nothing.
  if (content?.matches("[data-autofocus]")) return content;
  const toolbar = frame.querySelector<HTMLElement>("[data-dialog-toolbar]");
  const footer = frame.querySelector<HTMLElement>("[data-dialog-footer]");
  const actions = footer ? [...footer.querySelectorAll<HTMLElement>("button, a[href]")].filter(usable) : [];
  const { primary, danger, "danger-secondary": dangerSecondary } = KAESO_BUTTON_VARIANTS.variant;
  const safe = actions.filter((a) => !a.classList.contains(danger.classes) && !a.classList.contains(dangerSecondary.classes));
  const first =
    (toolbar && firstUsable(toolbar, "[data-autofocus]")) ??
    (content && (firstUsable(content, "[data-autofocus]") ?? firstUsable(content, DIALOG_FIELD))) ??
    (toolbar && firstUsable(toolbar, DIALOG_FIELD)) ??
    safe.find((a) => a.classList.contains(primary.classes)) ??
    // Answers of one weight behind a link to read more: a ring round the link is no help, and one round an answer picks it.
    (safe.length > 1 && safe[0]?.matches("a[href]") ? whole(frame) : safe[0]) ??
    (content && firstUsable(content, FOCUSABLE)) ??
    // Nothing to answer: the dialog itself takes the focus then, since a ring round the way out would ask to leave.
    [...frame.querySelectorAll<HTMLElement>(FOCUSABLE)].find((el) => usable(el) && !el.closest("[data-dialog-close]")) ??
    null;
  // A keyboard on the screen comes when a person asks for it: until then the dialog itself has the focus.
  return bringsKeyboard(first) ? whole(frame) : first;
}

export function focusDialogSection(section: HTMLElement | null | undefined, previous?: HTMLElement | null | undefined) {
  const frame = section?.closest<HTMLElement>("[data-dialog-frame]");
  if (!section || !frame || frame.closest("[data-closed]")) return;
  const back = previous?.isConnected && frame.contains(previous) && usable(previous) && !bringsKeyboard(previous) ? previous : null;
  moveFocus(back ?? initialDialogControl(frame, section) ?? whole(frame), { preventScroll: true });
}
