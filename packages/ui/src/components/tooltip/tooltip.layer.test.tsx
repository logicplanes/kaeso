import type { ReactNode } from "react";
import { describe, expect, it } from "vitest";
import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Tooltip } from "./tooltip.js";
import { TooltipProvider } from "./tooltip-provider.js";
import { Button } from "../button/button.js";
import { Dialog } from "../dialog/dialog.js";
import { Sheet } from "../sheet/sheet.js";
import { lazyModulesSettled } from "../../utils/lazy-module.js";

function layer(element: Element): number {
  for (let e: Element | null = element; e; e = e.parentElement) {
    const z = /(?:^|\s)z-(\d+)(?:\s|$)/.exec(e.getAttribute("class") ?? "");
    if (z) return Number(z[1]);
  }
  return 0;
}

describe("Tooltip over sheets and dialogs", () => {
  it.each([
    [
      "sheet",
      (body: ReactNode) => (
        <Sheet open title="Terraform">
          {body}
        </Sheet>
      ),
    ],
    [
      "dialog",
      (body: ReactNode) => (
        <Dialog open title="Rotate Terraform">
          {body}
        </Dialog>
      ),
    ],
  ])("shows a button's reason above the %s the button sits in", async (_, around) => {
    render(
      <TooltipProvider>
        {around(
          <Tooltip content="You need every right of the Admin role">
            <Button>Edit</Button>
          </Tooltip>,
        )}
      </TooltipProvider>,
    );
    await act(() => lazyModulesSettled());
    const edit = screen.getByRole("button", { name: "Edit" });
    // The dialog puts the focus there itself, which opens nothing; a person comes to it with Tab.
    await userEvent.tab();
    for (let i = 0; i < 5 && document.activeElement !== edit; i++) await userEvent.tab();
    expect(edit).toHaveFocus();
    const tip = await screen.findByRole("tooltip");
    expect(layer(tip.parentElement as Element)).toBeGreaterThan(layer(screen.getByRole("dialog")));
  });
});
