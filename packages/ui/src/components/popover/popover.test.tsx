import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { phone } from "../../../test/phone.js";
import { Popover } from "./popover.js";

const open = async () => {
  render(
    <Popover>
      <Popover.Trigger>
        <button type="button">Filter</button>
      </Popover.Trigger>
      <Popover.Content title="Filter requests" footer={<button type="button">Apply</button>}>
        <input aria-label="Takes at least" />
      </Popover.Content>
    </Popover>,
  );
  await userEvent.click(screen.getByRole("button", { name: "Filter" }));
  return screen.findByRole("dialog", { name: "Filter requests" });
};

describe("Popover.Content", () => {
  it("puts its buttons in a foot like a dialog's: at the right, and across the sheet on a phone", async () => {
    const popup = await open();
    const foot = screen.getByRole("button", { name: "Apply" }).parentElement;
    expect(foot).toHaveClass("dialog-actions");
    expect(popup).toContainElement(foot);
  });
  it("wears the layer's tone and comes and goes as every layer does", async () => {
    expect(await open()).toHaveClass("layer-tone", "popup-motion", "away", "rounded-popover");
  });
  it("on a phone, has its first field as far under its title as a dialog", async () => {
    phone();
    const popup = await open();
    expect(popup.querySelector("[data-layer-handle]")).toHaveClass("mb-12");
    vi.restoreAllMocks();
  });
});
