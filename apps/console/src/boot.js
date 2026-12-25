// Runs before the page is drawn, from its own file (theme-init.js), since the console's policy allows no script in the page.
// A page of the console asks who is signed in at once instead of after its code is in, and shows its shape meanwhile.
(() => {
  // The strip behind a phone's clock follows a theme chosen here, not only the device's.
  const root = document.documentElement;
  const tint = () => {
    const theme = root.dataset.theme;
    for (const meta of document.querySelectorAll('meta[name="theme-color"]'))
      meta.content = (theme ?? (meta.getAttribute("media")?.includes("dark") ? "dark" : "light")) === "dark" ? "#000000" : "#ffffff";
  };
  document.addEventListener("DOMContentLoaded", tint);
  new MutationObserver(tint).observe(root, { attributes: true, attributeFilter: ["data-theme"] });

  const path = location.pathname;
  if (path !== "/" && !/^\/(orgs|settings)(\/|$)/.test(path)) return;
  root.dataset.boot = /^\/(orgs\/[^/]+(\/projects\/[^/]+)?\/?)?$/.test(path) ? "overview" : "list";
  const inside = /^\/orgs\/([^/]+)(\/projects\/[^/]+)?/.exec(path);
  const org = inside && `/platform/v1/orgs/${inside[1]}`;
  for (const href of [
    "/platform/v1/auth/session",
    "/platform/v1/me/memberships",
    ...(org ? [`${org}/providers`] : []),
    ...(inside?.[2] ? [org + inside[2], `${org}${inside[2]}/my-rights`] : []),
  ]) {
    const link = document.createElement("link");
    link.rel = "preload";
    link.as = "fetch";
    link.crossOrigin = "use-credentials";
    link.href = href;
    document.head.append(link);
  }
})();
