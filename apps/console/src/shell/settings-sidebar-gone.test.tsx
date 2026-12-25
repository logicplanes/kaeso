import { screen, waitFor } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { signedIn } from "~/test/fixtures";
import { me } from "~/test/fixtures/instance-account";
import { on } from "~/test/network";
import { renderApp } from "~/test/render";
import { toast } from "./toast";

vi.mock("./settings-sidebar", () => {
  throw new TypeError("Failed to fetch dynamically imported module");
});

it("keeps the settings page and offers to reload when the settings' own navigation can't be loaded", async () => {
  const warned = vi.spyOn(toast, "warning");
  signedIn();
  on("GET", "/me", me());
  await renderApp("/settings/account/appearance");
  expect(await screen.findByRole("heading", { name: "Appearance", level: 1 })).toBeInTheDocument();
  await waitFor(() =>
    expect(warned).toHaveBeenCalledWith(
      "Part of the console couldn't load",
      expect.objectContaining({ id: "late-part", action: expect.objectContaining({ label: "Reload" }) }),
    ),
  );
  expect(screen.getByRole("heading", { name: "Appearance", level: 1 })).toBeInTheDocument();
});
