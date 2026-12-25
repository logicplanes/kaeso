let watching = 0;
let unwatch: (() => void) | undefined;

/**
 * iOS lays its keyboard over the page instead of shrinking it, so whatever stands at the foot of the screen has to be told:
 * `--k-keyboard` is what the keyboard covers. While it types into the app's frame or a phone's navigation over it, that keeps to the part of the
 * screen that is left (`data-k-keyboard`, `--k-view-top`, `--k-view-height`), its bar on top and its end over the keyboard.
 */
export function watchKeyboard(): () => void {
  const view = window.visualViewport;
  if (!view) return () => {};
  if (watching++ === 0) {
    const root = document.documentElement;
    const measure = () => {
      // Zoomed in, the view is smaller without any keyboard, so its height counts at the page's own scale.
      const height = Math.round(view.height * view.scale);
      const top = Math.round(view.offsetTop);
      root.style.setProperty("--k-keyboard", `${Math.max(0, window.innerHeight - height - top)}px`);
      const open = view.scale === 1 && window.innerHeight - height > 120 && !!document.activeElement?.closest("[data-app-frame], [data-phone-nav]");
      root.toggleAttribute("data-k-keyboard", open);
      root.style.setProperty("--k-view-top", `${top}px`);
      root.style.setProperty("--k-view-height", `${height}px`);
    };
    measure();
    view.addEventListener("resize", measure);
    view.addEventListener("scroll", measure);
    unwatch = () => {
      view.removeEventListener("resize", measure);
      view.removeEventListener("scroll", measure);
      root.removeAttribute("data-k-keyboard");
      for (const name of ["--k-keyboard", "--k-view-top", "--k-view-height"]) root.style.removeProperty(name);
    };
  }
  return () => {
    if (--watching === 0) unwatch?.();
  };
}
