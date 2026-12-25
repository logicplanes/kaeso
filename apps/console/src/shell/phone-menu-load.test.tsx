import { screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { ORG, signedIn } from "~/test/fixtures";
import { defined } from "~/test/defined";
import { asPhone } from "~/test/phone";
import { renderApp } from "~/test/render";

const offline = vi.hoisted(() => ({ menus: true, search: true }));
vi.mock("~/shell/sidebar-menus", async (importOriginal) => {
  if (offline.menus) throw new TypeError("Failed to fetch dynamically imported module");
  return importOriginal();
});
vi.mock("~/shell/phone-search", async (importOriginal) => {
  if (offline.search) throw new TypeError("Failed to fetch dynamically imported module");
  return importOriginal();
});

const sheet = () => within(defined(document.querySelector<HTMLElement>("[data-nav-sheet][data-open]")));

describe("the console's menu on a phone that lost its connection", () => {
  beforeEach(asPhone);

  it("says so and can be closed, tries again with the next opening, and does the same for its search", async () => {
    signedIn();
    const { router, user } = await renderApp(`/orgs/${ORG}/projects`);
    const button = within(await screen.findByRole("main")).getByRole("button", { name: "Open navigation" });
    await user.click(button);
    expect(await screen.findByText("The menu couldn't be loaded. Check your connection, then open it again.")).toBeInTheDocument();
    await user.click(sheet().getByRole("button", { name: "Close navigation" }));
    await waitFor(() => expect(document.querySelector("[data-nav-sheet][data-open]")).toBeNull());

    offline.menus = false;
    await user.click(button);
    const field = await waitFor(() => sheet().getByRole("searchbox", { name: "Search" }), { timeout: 4000 });
    await user.type(field, "web");
    expect(await sheet().findByText("The search couldn't be loaded. Check your connection, then type on.")).toBeInTheDocument();
    // The console behind it is untouched.
    expect(screen.queryByText(/isn't answering/)).not.toBeInTheDocument();
    expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects`);

    offline.search = false;
    await user.type(field, "hooks");
    expect(await sheet().findByRole("button", { name: /^Webhooks/ })).toBeInTheDocument();
  });
});
