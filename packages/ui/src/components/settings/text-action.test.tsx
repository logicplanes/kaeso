import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { icons } from "../../icons/vocabulary.js";
import { TextAction } from "./text-action.js";

describe("TextAction", () => {
  it("acts on a press, takes the size of the text around it and submits no form", async () => {
    const onClick = vi.fn();
    render(<TextAction onClick={onClick}>Check now</TextAction>);
    const action = screen.getByRole("button", { name: "Check now" });
    expect(action).toHaveAttribute("type", "button");
    expect(action.className).not.toMatch(/text-(body|small)/);
    await userEvent.click(action);
    expect(onClick).toHaveBeenCalledOnce();
  });

  it("keeps the focus and its words while it is being done, and does nothing twice", async () => {
    const onClick = vi.fn();
    const { rerender } = render(<TextAction onClick={onClick}>Check now</TextAction>);
    const action = screen.getByRole("button", { name: "Check now" });
    action.focus();
    rerender(
      <TextAction onClick={onClick} loading>
        Check now
      </TextAction>,
    );
    expect(action).toHaveFocus();
    expect(action).toHaveAttribute("aria-busy", "true");
    await userEvent.click(action);
    expect(onClick).not.toHaveBeenCalled();
  });

  it("shows with an icon that it opens something", () => {
    render(
      <TextAction trailingIcon={icons.chevronDown} aria-expanded={false}>
        Details
      </TextAction>,
    );
    expect(screen.getByRole("button", { name: "Details", expanded: false }).querySelector("svg")).not.toBeNull();
  });
});
