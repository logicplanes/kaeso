import { createRef } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { DisplayOptions } from "./display-options.js";
import { icons } from "../../icons/vocabulary.js";

afterEach(() => vi.restoreAllMocks());

describe("DisplayOptions", () => {
  it("opens a panel with the view, rows, toggles and properties", async () => {
    const onView = vi.fn();
    const onToggle = vi.fn();
    const onProps = vi.fn();
    render(
      <DisplayOptions
        trigger="ghost"
        view={{
          value: "list",
          options: [
            { value: "list", label: "List" },
            { value: "board", label: "Board" },
          ],
          onChange: onView,
        }}
        rows={[{ label: "Grouping", icon: icons.stack, value: "status", options: [{ value: "status", label: "Status" }], onChange: vi.fn() }]}
        toggles={[{ label: "Show archived", checked: false, onChange: onToggle }]}
        properties={{
          options: [
            { value: "id", label: "ID" },
            { value: "owner", label: "Owner" },
          ],
          value: ["id"],
          onChange: onProps,
        }}
        footer={<span>Reset</span>}
      />,
    );
    await userEvent.click(screen.getByRole("button", { name: "Display options" }));
    await userEvent.click(await screen.findByRole("radio", { name: "Board" }));
    expect(onView).toHaveBeenCalledWith("board");
    await userEvent.click(screen.getByRole("switch", { name: "Show archived" }));
    expect(onToggle).toHaveBeenCalledWith(true);
    const shown = within(screen.getByRole("group", { name: "Display properties" }));
    await userEvent.click(shown.getByRole("checkbox", { name: "ID" }));
    expect(onProps).toHaveBeenLastCalledWith([]);
    await userEvent.click(shown.getByRole("checkbox", { name: "Owner" }));
    expect(onProps).toHaveBeenLastCalledWith(["id", "owner"]);
    expect(screen.getByText("Reset")).toBeInTheDocument();
    expect(screen.getByRole("combobox", { name: "Grouping" })).toBeInTheDocument();
  });

  it("shows two plain choices beside each other, and more or described ones as a list", async () => {
    const onDensity = vi.fn();
    const pair = [
      { value: "default", label: "Comfortable" },
      { value: "compact", label: "Compact" },
    ];
    render(
      <DisplayOptions
        inline
        rows={[
          { label: "Density", value: "default", options: pair, onChange: onDensity },
          { label: "Ordering", value: "time", options: ["time", "cost", "tokens"].map((value) => ({ value, label: value })), onChange: vi.fn() },
          { label: "Grouping", value: "default", options: pair.map((o) => ({ ...o, description: "Why" })), onChange: vi.fn() },
        ]}
      />,
    );
    await userEvent.click(within(screen.getByRole("radiogroup", { name: "Density" })).getByRole("radio", { name: "Compact" }));
    expect(onDensity).toHaveBeenCalledWith("compact");
    expect(screen.getAllByRole("combobox").map((c) => c.getAttribute("aria-label"))).toEqual(["Ordering", "Grouping"]);
  });

  it("counts what is ticked but has no room, names it on a press, and says it with each box", async () => {
    const properties = (hidden: string[]) => ({
      label: "Columns",
      options: [
        { value: "stream", label: "Stream" },
        { value: "key", label: "Key" },
        { value: "agent", label: "User agent" },
      ],
      value: ["stream", "key"],
      onChange: vi.fn(),
      hidden,
    });
    const { rerender } = render(<DisplayOptions inline properties={properties(["stream", "key", "agent"])} />);
    const box = (name: string) => within(screen.getByRole("group", { name: "Columns" })).getByRole("checkbox", { name });
    expect(box("Stream")).toBeChecked();
    expect(box("Stream")).toHaveAccessibleDescription("Doesn't fit at this width");
    expect(box("User agent")).not.toHaveAccessibleDescription();
    await userEvent.click(screen.getByText("2 don't fit at this width"));
    expect(await screen.findByText("Stream and Key don't fit at this width.")).toBeInTheDocument();
    rerender(<DisplayOptions inline properties={properties(["key"])} />);
    expect(screen.getByText("1 doesn't fit at this width")).toBeInTheDocument();
    expect(box("Stream")).not.toHaveAccessibleDescription();
    rerender(<DisplayOptions inline properties={properties([])} />);
    expect(screen.queryByText(/ fit at this width/)).toBeNull();
  });

  it("renders inline and warns when it has nothing to show", () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => undefined);
    const { container } = render(<DisplayOptions inline />);
    expect(container.firstElementChild).toHaveClass("rounded-popover");
    expect(warn).toHaveBeenCalledWith(expect.stringContaining("DisplayOptions"));
  });

  it("forwards its ref to the trigger, or to the panel when inline", () => {
    const ref = createRef<HTMLElement>();
    const toggles = [{ label: "Show archived", checked: false, onChange: vi.fn() }];
    const { rerender } = render(<DisplayOptions ref={ref} toggles={toggles} />);
    expect(ref.current).toBe(screen.getByRole("button", { name: "Display options" }));
    rerender(<DisplayOptions ref={ref} inline toggles={toggles} />);
    expect(ref.current).toHaveClass("rounded-popover");
    expect(ref.current).toContainElement(screen.getByRole("switch", { name: "Show archived" }));
  });
});
