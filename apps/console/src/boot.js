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
  // The names of the pages' files, which the console waits for everywhere but at the sign-in: pageFiles() in vite.config.ts
  // writes them and puts their address here. The development server has none.
  const files = "KAESO_PAGE_FILES";
  if (files.startsWith("/") && path !== "/sign-in") {
    const link = document.createElement("link");
    link.rel = "modulepreload";
    link.crossOrigin = "";
    link.href = files;
    document.head.append(link);
  }
  if (path !== "/" && !/^\/(orgs|settings)(\/|$)/.test(path)) return;
  // Without the console's code there is no page on its way.
  addEventListener("error", (e) => e.target instanceof HTMLScriptElement && root.removeAttribute("data-boot"), true);
  root.dataset.boot = /^\/(orgs\/[^/]+(\/projects\/[^/]+)?\/?)?$/.test(path) ? "overview" : "list";
  // Only what the console's first route asks for at once, signed in or not. A browser keeps an answer nobody took, a refusal
  // too, and would hand it to the page a person opens after signing in.
  for (const href of ["/platform/v1/auth/session", "/platform/v1/me/memberships"]) {
    const link = document.createElement("link");
    link.rel = "preload";
    link.as = "fetch";
    link.crossOrigin = "use-credentials";
    link.href = href;
    document.head.append(link);
  }
  // What the page itself asks for as soon as it knows who is signed in, one after the other, though its address names it. A
  // browser would keep these answers for whoever signs in next, so they stay in this page's memory: see src/api/early.ts.
  const [, org, project] = /^\/orgs\/([\w-]+)(?:\/projects\/([\w-]+))?/.exec(path) ?? [];
  if (!org) return;
  const at = `/platform/v1/orgs/${org}`;
  const inProject = `${at}/projects/${project}`;
  const page = path.split("/")[project ? 5 : 3];
  const early = new Map();
  for (const href of [
    `${at}/providers`,
    ...(project ? [`${at}/projects?include_archived=true&limit=1000`, inProject, `${inProject}/my-rights`] : []),
    ...(project && page === "models" ? [`${inProject}/models`, `${inProject}/aliases`] : []),
    ...(project && page === "playground" ? [`${inProject}/playground/models`] : []),
    ...(!project && page === "providers" ? [`${at}/credentials`, `${at}/custom-providers`] : []),
  ]) {
    const answer = fetch(href, { credentials: "include" });
    answer.catch(() => {});
    early.set(href, { since: Date.now(), answer });
  }
  globalThis.kaesoEarly = early;
})();
