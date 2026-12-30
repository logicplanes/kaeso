import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ReactElement } from "react";
import { describe, expect, it } from "vitest";
import { hoverWithMouse } from "../../../test/hover.js";
import { icons } from "../../icons/vocabulary.js";
import { lazyModulesSettled } from "../../utils/lazy-module.js";
import { Button } from "../button/button.js";
import { Dialog } from "../dialog/dialog.js";
import { Menu } from "../menu/menu.js";
import { Popover } from "../popover/popover.js";
import { Select } from "../select/select.js";
import { TooltipProvider } from "./tooltip-provider.js";

// A button of an icon alone says its name in a tooltip.
const opener = <Button icon={icons.settings} aria-label="Open" />;
const control = () => screen.queryByRole("combobox", { hidden: true }) ?? screen.getByRole("button", { name: "Open", hidden: true });
const pass = (ms: number) => act(() => new Promise((resolve) => setTimeout(resolve, ms)));

const inside = async (name: string) => screen.findByRole("button", { name });
const CLOSING: Record<string, { ui: ReactElement; part: () => Promise<HTMLElement> }> = {
  "a menu": {
    ui: (
      <Menu>
        <Menu.Trigger>{opener}</Menu.Trigger>
        <Menu.Content>
          <Menu.Item>Settings</Menu.Item>
        </Menu.Content>
      </Menu>
    ),
    part: () => screen.findByRole("menuitem", { name: "Settings" }),
  },
  "a popover": {
    ui: (
      <Popover>
        <Popover.Trigger>{opener}</Popover.Trigger>
        <Popover.Content title="Filter">
          <Popover.Close>
            <button type="button">Apply</button>
          </Popover.Close>
        </Popover.Content>
      </Popover>
    ),
    part: () => inside("Apply"),
  },
  // It says in full what "+2" stands for.
  "a select": {
    ui: (
      <Select
        aria-label="Open"
        multiple
        defaultValue={["ok", "failed", "stopped"]}
        options={[
          { value: "ok", label: "Succeeded" },
          { value: "failed", label: "Failed" },
          { value: "stopped", label: "Stopped" },
        ]}
      />
    ),
    part: () => screen.findByRole("option", { name: "Failed" }),
  },
  "a dialog": {
    ui: (
      <Dialog trigger={opener} title="Rename key">
        <p>Body</p>
      </Dialog>
    ),
    part: () => screen.findByRole("button", { name: /Close|Cancel/ }),
  },
};

async function show(ui: ReactElement) {
  render(<TooltipProvider>{ui}</TooltipProvider>);
  await act(() => lazyModulesSettled());
}
// The press that opened it no longer counts once the pointer has gone, as on its way to an entry.
const leaves = () => fireEvent.pointerLeave(control(), { pointerType: "mouse" });
const tooltip = () => screen.findByRole("tooltip");
const gone = () => waitFor(() => expect(screen.queryByRole("tooltip")).toBeNull());

describe.each(Object.entries(CLOSING))("%s that closes and gives the focus back", (_, { ui, part }) => {
  /** The focus is back where it was, nothing says what that is, and whoever asks for it hears it as ever. */
  async function givesBack() {
    await waitFor(() => expect(control()).toHaveFocus());
    await pass(300);
    expect(screen.queryByRole("tooltip")).toBeNull();

    leaves();
    hoverWithMouse(control());
    expect(await tooltip()).toBeInTheDocument();
    fireEvent.mouseLeave(control());
    await gone();
    await userEvent.tab();
    await userEvent.tab({ shift: true });
    expect(control()).toHaveFocus();
    expect(await tooltip()).toBeInTheDocument();
  }

  it("brings no tooltip up after a press with the mouse in it", async () => {
    await show(ui);
    await userEvent.click(control());
    const inIt = await part();
    leaves();
    await userEvent.click(inIt);
    if (inIt.getAttribute("role") === "option") await userEvent.keyboard("{Escape}");
    await givesBack();
  });

  it("brings none up after Enter in it", async () => {
    await show(ui);
    await userEvent.tab();
    await userEvent.keyboard("{Enter}");
    const inIt = await part();
    leaves();
    act(() => inIt.focus());
    await userEvent.keyboard("{Enter}");
    if (inIt.getAttribute("role") === "option") await userEvent.keyboard("{Escape}");
    await givesBack();
  });

  it("brings none up after Escape", async () => {
    await show(ui);
    await userEvent.tab();
    await userEvent.keyboard("{Enter}");
    await part();
    leaves();
    await userEvent.keyboard("{Escape}");
    await givesBack();
  });
});
