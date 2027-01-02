import { afterEach, describe, expect, it, vi } from "vitest";
import { Window } from "happy-dom";
import source from "../src-tauri/src/shell.js?raw";

type Updates = { automatic: boolean; version: string };
type Install = { automatic: boolean };
type Shell = { platform: string; post: (message: unknown) => void; opensLinks: boolean; updates?: Updates; install?: Install };

const posted = vi.fn((_command: string, _args: { message: unknown }) => Promise.resolve());

function inject(page: Window, updates: Updates | null = null, install: Install | null = null, origin = "https://kaeso.example.com") {
  Object.assign(page, { __TAURI_INTERNALS__: { invoke: posted } });
  const script = source
    .replaceAll("__PLATFORM__", "windows")
    .replaceAll("__EVENT__", "kaeso:shell")
    .replaceAll("__ORIGIN__", JSON.stringify(origin))
    .replaceAll("__UPDATES__", JSON.stringify(updates))
    .replaceAll("__INSTALL__", JSON.stringify(install));
  new Function("window", "document", "MutationObserver", "Element", script)(page, page.document, page.MutationObserver, page.Element);
  return (page as unknown as { kaesoShell: Shell }).kaesoShell;
}

const freshPage = () => new Window({ url: "https://kaeso.example.com/" });

const messages = () => posted.mock.calls.map(([command, args]) => [command, args.message]);

afterEach(() => {
  posted.mockClear();
});

describe("the bridge the app injects into an instance's page", () => {
  it("tells the page which system it runs on and reports the page's theme", async () => {
    const page = freshPage();
    page.document.documentElement.setAttribute("data-theme", "dark");
    const shell = inject(page);
    expect(shell.platform).toBe("windows");
    expect(shell.opensLinks).toBe(true);
    expect(page.document.documentElement.getAttribute("data-shell")).toBe("windows");
    expect(messages()).toEqual([["shell_post", { type: "theme", value: "dark" }]]);

    page.document.documentElement.setAttribute("data-theme", "light");
    await page.happyDOM.waitUntilComplete();
    expect(messages().at(-1)).toEqual(["shell_post", { type: "theme", value: "light" }]);

    shell.post({ type: "switch-instance" });
    expect(messages().at(-1)).toEqual(["shell_post", { type: "switch-instance" }]);
  });

  it("works when it runs before the document has its root element, as in WebView2", async () => {
    const page = freshPage();
    page.document.documentElement.remove();
    expect(page.document.documentElement).toBeNull();

    const shell = inject(page);
    expect(shell.platform).toBe("windows");
    expect(messages()).toEqual([]);

    const root = page.document.createElement("html");
    root.setAttribute("data-theme", "dark");
    page.document.append(root);
    await page.happyDOM.waitUntilComplete();
    expect(root.getAttribute("data-shell")).toBe("windows");
    expect(messages()).toEqual([["shell_post", { type: "theme", value: "dark" }]]);

    root.removeAttribute("data-theme");
    await page.happyDOM.waitUntilComplete();
    expect(messages().at(-1)).toEqual(["shell_post", { type: "theme", value: null }]);
  });

  it.each([
    ["beside a page of a small window", "sidebar", 700, "panel"],
    ["on a phone's screen", "phone", 600, "menu"],
    ["of an older console in a wide window", null, 1024, "panel"],
    ["of an older console in a small one", null, 1023, "menu"],
  ])("shows and hides the sidebar %s", (_where, nav, width, pressed) => {
    const page = new Window({ url: "https://kaeso.example.com/", width });
    page.document.body.innerHTML = `
      <div data-app-frame="screen"${nav ? ` data-frame-nav="${nav}"` : ""}>
        <nav data-sidebar-root=""><button data-sidebar-collapse="" id="panel"></button></nav>
        <header data-phone-bar=""><button aria-haspopup="dialog" id="menu"></button></header>
      </div>`;
    const clicks: string[] = [];
    for (const button of page.document.querySelectorAll("button")) button.addEventListener("click", () => clicks.push(button.id));
    inject(page);
    page.dispatchEvent(new page.CustomEvent("kaeso:shell", { detail: { type: "toggle-sidebar" } }));
    expect(clicks).toEqual([pressed]);
  });

  it("is defined once, however often the script runs", () => {
    const page = freshPage();
    const shell = inject(page);
    expect(inject(page)).toBe(shell);
  });

  it("gives the page the update choice and version of a copy that updates itself, and follows a new choice", () => {
    const page = freshPage();
    const shell = inject(page, { automatic: true, version: "1.4.2" });
    expect(shell.updates).toEqual({ automatic: true, version: "1.4.2" });
    const before = shell.updates;
    expect(shell.updates).toBe(before);

    const seen: unknown[] = [];
    page.addEventListener("kaeso:shell", () => seen.push(shell.updates));
    page.dispatchEvent(new page.CustomEvent("kaeso:shell", { detail: { type: "updates", automatic: false, version: "1.4.2" } }));
    expect(shell.updates).toEqual({ automatic: false, version: "1.4.2" });
    expect(seen).toEqual([{ automatic: false, version: "1.4.2" }]);
    expect(Object.isFrozen(shell.updates)).toBe(true);

    shell.post({ type: "updates", automatic: true });
    shell.post({ type: "check-for-updates" });
    expect(messages().slice(-2)).toEqual([
      ["shell_post", { type: "updates", automatic: true }],
      ["shell_post", { type: "check-for-updates" }],
    ]);
  });

  it("keeps the update choice from another site's page, such as an identity provider's", () => {
    const page = new Window({ url: "https://idp.example.com/authorize" });
    const shell = inject(page, { automatic: true, version: "1.4.2" });
    expect(shell.updates).toBeUndefined();
    page.dispatchEvent(new page.CustomEvent("kaeso:shell", { detail: { type: "updates", automatic: false, version: "1.4.2" } }));
    expect(shell.updates).toBeUndefined();
  });

  it("tells the pages of an install the app updates so, also once the command has found it, and no other page", () => {
    const page = freshPage();
    const shell = inject(page, null, { automatic: false });
    expect(shell.install).toEqual({ automatic: false });
    const tell = (automatic: boolean | null) => page.dispatchEvent(new page.CustomEvent("kaeso:shell", { detail: { type: "install", automatic } }));
    tell(true);
    expect(shell.install).toEqual({ automatic: true });
    expect(Object.isFrozen(shell.install)).toBe(true);
    tell(null);
    expect(shell.install).toBeUndefined();
    tell(false);
    expect(shell.install).toEqual({ automatic: false });

    const elsewhere = new Window({ url: "https://idp.example.com/authorize" });
    const other = inject(elsewhere, null, { automatic: true });
    expect(other.install).toBeUndefined();
    elsewhere.dispatchEvent(new elsewhere.CustomEvent("kaeso:shell", { detail: { type: "install", automatic: true } }));
    expect(other.install).toBeUndefined();
  });

  it("leaves updates out for a copy that a package manager updates", () => {
    const page = freshPage();
    const shell = inject(page);
    expect(shell.updates).toBeUndefined();
    page.dispatchEvent(new page.CustomEvent("kaeso:shell", { detail: { type: "updates", automatic: true, version: "1.4.2" } }));
    expect(shell.updates).toBeUndefined();
  });
});
