import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ReactElement } from "react";
import { describe, expect, it, vi } from "vitest";
import { hoverWithMouse } from "../../../test/hover.js";
import { lazyModulesSettled } from "../../utils/lazy-module.js";
import { Badge } from "../badge/badge.js";
import { Button } from "../button/button.js";
import { TooltipProvider } from "./tooltip-provider.js";
import { Tooltip } from "./tooltip.js";

const REASON = "You need the right to change keys";

async function show(ui: ReactElement) {
  render(
    <TooltipProvider>
      {ui}
      <button type="button">Elsewhere</button>
    </TooltipProvider>,
  );
  await act(() => lazyModulesSettled());
}

// A finger's pointer comes and leaves with the press; only then the click follows.
function tap(el: Element) {
  fireEvent.pointerEnter(el, { pointerType: "touch" });
  fireEvent.pointerDown(el, { pointerType: "touch" });
  fireEvent.pointerUp(el, { pointerType: "touch" });
  fireEvent.pointerLeave(el, { pointerType: "touch" });
  fireEvent.mouseEnter(el);
  fireEvent.mouseDown(el);
  fireEvent.mouseUp(el);
  fireEvent.click(el);
}

const closed = () => waitFor(() => expect(screen.queryByRole("tooltip")).not.toBeInTheDocument());

describe("a press on what only says something", () => {
  it("shows a finger why a button is off, and a second press or one elsewhere closes it", async () => {
    await show(
      <Button disabled disabledReason={REASON}>
        Rotate
      </Button>,
    );
    const button = screen.getByRole("button", { name: "Rotate" });
    tap(button);
    expect(await screen.findByRole("tooltip")).toHaveTextContent(REASON);
    tap(button);
    await closed();
    tap(button);
    expect(await screen.findByRole("tooltip")).toHaveTextContent(REASON);
    tap(screen.getByRole("button", { name: "Elsewhere" }));
    await closed();
  });

  it("shows the reason at once to a mouse that presses before the delay is over, and keeps it while the pointer stays", async () => {
    await show(
      <Button disabled disabledReason={REASON}>
        Rotate
      </Button>,
    );
    const button = screen.getByRole("button", { name: "Rotate" });
    hoverWithMouse(button);
    fireEvent.pointerDown(button, { pointerType: "mouse" });
    fireEvent.click(button);
    expect(screen.getByRole("tooltip")).toHaveTextContent(REASON);
    fireEvent.pointerDown(button, { pointerType: "mouse" });
    fireEvent.click(button);
    await act(() => new Promise((r) => setTimeout(r, 50)));
    expect(screen.getByRole("tooltip")).toHaveTextContent(REASON);
  });

  it("brings the reason back by Enter after Escape", async () => {
    const user = userEvent.setup();
    await show(
      <Button disabled disabledReason={REASON}>
        Rotate
      </Button>,
    );
    await user.tab();
    expect(await screen.findByRole("tooltip")).toHaveTextContent(REASON);
    await user.keyboard("{Escape}");
    await closed();
    await user.keyboard("{Enter}");
    expect(await screen.findByRole("tooltip")).toHaveTextContent(REASON);
  });

  it("opens on a badge with a reason, but not where the badge's row opens something", async () => {
    const onClick = vi.fn();
    const hint = (name: string) => (
      <Tooltip content="Refuses requests once it is used up.">
        <Badge tabIndex={0}>{name}</Badge>
      </Tooltip>
    );
    await show(
      <>
        {hint("Hard")}
        <div style={{ cursor: "pointer" }} onClick={onClick}>
          {hint("Soft")}
        </div>
      </>,
    );
    tap(screen.getByText("Soft"));
    expect(onClick).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole("tooltip")).toBeNull();
    tap(screen.getByText("Hard"));
    expect(await screen.findByRole("tooltip")).toHaveTextContent("Refuses requests once it is used up.");
  });

  it("goes when a finger presses the tooltip itself, stays for a mouse, and tells the row it stands in neither", async () => {
    const onClick = vi.fn();
    await show(
      <div onClick={onClick}>
        <Tooltip content="Refuses requests once it is used up.">
          <Badge tabIndex={0}>Hard</Badge>
        </Tooltip>
      </div>,
    );
    tap(screen.getByText("Hard"));
    const tip = await screen.findByRole("tooltip");
    onClick.mockClear();
    fireEvent.pointerDown(tip, { pointerType: "mouse" });
    fireEvent.click(tip);
    expect(tip).toBeInTheDocument();
    tap(tip);
    await closed();
    expect(onClick).not.toHaveBeenCalled();
  });

  it("stays closed on a control that is on: the finger gets what the control does", async () => {
    const onClick = vi.fn();
    await show(
      <Tooltip content="Every row with every column">
        <Button onClick={onClick}>Download CSV</Button>
      </Tooltip>,
    );
    tap(screen.getByRole("button", { name: "Download CSV" }));
    expect(onClick).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole("tooltip")).toBeNull();
  });
});
