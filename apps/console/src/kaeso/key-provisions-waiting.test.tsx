import { act, screen, within } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { signedIn } from "~/test/fixtures";
import { paged } from "~/test/fixtures/org";
import { keyProvision } from "~/test/fixtures/project";
import { on } from "~/test/network";
import { renderApp } from "~/test/render";

const code = vi.hoisted(() => {
  let arrive = () => {};
  return { arrived: new Promise<void>((resolve) => (arrive = resolve)), arrive: () => arrive() };
});
vi.mock("./claim-dialog", async (original) => {
  await code.arrived;
  return original();
});

it("shows only the pressed key's button at work while the dialog's code is on its way", async () => {
  signedIn();
  on("GET", "me/keys", paged([]));
  on("GET", "me/key-provisions", paged([keyProvision({ id: "kprov_a", name: "ada-laptop" }), keyProvision({ id: "kprov_b", name: "ada-desktop" })]));
  const { user } = await renderApp("/settings/account/keys");
  const waiting = await screen.findByRole("grid", { name: "Keys waiting for you" });
  const claim = (name: RegExp) => within(within(waiting).getByRole("row", { name, hidden: true })).getByRole("button", { name: "Claim key", hidden: true });
  await user.click(claim(/ada-laptop/));
  expect(claim(/ada-laptop/)).toHaveAttribute("aria-busy", "true");
  expect(claim(/ada-desktop/)).not.toHaveAttribute("aria-busy");
  await act(async () => code.arrive());
  expect(await screen.findByRole("dialog", { name: "Claim ada-laptop" })).toBeInTheDocument();
  expect(claim(/ada-laptop/)).not.toHaveAttribute("aria-busy");
});
