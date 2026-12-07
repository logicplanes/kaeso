import { afterEach, describe, expect, it, vi } from "vitest";
import { Window } from "happy-dom";
import source from "../src-tauri/src/shell.js?raw";

type Shell = { platform: string; post: (message: unknown) => void };

const posted = vi.fn((_command: string, _args: { message: unknown }) => Promise.resolve());

function inject(page: Window) {
  Object.assign(page, { __TAURI_INTERNALS__: { invoke: posted } });
  const script = source.replaceAll("__PLATFORM__", "windows").replaceAll("__EVENT__", "kaeso:shell");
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

  it("is defined once, however often the script runs", () => {
    const page = freshPage();
    const shell = inject(page);
    expect(inject(page)).toBe(shell);
  });
});
