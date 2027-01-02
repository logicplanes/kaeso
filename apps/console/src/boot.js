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
  // Without the console's code there is no page on its way, and none either when it fails before it has drawn anything.
  const gone = (e) => e.target instanceof HTMLScriptElement || (!(e.target instanceof Node) && !document.querySelector("#root > *"));
  addEventListener("error", (e) => gone(e) && root.removeAttribute("data-boot"), true);
  // The same as outlineOf() in src/shell/page-pending.tsx.
  const lists = new Map([
    ["audit-log", "filters"],
    ["evals", "tabs rows"],
    ["keys", "tabs filters head rows"],
    ["limits", "tabs filters group rows"],
    ["logs", "filters"],
    ["members", "filters marks rows"],
    ["models", "tabs filters head group marks rows"],
    ["projects", "tabs filters marks rows"],
    ["prompts", "tabs rows"],
    ["providers", "tabs head marks rows"],
    ["service-accounts", "tabs rows"],
    ["sources", "tabs marks rows"],
  ]);
  root.dataset.boot = /^\/(orgs\/[^/]+(\/projects\/[^/]+)?\/?)?$/.test(path)
    ? "overview"
    : /^\/settings(\/|$)|\/settings\/?$/.test(path)
      ? "settings"
      : (lists.get(/^\/orgs\/[^/]+(?:\/projects\/[^/]+)?\/([\w-]+)\/?$/.exec(path)?.[1]) ?? "name");
  const kept = (what) => {
    try {
      return JSON.parse(localStorage.getItem(`kaeso:${what}`));
    } catch {
      return null;
    }
  };
  // The sidebar's panel as the person left it: SidebarState in the UI library. The styles say in which windows it stands, as a tablet
  // doesn't know its own width before the page's head is read.
  const hidden = kept("kaeso:sidebar:collapsed");
  root.dataset.bootPanel = hidden === null ? "" : hidden ? "hidden" : "shown";
  root.style.setProperty("--boot-width", `${Math.min(280, Math.max(232, kept("kaeso:sidebar:width") ?? 248))}px`);
  // Over an organization's board the banner of a release, where one stood at the last visit.
  if (!path.includes("/projects/") && kept("release-banner")) root.dataset.bootBanner = "";
  // The bars of what comes after the outline go on in the same breath instead of waiting unseen again.
  let since;
  root.addEventListener("animationstart", () => (since ??= performance.now()), { once: true });
  new MutationObserver((_, watch) => {
    if (root.dataset.boot) return;
    watch.disconnect();
    delete root.dataset.bootPanel;
    delete root.dataset.bootBanner;
    root.style.removeProperty("--boot-width");
    if (since !== undefined)
      for (const bar of document.querySelectorAll(".animate-skeleton"))
        bar.style.setProperty("--k-skeleton-delay", `${Math.round(since - performance.now())}ms`);
  }).observe(root, { attributes: true, attributeFilter: ["data-boot"] });
  // A browser keeps an answer nobody took, a refusal too, and would hand it to the page a person opens after signing in. So only
  // this one is left to it, which every page takes at once.
  const link = document.createElement("link");
  link.rel = "preload";
  link.as = "fetch";
  link.crossOrigin = "use-credentials";
  link.href = "/platform/v1/me/memberships";
  document.head.append(link);
  // Who is signed in, and what the page itself asks for later, one after the other, though its address names it. These answers
  // stay in this page's memory: see src/api/early.ts.
  const early = (globalThis.kaesoEarly = new Map());
  const ask = (href) => {
    // A refusal is read at once: an answer that may not be stored runs on, and keeps its connection, until somebody reads it, and
    // whoever has no right to a page is led on without a look at what it asked for.
    const answer = fetch(href, { credentials: "include" }).then(async (response) => (response.ok ? response : new Response(await response.text(), response)));
    answer.catch(() => {});
    early.set(href, { since: Date.now(), answer });
    return answer;
  };
  // As long as src/api/early.ts gives them out. What nobody has taken by then is let go.
  setTimeout(() => early.forEach(({ answer }) => answer.then((response) => response.body?.cancel()).catch(() => {})), 30_000);
  const session = ask("/platform/v1/auth/session");
  // Nobody is signed in: the sign-in comes, which looks like none of these pages.
  session.then(({ status }) => status === 401 && root.removeAttribute("data-boot")).catch(() => {});
  const [, org, project] = /^\/orgs\/([\w-]+)(?:\/projects\/([\w-]+))?/.exec(path) ?? [];
  if (!org) return;
  const at = `/platform/v1/orgs/${org}`;
  const inProject = `${at}/projects/${project}`;
  const [page, part, one = "new"] = path.split("/").slice(project ? 5 : 3);
  ask(`${at}/providers`);
  if (project) {
    ask(`${at}/projects?include_archived=true&limit=1000`);
    ask(inProject);
    const mine = ask(`${inProject}/my-rights`);
    if (page === "models") {
      ask(`${inProject}/models`);
      // The route editor reads the one alias its address names, and none for a new one.
      if (!part) ask(`${inProject}/aliases`);
      else if (part === "aliases" && one !== "new" && /^[\w-]+$/.test(one)) ask(`${inProject}/aliases/${one}`);
    }
    if (page === "playground") ask(`${inProject}/playground/models`);
    // Whoever may not see usage is led from both to another page.
    if (!page || page === "analytics")
      knowing(mine, ({ rights }, zone) => {
        const may = (right) => rights.some((held) => held.right === right);
        if (!may("usage.view")) return;
        if (page) askUsage(inProject, "by=model&then=member", may("costs.view"), zone);
        else ask(`${inProject}/overview`);
      });
  } else if (page === "providers") {
    for (const list of ["credentials", "custom-providers"]) ask(`${at}/${list}`);
  } else if (page === "analytics") {
    knowing(session, ({ memberships }, zone) => {
      const may = (right) => memberships.some((m) => m.org_id === org && m.rights.includes(right));
      if (may("usage.org.view")) askUsage(at, "by=project&then=model", may("costs.org.view"), zone);
    });
  }

  /** Goes on with the rights an answer names, which the console still gets whole; not once these answers are nobody's any more. */
  function knowing(answer, go) {
    answer
      .then(async (response) => {
        const body = response.ok && (await response.clone().json());
        if (body && globalThis.kaesoEarly === early) go(body, response.headers.get("kaeso-time-zone"));
      })
      .catch(() => {});
  }

  /** What Analytics shows at an address that says nothing more: the last 30 days by the first split, as askOf() in kaeso/analytics/ask.ts has it. */
  function askUsage(of, groups, costs, zone) {
    if (part || location.search) return;
    // Days are the install's, whose zone every answer names; the day before one is counted on the calendar.
    const today = new Intl.DateTimeFormat("en-CA", { year: "numeric", month: "2-digit", day: "2-digit", timeZone: zone ?? "UTC" }).format(Date.now());
    const day = (back) => new Date(Date.parse(today) - back * 86_400_000).toISOString().slice(0, 10);
    ask(`${of}/usage/split?from=${day(29)}&to=${day(0)}&step=day&${groups}&then_top=8&top=20&top_by=${costs ? "cost" : "requests"}&time_zone=instance`);
  }
})();
