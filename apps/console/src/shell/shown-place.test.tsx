import { readFileSync } from "node:fs";
import { act, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it, onTestFinished, vi } from "vitest";
import { ORG, PROJECT, project, signedIn } from "~/test/fixtures";
import { apiKey, projectData } from "~/test/fixtures/project";
import { on, page, type ApiRequest } from "~/test/network";
import { renderApp } from "~/test/render";
import { createAppRouter } from "~/router";
import { PagePending } from "./route-pending-load";
import { KEEPS } from "./shown-place";

const OTHER = "proj_01J9Z8QK3V5T7X9B1D3F5H7K9Q";
const at = (id: string, path = "limits") => `/orgs/${ORG}/projects/${id}/${path}`;
const wait = (ms: number) => act(() => new Promise((r) => setTimeout(r, ms)));
const named = () => document.querySelector("[data-sidebar-head] .truncate")?.textContent ?? "";
const main = () => within(screen.getByRole("main"));

/** Two projects, of which the other one's limits and keys arrive only when told to. */
function twoProjects() {
  signedIn({ projects: [project({ name: "Checkout assistant" }), project({ id: OTHER, name: "Search ranking" })] });
  projectData();
  let arrive: () => void = () => undefined;
  const arrived = new Promise<void>((resolve) => (arrive = resolve));
  for (const [what, answer] of [
    ["limits", () => page([])],
    ["keys", () => page([apiKey()])],
  ] as const)
    on("GET", `orgs/:org/projects/:project/${what}`, async (r: ApiRequest) => {
      if (r.path.includes(OTHER)) await arrived;
      return answer();
    });
  return () => arrive();
}

describe("the page and the name beside it while another project loads", () => {
  it("shows the shape's bars when the router shows them on any other way, so an ordinary answer flashes none", () => {
    const later = /\[data-bars-later\] \{\s*--k-skeleton-delay: (\d+)ms;/.exec(readFileSync("src/styles.css", "utf8"))?.[1];
    expect(KEEPS + Number(later)).toBe(createAppRouter().options.defaultPendingMs);
  });

  it("change together: the last page is gone, with its buttons, before the next name stands there", async () => {
    const arrive = twoProjects();
    const { router } = await renderApp(at(PROJECT));
    await main().findByRole("button", { name: "Add limit" });
    await waitFor(() => expect(named()).toBe("Checkout assistant"));
    const old = main().getByRole("button", { name: "Add limit" });
    let mixed = 0;
    let empty = 0;
    const watch = new MutationObserver(() => {
      if (named() !== "Search ranking") return;
      mixed += Number(old.isConnected);
      empty += Number(!main().queryByRole("heading", { level: 1 }));
    });
    watch.observe(document.body, { childList: true, subtree: true, characterData: true });
    onTestFinished(() => watch.disconnect());
    void act(() => void router.navigate({ href: at(OTHER) }));
    await wait(40);
    expect([named(), old.isConnected]).toEqual(["Checkout assistant", true]);
    await waitFor(() => expect(named()).toBe("Search ranking"));
    expect(old).not.toBeInTheDocument();
    // In the same moment, never an empty page.
    expect(main().getByRole("heading", { name: "Limits", level: 1 })).toBeInTheDocument();
    expect(empty).toBe(0);
    // Its bars come no sooner than on any other way, which the stylesheet says.
    const shape = await main().findByLabelText("Loading");
    expect(shape.closest("[data-bars-later]")).toBeInTheDocument();
    expect(shape.closest("[data-bars-at-once]")).toBeNull();
    // Past the second after which the router shows a slow page's shape itself.
    await wait(1100);
    expect(named()).toBe("Search ranking");
    act(arrive);
    expect(await main().findByRole("button", { name: "Add limit" }, { timeout: 3000 })).toBeInTheDocument();
    expect(mixed).toBe(0);
  }, 15_000);

  it("takes a sheet left open beside the page along", async () => {
    twoProjects();
    on("GET", "orgs/:org/projects/:project/keys/:key", apiKey());
    const { router } = await renderApp(at(PROJECT, "keys?key=key_web"));
    const sheet = await screen.findByRole("dialog", { name: "checkout-web" });
    await waitFor(() => expect(named()).toBe("Checkout assistant"));
    void act(() => void router.navigate({ href: at(OTHER, "keys") }));
    await waitFor(() => expect(named()).toBe("Search ranking"));
    expect(sheet).not.toBeInTheDocument();
  }, 15_000);

  it("goes back to the page one left when the way there is broken off", async () => {
    twoProjects();
    const { router } = await renderApp(at(PROJECT));
    await main().findByRole("button", { name: "Add limit" });
    void act(() => void router.navigate({ href: at(OTHER) }));
    await waitFor(() => expect(named()).toBe("Search ranking"));
    act(() => router.history.back());
    await waitFor(() => expect(named()).toBe("Checkout assistant"));
    expect(await main().findByRole("button", { name: "Add limit" })).toBeInTheDocument();
  }, 15_000);

  it("leads on to a third place without the first one's name coming back", async () => {
    twoProjects();
    const { router } = await renderApp(at(PROJECT));
    const old = await main().findByRole("button", { name: "Add limit" });
    await waitFor(() => expect(named()).toBe("Checkout assistant"));
    const names = [named()];
    const watch = new MutationObserver(() => named() && names.at(-1) !== named() && names.push(named()));
    watch.observe(document.body, { childList: true, subtree: true, characterData: true });
    onTestFinished(() => watch.disconnect());
    void act(() => void router.navigate({ href: at(OTHER) }));
    await waitFor(() => expect(named()).toBe("Search ranking"));
    void act(() => void router.navigate({ href: `/orgs/${ORG}/providers` }));
    await waitFor(() => expect(named()).toBe("Northwind Labs"));
    await wait(200);
    expect(main().getByRole("heading", { name: "Providers", level: 1 })).toBeInTheDocument();
    expect(names).toEqual(["Checkout assistant", "Search ranking", "Northwind Labs"]);
    expect(old).not.toBeInTheDocument();
  }, 15_000);

  it("keeps both the last page's when the shape can't be loaded, until the next page is there", async () => {
    const load = vi.spyOn(PagePending, "preload").mockRejectedValue(new Error("offline"));
    onTestFinished(() => load.mockRestore());
    const arrive = twoProjects();
    const { router } = await renderApp(at(PROJECT));
    const old = await main().findByRole("button", { name: "Add limit" });
    void act(() => void router.navigate({ href: at(OTHER) }));
    await wait(400);
    expect([named(), old.isConnected]).toEqual(["Checkout assistant", true]);
    act(arrive);
    await waitFor(() => expect(named()).toBe("Search ranking"));
    expect(old).not.toBeInTheDocument();
  }, 15_000);
});
