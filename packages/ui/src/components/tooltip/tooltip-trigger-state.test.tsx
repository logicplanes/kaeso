import { describe, expect, it } from "vitest";
import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Tooltip } from "./tooltip.js";
import { TooltipProvider } from "./tooltip-provider.js";
import { Button } from "../button/button.js";
import { Menu } from "../menu/menu.js";
import { icons } from "../../icons/vocabulary.js";
import { lazyModulesSettled } from "../../utils/lazy-module.js";

const settled = () => act(() => lazyModulesSettled());

describe("a tooltip's trigger", () => {
  it("keeps its own look while the tooltip shows, so a focused icon button never turns to its pressed fill", async () => {
    render(
      <TooltipProvider>
        <Button variant="ghost" icon={icons.more} aria-label="More actions" />
      </TooltipProvider>,
    );
    await settled();
    await userEvent.tab();
    const trigger = screen.getByRole("button", { name: "More actions" });
    expect(trigger).toHaveFocus();
    expect(await screen.findByRole("tooltip")).toHaveTextContent("More actions");
    expect(trigger).not.toHaveAttribute("data-popup-open");
  });

  it("keeps the open state of a menu it names", async () => {
    const user = userEvent.setup();
    render(
      <TooltipProvider>
        <Menu>
          <Menu.Trigger>
            <Button variant="ghost" icon={icons.more} aria-label="Row actions" />
          </Menu.Trigger>
          <Menu.Content>
            <Menu.Item>Rename</Menu.Item>
          </Menu.Content>
        </Menu>
      </TooltipProvider>,
    );
    await settled();
    const trigger = screen.getByRole("button", { name: "Row actions" });
    await user.click(trigger);
    expect(await screen.findByRole("menuitem", { name: "Rename" })).toBeVisible();
    expect(trigger).toHaveAttribute("data-popup-open");
  });

  it("stays away after its button opened a menu, until the focus or the pointer has been elsewhere", async () => {
    const user = userEvent.setup();
    render(
      <TooltipProvider delay={0}>
        <Menu>
          <Menu.Trigger>
            <Button variant="ghost" icon={icons.more} aria-label="Row actions" />
          </Menu.Trigger>
          <Menu.Content>
            <Menu.Item>Rename</Menu.Item>
          </Menu.Content>
        </Menu>
        <button type="button">Next</button>
      </TooltipProvider>,
    );
    await settled();
    await user.tab();
    expect(await screen.findByRole("tooltip")).toHaveTextContent("Row actions");
    await user.keyboard("{Enter}");
    expect(await screen.findByRole("menuitem", { name: "Rename" })).toBeVisible();
    await user.keyboard("{Escape}");
    expect(screen.getByRole("button", { name: "Row actions" })).toHaveFocus();
    await act(() => new Promise((r) => setTimeout(r, 50)));
    expect(screen.queryByRole("tooltip")).toBeNull();
    await user.tab();
    await user.tab({ shift: true });
    expect(await screen.findByRole("tooltip")).toHaveTextContent("Row actions");
  });

  it("shows a pill button's cut label without marking the button open", async () => {
    render(
      <TooltipProvider>
        <Tooltip content="Checkout assistant" open>
          <Button>Checkout assistant</Button>
        </Tooltip>
      </TooltipProvider>,
    );
    await settled();
    expect(await screen.findByRole("tooltip")).toHaveTextContent("Checkout assistant");
    expect(screen.getByRole("button", { name: "Checkout assistant" })).not.toHaveAttribute("data-popup-open");
  });
});
