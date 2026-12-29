/** The pointer, which a recording of a page leaves out. */
export function showPointer() {
  const show = () => {
    const pointer = document.createElement("div");
    pointer.innerHTML =
      '<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path d="M4 3v15.5l4.2-4 3 6.6 2.8-1.2-3-6.5H17z" fill="#111" stroke="#fff" stroke-width="1.6" stroke-linejoin="round"/></svg>';
    Object.assign(pointer.style, { position: "fixed", left: "0", top: "0", zIndex: "2147483647", pointerEvents: "none", transform: "translate(-40px, -40px)" });
    document.documentElement.append(pointer);
    addEventListener("mousemove", (e) => (pointer.style.transform = `translate(${e.clientX - 4}px, ${e.clientY - 3}px)`), true);
    // A caret blinks by the clock, so in slowed frames it would flicker.
    document.documentElement.style.caretColor = "transparent";
  };
  if (document.readyState === "loading") addEventListener("DOMContentLoaded", show);
  else show();
}

/** Timers of the page, such as a hint's, run as much slower as the page is recorded at the time. */
export function slowTimers() {
  const real = globalThis.setTimeout;
  globalThis.setTimeout = (fn, ms = 0, ...args) => real(fn, ms * (globalThis.demoSlowness ?? 1), ...args);
  // With its transitions the browser also slows the time it hands to a frame, but not the clock a page compares it to.
  const frame = globalThis.requestAnimationFrame.bind(globalThis);
  globalThis.requestAnimationFrame = (fn) => frame(() => fn(performance.now()));
}

/** The words of those elements that can be seen without scrolling. */
export const inWindow = (all) => all.filter((element) => element.getBoundingClientRect().top < innerHeight).map((element) => element.textContent);

/** A terminal beneath the table's first rows, in the console's own colours. It ends a row, so none is cut in two. */
export function openTerminal({ lines, room }) {
  const rows = [...document.querySelectorAll("[role=row]")].slice(1).map((row) => row.getBoundingClientRect());
  const bottom = innerHeight - 9;
  const top = rows.map((row) => row.top).findLast((edge) => edge <= bottom - (lines * 24 + 26 + 2 * room));
  const style = document.createElement("style");
  style.textContent = `
    #demo-terminal { position: fixed; left: ${rows[0].left}px; top: ${top + 1}px; width: ${rows[0].width}px; height: ${bottom - top - 1}px; z-index: 2147483646;
      box-sizing: border-box; padding: ${room}px 0; background: var(--k-bg-panel); }
    #demo-terminal pre { box-sizing: border-box; height: 100%; margin: 0; padding: 12px 16px; border: 1px solid var(--k-line); border-radius: var(--k-radius-panel);
      background: var(--k-fill-1); color: var(--k-text); font: 15px/24px var(--k-font-mono); font-variant-ligatures: none; white-space: pre-wrap; }
    #demo-terminal .prompt { color: var(--k-text-secondary); }
    #demo-terminal .address { color: var(--k-info-text); }`;
  const terminal = document.createElement("div");
  terminal.id = "demo-terminal";
  terminal.append(document.createElement("pre"));
  document.documentElement.append(style, terminal);
}

export function writeTerminal(words) {
  const pre = document.querySelector("#demo-terminal pre");
  for (const [text, kind = ""] of words) pre.append(Object.assign(document.createElement("span"), { textContent: text, className: kind }));
}
