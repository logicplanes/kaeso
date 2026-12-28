import { describe, expect, it, vi } from "vitest";
import { render, screen, waitFor, within } from "@testing-library/react";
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
  it("keeps its title and its buttons out of what scrolls", async () => {
    const popup = await open();
    const scrolled = screen.getByLabelText("Takes at least").closest(".overflow-auto")!;
    expect(popup).toContainElement(scrolled as HTMLElement);
    expect(within(scrolled as HTMLElement).queryByRole("heading")).toBeNull();
    expect(within(scrolled as HTMLElement).queryByRole("button")).toBeNull();
  });
  it("with trapFocus starts in its first field, keeps the focus inside and has a button that closes it", async () => {
    render(
      <>
        <Popover trapFocus>
          <Popover.Trigger>
            <button type="button">Rename</button>
          </Popover.Trigger>
          <Popover.Content title="Rename key" footer={<button type="button">Save</button>}>
            <input aria-label="Name" />
          </Popover.Content>
        </Popover>
        <button type="button">Behind</button>
      </>,
    );
    await userEvent.click(screen.getByRole("button", { name: "Rename" }));
    const popup = await screen.findByRole("dialog", { name: "Rename key" });
    await waitFor(() => expect(screen.getByRole("textbox", { name: "Name" })).toHaveFocus());
    for (let i = 0; i < 4; i++) {
      await userEvent.tab();
      await waitFor(() => expect(popup).toContainElement(document.activeElement as HTMLElement));
    }
    await userEvent.click(within(popup).getByRole("button", { name: "Close" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(screen.getByRole("button", { name: "Rename" })).toHaveFocus();
  });
  it("without it has no button of its own: a press beside it closes it", async () => {
    expect(within(await open()).queryByRole("button", { name: "Close" })).toBeNull();
  });
  it("stands open in its place, named and without taking the focus", () => {
    render(
      <Popover inline trapFocus>
        <Popover.Trigger>
          <button type="button">Rename</button>
        </Popover.Trigger>
        <Popover.Content title="Rename key">
          <input aria-label="Name" />
        </Popover.Content>
      </Popover>,
    );
    expect(screen.getByRole("group", { name: "Rename key" })).toContainElement(screen.getByRole("textbox", { name: "Name" }));
    expect(document.body).toHaveFocus();
    expect(screen.getByRole("button", { name: "Rename" })).not.toHaveAttribute("aria-haspopup");
  });
  it("on a phone says what it is, by its label where it has no title, has a way out and leaves the keyboard down", async () => {
    phone();
    render(
      <Popover defaultOpen>
        <Popover.Trigger>
          <button type="button">Dates</button>
        </Popover.Trigger>
        <Popover.Content aria-label="Choose a date" padding="none">
          <input aria-label="Day" />
        </Popover.Content>
      </Popover>,
    );
    const popup = await screen.findByRole("dialog", { name: "Choose a date" });
    expect(popup.querySelector("[data-layer-handle]")).toHaveTextContent("Choose a date");
    expect(within(popup).getByRole("button", { name: "Close" })).toBeInTheDocument();
    await waitFor(() => expect(popup).toHaveFocus());
    vi.restoreAllMocks();
  });
});
