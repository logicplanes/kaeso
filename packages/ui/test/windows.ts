/** The function of the page that hears of a window off its place; a test puts it there. */
export const OFF_PLACE = "kaesoWindowOffPlace";

// A string, so that browser tests which compile without the DOM's types can share it.
/**
 * Looks at every dialog, question, step and search a page opens and tells `OFF_PLACE` of one that is more than a pixel off its
 * place: the middle of the window, or on a phone the foot of the screen. Until somebody presses or types in it: from then on
 * its head holds still while it grows.
 */
export const WATCH_WINDOWS = `(() => {
  const WINDOWS = ".dialog-limits[data-open], .palette-room[data-open]";
  const phone = matchMedia("(pointer: coarse) and (max-width: 639px)");
  const inUse = new WeakSet();
  const before = new WeakMap();
  const use = (e) => {
    const el = e.target instanceof Element && e.target.closest(WINDOWS);
    if (el) inUse.add(el);
  };
  for (const kind of ["click", "keydown", "input"]) addEventListener(kind, use, true);
  setInterval(() => {
    for (const el of document.querySelectorAll(WINDOWS)) {
      if (inUse.has(el) || !el.offsetHeight || el.matches("[data-resizing], [data-starting-style], [data-arriving]")) continue;
      const room = el.offsetParent?.getBoundingClientRect() ?? { left: 0, top: 0 };
      const x = room.left + el.offsetLeft + el.offsetWidth / 2 - document.documentElement.clientWidth / 2;
      const under = innerHeight - room.top - el.offsetTop - el.offsetHeight;
      const y = room.top + el.offsetTop + el.offsetHeight / 2 - innerHeight / 2;
      const typing = document.documentElement.style.getPropertyValue("--k-keyboard");
      const off = Math.abs(x) > 1 || (phone.matches ? !typing && Math.abs(under - 8) > 1 : Math.abs(y) > 1);
      const at = off ? [x, phone.matches ? under : y, el.offsetHeight].join() : "";
      // Seen twice at the same place it isn't on its way.
      if (off && before.get(el) === at) {
        inUse.add(el);
        const name = document.getElementById(el.getAttribute("aria-labelledby") ?? "")?.textContent ?? el.getAttribute("aria-label");
        globalThis.${OFF_PLACE}?.("the window “" + name + "” is " + x + "px beside the middle and " + (phone.matches ? under + "px over the foot" : y + "px below the middle") + " of " + innerWidth + " × " + innerHeight);
      }
      before.set(el, at);
    }
  }, 100);
})()`;
