/** Holds a layer at the place it comes from until it has been drawn there once, and lets it go then. Safari draws one only once it
    can be seen: that used to happen while it moved already, and most of the way was over before the second frame. What is
    there at once, as after a key, isn't held. */
export function arriveDrawn(el: HTMLElement): (() => void) | undefined {
  if (!el.matches("[data-starting-style]:not([data-instant])") || !document.documentElement.hasAttribute("data-k-pointer")) return undefined;
  const go = () => el.removeAttribute("data-arriving");
  el.setAttribute("data-arriving", "");
  let frame = requestAnimationFrame(() => {
    frame = requestAnimationFrame(go);
  });
  return () => {
    cancelAnimationFrame(frame);
    go();
  };
}
