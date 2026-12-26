/**
 * Runs in the page: text, icons and pictures that stand in the space around a mark that stands alone. Its owner wants that space
 * free, and where the file holds it, the picture reaches past its tile, so whatever stands beside the tile has to leave the room.
 * What a scroller or an ellipsis cuts away doesn't count, nor what lies in another layer, such as a header the page scrolls under.
 */
export const CLEAR_SPACE = `(() => {
  const seen = (el) => el.checkVisibility({ visibilityProperty: true, opacityProperty: true }) && !el.closest("[inert]");
  const layer = (el) => {
    for (let a = el; a && a !== document.body; a = a.parentElement) {
      const s = getComputedStyle(a);
      if (s.position === "fixed" || s.position === "sticky" || s.zIndex !== "auto") return a;
    }
    return null;
  };
  const cut = (el, r) => {
    let { left, top, right, bottom } = r;
    for (let a = el; a && a !== document.body; a = a.parentElement) {
      const s = getComputedStyle(a);
      if (s.overflowX === "visible" && s.overflowY === "visible" && s.clipPath === "none") continue;
      const b = a.getBoundingClientRect();
      if (s.clipPath !== "none" && b.width <= 1) return null;
      left = Math.max(left, b.left); right = Math.min(right, b.right); top = Math.max(top, b.top); bottom = Math.min(bottom, b.bottom);
    }
    return right - left > 1 && bottom - top > 1 ? { left, top, right, bottom } : null;
  };
  const marks = [...document.querySelectorAll("img")].filter((img) => seen(img) && getComputedStyle(img.parentElement).contain.includes("layout"));
  if (marks.length === 0) return [];
  const others = [];
  const add = (el, what, r) => {
    const box = cut(el, r);
    if (box) others.push({ el, what, ...box });
  };
  const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  for (let n = walk.nextNode(); n; n = walk.nextNode()) {
    const words = n.textContent.trim().replace(/\\s+/g, " ").slice(0, 40);
    if (!words || !seen(n.parentElement) || n.parentElement.closest("svg, script, style")) continue;
    const range = document.createRange();
    range.selectNodeContents(n);
    for (const r of range.getClientRects()) add(n.parentElement, '"' + words + '"', r);
  }
  for (const el of document.querySelectorAll("svg, img")) if (seen(el) && !el.parentElement.closest("svg")) add(el, "<" + el.tagName.toLowerCase() + ">", el.getBoundingClientRect());
  const found = [];
  for (const img of marks) {
    const [tile, on] = [img.parentElement, layer(img)];
    const whole = tile.getBoundingClientRect();
    const shown = cut(tile, whole);
    // A mark scrolled away or cut off by an ellipsis has nothing around it; one cut in part counts as far as it is seen.
    const all = shown && ["left", "top", "right", "bottom"].every((side) => Math.abs(shown[side] - whole[side]) < 0.5);
    const own = shown && (all ? img.getBoundingClientRect() : cut(img, img.getBoundingClientRect()));
    if (!own) continue;
    for (const o of others) {
      // A drawing as large as all of it, such as a canvas's lines, is what the mark stands on.
      const under = !o.what.startsWith('"') && o.left <= own.left && o.top <= own.top && o.right >= own.right && o.bottom >= own.bottom;
      if (tile.contains(o.el) || under) continue;
      const x = Math.min(own.right, o.right) - Math.max(own.left, o.left);
      const y = Math.min(own.bottom, o.bottom) - Math.max(own.top, o.top);
      if (x > 0.5 && y > 0.5 && layer(o.el) === on) found.push(o.what + " stands in the space around " + img.src.split("/").pop() + " by " + Math.round(x * 10) / 10 + "x" + Math.round(y * 10) / 10 + "px");
    }
  }
  return [...new Set(found)].slice(0, 8);
})()`;
