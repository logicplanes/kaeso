import { moveFocus } from "./move-focus.js";

let watching = 0;
let sent: Element | null = null;

const forget = () => void (sent = null);
const onClick = (e: Event) => void (sent = e.target instanceof Element ? e.target.closest("button:not([role], [aria-haspopup])") : null);
const onKeyDown = (e: KeyboardEvent) => void (sent = e.key === "Enter" && e.target instanceof HTMLInputElement && !e.target.role ? e.target : null);

const LISTENERS = { click: onClick, keydown: onKeyDown, pointerdown: forget, focusin: forget } as const;

/** Keeps what a form was sent with, a button or Enter in a field, until the person does anything else. */
export function watchPresses(): () => void {
  const doc = document;
  if (watching++ === 0) for (const [type, on] of Object.entries(LISTENERS)) doc.addEventListener(type, on as EventListener, true);
  return () => {
    if (--watching > 0) return;
    forget();
    for (const [type, on] of Object.entries(LISTENERS)) doc.removeEventListener(type, on as EventListener, true);
  };
}

const CHOSEN = "[role=radio][aria-checked=true]";
const FOCUSABLE = "input:not([type=hidden], [aria-hidden=true]), button, textarea, [tabindex='0']";

/** Takes the focus to a field that was just refused, when the refusal answers a form that was sent; whoever went on typing is left alone. The first wrong field gets it. */
export function focusRefused(field: HTMLElement, controlId: string): void {
  if (!sent || !field.closest("form, [role=dialog], [role=alertdialog]")?.contains(sent)) return;
  forget();
  if (field.contains(document.activeElement)) return;
  moveFocus(document.getElementById(controlId), { preventScroll: true });
  if (!field.contains(document.activeElement))
    moveFocus(field.querySelector<HTMLElement>(CHOSEN) ?? field.querySelector<HTMLElement>(FOCUSABLE), { preventScroll: true });
  field.scrollIntoView?.({ block: "nearest" });
}
