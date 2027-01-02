(() => {
  if (window.kaesoShell || window.top !== window) return;
  // WebView2 runs this before the document has its <html> element; WebKitGTK runs it after.
  const whenRoot = (run) => {
    if (document.documentElement) return run(document.documentElement);
    const waiting = new MutationObserver(() => {
      if (!document.documentElement) return;
      waiting.disconnect();
      run(document.documentElement);
    });
    waiting.observe(document, { childList: true });
  };
  const invoke = window.__TAURI_INTERNALS__ && window.__TAURI_INTERNALS__.invoke;
  const post = (message) => {
    try {
      if (invoke) invoke("shell_post", { message }).catch(() => {});
    } catch {}
  };
  whenRoot((root) => root.setAttribute("data-shell", "__PLATFORM__"));
  // A copy a package manager updates has no updates, and only the instance's own pages hear about them.
  const own = window.location.origin === __ORIGIN__;
  const initial = own ? __UPDATES__ : null;
  let updates;
  const choose = (u) => {
    updates = Object.freeze({ automatic: u.automatic === true, version: String(u.version) });
  };
  if (initial) choose(initial);
  // An install the app runs here and updates itself, as it has no updater of its own.
  let install;
  const keep = (i) => {
    install = i && typeof i.automatic === "boolean" ? Object.freeze({ automatic: i.automatic }) : undefined;
  };
  if (own) keep(__INSTALL__);
  Object.defineProperty(window, "kaesoShell", {
    value: Object.freeze({
      platform: "__PLATFORM__",
      post: (message) => post(message),
      get updates() {
        return updates;
      },
      get install() {
        return install;
      },
      opensLinks: true,
    }),
    enumerable: false,
    configurable: false,
    writable: false,
  });
  // The console says whether its sidebar stands beside the page; an older one has its sidebar there from 1024px on.
  const beside = () => {
    const frame = document.querySelector("[data-frame-nav]");
    return frame ? frame.getAttribute("data-frame-nav") === "sidebar" : window.matchMedia("(min-width: 1024px)").matches;
  };
  const toggleSidebar = () => {
    const button = beside()
      ? document.querySelector("[data-sidebar-root] [data-sidebar-collapse]") || document.querySelector("[data-sidebar-expand]")
      : document.querySelector('[data-phone-bar] button[aria-haspopup="dialog"]');
    if (button) button.click();
  };
  window.addEventListener("__EVENT__", (e) => {
    if (e.detail && e.detail.type === "toggle-sidebar") toggleSidebar();
    if (e.detail && e.detail.type === "updates" && updates) choose(e.detail);
    if (e.detail && e.detail.type === "install" && own) keep(e.detail);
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
  whenRoot((root) => {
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
  });
})();
