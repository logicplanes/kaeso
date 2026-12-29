import { expect, it, vi } from "vitest";
import { screen } from "@testing-library/react";
import { renderUi } from "~/test/render";
import { onTab } from "./on-tab";

it("says in a tab's place that its code couldn't load, and shows the tab once it can", async () => {
  vi.spyOn(console, "error").mockImplementation(() => undefined);
  const load = vi.fn<() => Promise<{ Prices: () => string }>>(() => Promise.reject(new TypeError("Failed to fetch dynamically imported module")));
  const Tab = onTab(load, (m) => m.Prices);
  const { user } = await renderUi(<Tab />);
  const again = await screen.findByRole("button", { name: "Try again" });
  load.mockResolvedValue({ Prices: () => "What each model costs" });
  await user.click(again);
  expect(await screen.findByText("What each model costs")).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Try again" })).not.toBeInTheDocument();
});
