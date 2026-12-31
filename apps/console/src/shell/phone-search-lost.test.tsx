import { screen, waitFor, within } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { ORG, signedIn } from "~/test/fixtures";
import { defined } from "~/test/defined";
import { asPhone } from "~/test/phone";
import { renderApp } from "~/test/render";

// Chromium names the file it couldn't fetch: here the one that all late windows share, which holds no search itself.
const LOST = "data:text/javascript,export%20const%20phoneSearch=()=>0//";
const offline = vi.hoisted(() => ({ now: true, until: Promise.resolve() }));
vi.mock("./late-windows", async (original) => {
  const real = await original<typeof import("./late-windows")>();
  const phoneSearch = () =>
    offline.now ? offline.until.then(() => Promise.reject(new TypeError(`Failed to fetch dynamically imported module: ${LOST}`))) : real.phoneSearch();
  return { ...real, phoneSearch };
});

const sheet = () => within(defined(document.querySelector<HTMLElement>("[data-nav-sheet][data-open]")));

it("finds what was typed once the connection is back, whichever of the search's files was lost, also while an older try still fails", async () => {
  vi.spyOn(console, "error").mockImplementation(() => undefined);
  asPhone();
  signedIn();
  const { user } = await renderApp(`/orgs/${ORG}/projects`);
  await user.click(within(await screen.findByRole("main")).getByRole("button", { name: "Open navigation" }));
  const field = await waitFor(() => sheet().getByRole("searchbox", { name: "Search" }), { timeout: 4000 });
  await user.type(field, "w");
  expect(await sheet().findByText("The search couldn't be loaded. Check your connection, then type on.")).toBeInTheDocument();
  // The first letter's try goes out before the connection is back, and fails only after the last letter.
  let fail = () => {};
  offline.until = new Promise((resolve) => (fail = resolve));
  await user.type(field, "e");
  offline.now = false;
  await user.type(field, "bhooks");
  fail();
  expect(await sheet().findByRole("button", { name: /^Webhooks/ })).toBeInTheDocument();
});
