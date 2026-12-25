import { readFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, it, vi } from "vitest";

const script = readFileSync(join(process.cwd(), "src/boot.js"), "utf8");
const html = readFileSync(join(process.cwd(), "index.html"), "utf8");
const root = document.documentElement;

function open(path: string): string[] {
  window.history.replaceState(null, "", path);
  // Kept out of the document, which would fetch them.
  const asked: string[] = [];
  const append = vi.spyOn(document.head, "append").mockImplementation((...links) => {
    for (const link of links) if (link instanceof HTMLLinkElement) asked.push(link.getAttribute("href") ?? "");
  });
  // The page runs it as a file of its own.
  new Function(script)();
  append.mockRestore();
  return asked;
}

describe("what runs before the console's code is in", () => {
  afterEach(() => {
    root.removeAttribute("data-boot");
    root.removeAttribute("data-theme");
    window.history.replaceState(null, "", "/");
  });

  it("asks at once who is signed in and for the project the address names, and marks the shape of its page", () => {
    expect(open("/orgs/org_1/projects/proj_1/keys")).toEqual([
      "/platform/v1/auth/session",
      "/platform/v1/me/memberships",
      "/platform/v1/orgs/org_1/providers",
      "/platform/v1/orgs/org_1/projects/proj_1",
      "/platform/v1/orgs/org_1/projects/proj_1/my-rights",
    ]);
    expect(root.dataset["boot"]).toBe("list");
    open("/orgs/org_1/projects/proj_1");
    expect(root.dataset["boot"]).toBe("overview");
  });

  it("does neither on the pages outside the console, such as sign-in and a shared link", () => {
    for (const path of ["/sign-in", "/share/abc", "/invite", "/setup"]) {
      expect(open(path)).toEqual([]);
      expect(root).not.toHaveAttribute("data-boot");
    }
  });

  const colours = () => [...document.querySelectorAll<HTMLMetaElement>('meta[name="theme-color"]')].map((m) => m.content);
  it("colours the strip behind a phone's clock like the theme chosen here", async () => {
    // The two the page ships with, for the device's light and dark.
    const metas = html.match(/<meta name="theme-color"[^>]*>/g) ?? [];
    document.head.insertAdjacentHTML("beforeend", metas.join(""));
    const shipped = colours();
    expect(new Set(shipped).size).toBe(2);
    open("/sign-in");
    root.dataset["theme"] = "dark";
    await new Promise((done) => setTimeout(done));
    const [light, dark] = shipped;
    expect(colours()).toEqual([dark, dark]);
    root.removeAttribute("data-theme");
    await new Promise((done) => setTimeout(done));
    expect(colours()).toEqual([light, dark]);
    document.querySelectorAll('meta[name="theme-color"]').forEach((m) => m.remove());
  });

  it("opens from the home screen without the browser's frame and reaches the edges of the screen", () => {
    expect(html).toContain("viewport-fit=cover");
    expect(html).toMatch(/name="apple-mobile-web-app-capable" content="yes"/);
    expect(JSON.parse(readFileSync(join(process.cwd(), "public/site.webmanifest"), "utf8"))).toMatchObject({
      display: "standalone",
      start_url: "/",
      short_name: "Kaeso",
    });
  });
});
