/**
 * Runs in the page: text, icons and badges that stand on a neighbour's text, within a row, a header, a toolbar or a list
 * item. Nothing scrolls sideways there, so the width of the page doesn't show it. What an ellipsis or a scroller cuts away
 * counts only as far as it is seen; what is hidden, or shown only under a pointer, doesn't count.
 */
export const OVERLAPS = `(() => {
  const found = [];
  const seen = (el) => el.checkVisibility({ visibilityProperty: true, opacityProperty: true }) && !el.closest("[inert]");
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
  const words = (n) => (n.textContent ?? "").trim().replace(/\\s+/g, " ").slice(0, 40);
  for (const row of document.querySelectorAll("[role=row], [role=toolbar], [role=listitem], header, li, dl > div")) {
    if (!seen(row)) continue;
    const boxes = [];
    const walk = document.createTreeWalker(row, NodeFilter.SHOW_TEXT);
    for (let n = walk.nextNode(); n; n = walk.nextNode()) {
      const el = n.parentElement;
      if (!el || !words(n) || !seen(el) || el.closest("svg, [aria-hidden=true]")) continue;
      const range = document.createRange();
      range.selectNodeContents(n);
      for (const r of range.getClientRects()) {
        const box = cut(el, r);
        if (box) boxes.push({ of: n, text: true, what: '"' + words(n) + '"', ...box });
      }
    }
    for (const el of row.querySelectorAll("svg, img, [role=switch], [role=checkbox]")) {
      const box = seen(el) && !el.parentElement?.closest("svg") && cut(el, el.getBoundingClientRect());
      if (box) boxes.push({ of: el, text: false, what: "<" + el.tagName.toLowerCase() + ">", ...box });
    }
    for (let i = 0; i < boxes.length; i++)
      for (let j = i + 1; j < boxes.length; j++) {
        const [a, b] = [boxes[i], boxes[j]];
        if (a.of === b.of || !(a.text || b.text)) continue;
        const x = Math.min(a.right, b.right) - Math.max(a.left, b.left);
        const y = Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top);
        // Lines of text stand closer than their boxes are high.
        if (x > 2 && y > 5) found.push(a.what + " and " + b.what + " stand on each other by " + Math.round(x) + "x" + Math.round(y) + "px");
      }
  }
  return [...new Set(found)].slice(0, 6);
})()`;
