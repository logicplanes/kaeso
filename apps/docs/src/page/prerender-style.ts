export const STYLE_ATTRIBUTE = "data-prerender-style";

// The build moved the library's inline styles into a stylesheet (the policy allows no style attribute). Set through the
// style object, which the policy allows, they are inline styles again, as React expects to find them when it hydrates.
export function restoreStyles(root: ParentNode): void {
  for (const el of root.querySelectorAll<HTMLElement | SVGElement>(`[${STYLE_ATTRIBUTE}]`)) {
    el.style.cssText = el.getAttribute(STYLE_ATTRIBUTE) ?? "";
    el.removeAttribute(STYLE_ATTRIBUTE);
  }
}
