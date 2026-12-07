(() => {
  if (window.kaesoShell || window.top !== window) return;
  const root = document.documentElement;
  const invoke = window.__TAURI_INTERNALS__ && window.__TAURI_INTERNALS__.invoke;
  const post = (message) => {
    try {
      if (invoke) invoke("shell_post", { message }).catch(() => {});
    } catch {}
  };
  root.setAttribute("data-shell", "__PLATFORM__");
  Object.defineProperty(window, "kaesoShell", {
    value: Object.freeze({ platform: "__PLATFORM__", post: (message) => post(message) }),
    enumerable: false,
    configurable: false,
    writable: false,
  });
  const wide = () => window.matchMedia("(min-width: 1024px)").matches;
  const toggleSidebar = () => {
    const button = wide()
      ? document.querySelector("[data-sidebar-root] [data-sidebar-collapse]") || document.querySelector("[data-sidebar-expand]")
      : document.querySelector('[data-phone-bar] button[aria-haspopup="dialog"]');
    if (button) button.click();
  };
  window.addEventListener("__EVENT__", (e) => {
    if (e.detail && e.detail.type === "toggle-sidebar") toggleSidebar();
  });
  document.addEventListener(
    "click",
    (e) => {
      if (e.defaultPrevented || e.button !== 0) return;
      const target = e.target instanceof Element ? e.target : e.target && e.target.parentElement;
      const link = target && target.closest("a[href]");
      if (!link || link.hasAttribute("download")) return;
      let url;
      try {
        url = new URL(link.href, window.location.href);
      } catch {
        return;
      }
      if (url.origin === window.location.origin || !["http:", "https:", "mailto:"].includes(url.protocol)) return;
      e.preventDefault();
      post({ type: "open-link", url: url.href });
    },
    false,
  );
  let theme;
  const sendTheme = () => {
    const chosen = root.getAttribute("data-theme");
    const value = chosen === "light" || chosen === "dark" ? chosen : null;
    if (value === theme) return;
    theme = value;
    post({ type: "theme", value });
  };
  new MutationObserver(sendTheme).observe(root, { attributes: true, attributeFilter: ["data-theme"] });
  sendTheme();
})();
