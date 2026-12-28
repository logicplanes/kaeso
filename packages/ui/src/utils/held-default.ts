/** React copies a controlled text area's value into its `defaultValue` with every key, and the browser then breaks the whole
    text into lines anew: seconds a key for a thousand lines. The default only matters when a form is reset, so it is held
    until then. Returns the way back. */
export function holdDefault(el: HTMLTextAreaElement, onReset: () => void): () => void {
  const own = Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "defaultValue");
  let held: string | undefined;
  const write = () => {
    if (held !== undefined) own?.set?.call(el, held);
    held = undefined;
  };
  Object.defineProperty(el, "defaultValue", {
    configurable: true,
    get: () => held ?? own?.get?.call(el),
    set: (text: string) => {
      held = text;
    },
  });
  const reset = (e: Event) => {
    if (e.target !== el.form) return;
    write();
    onReset();
  };
  document.addEventListener("reset", reset, true);
  return () => {
    document.removeEventListener("reset", reset, true);
    write();
    Reflect.deleteProperty(el, "defaultValue");
  };
}
