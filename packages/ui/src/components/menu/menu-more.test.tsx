import { describe, expect, it, vi } from "vitest";
import { createRef } from "react";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Menu } from "./menu.js";

describe("Menu parts", () => {
  it("with closeOnClick, closes when a choice is made with Enter, and gives the focus back", async () => {
    const onValueChange = vi.fn();
    render(
      <Menu>
        <Menu.Trigger>
          <button>Theme</button>
        </Menu.Trigger>
        <Menu.Content>
          <Menu.RadioGroup value="light" onValueChange={onValueChange}>
            <Menu.RadioItem value="light" closeOnClick>
              Light
            </Menu.RadioItem>
            <Menu.RadioItem value="dark" closeOnClick>
              Dark
            </Menu.RadioItem>
          </Menu.RadioGroup>
        </Menu.Content>
      </Menu>,
    );
    screen.getByRole("button", { name: "Theme" }).focus();
    await userEvent.keyboard("{Enter}");
    await screen.findByRole("menuitemradio", { name: "Dark" });
    await userEvent.keyboard("{ArrowDown}{Enter}");
    expect(onValueChange).toHaveBeenCalledWith("dark");
    await waitFor(() => expect(screen.queryByRole("menu")).toBeNull());
    expect(screen.getByRole("button", { name: "Theme" })).toHaveFocus();
  });

  it("checks items, chooses radios, opens a submenu and shows a header", async () => {
    const onChecked = vi.fn();
    const onRadio = vi.fn();
    const onSub = vi.fn();
    const ref = createRef<HTMLDivElement>();
    render(
      <Menu>
        <Menu.Trigger>
          <button>Account</button>
        </Menu.Trigger>
        <Menu.Content ref={ref} header={<Menu.Header name="Ada Okafor" email="ada@example.com" avatar={<span>A</span>} />}>
          <Menu.CheckboxItem onCheckedChange={onChecked}>Compact rows</Menu.CheckboxItem>
          <Menu.Separator />
          <Menu.Group label="Theme">
            <Menu.RadioGroup defaultValue="system" onValueChange={onRadio}>
              <Menu.RadioItem value="system">System</Menu.RadioItem>
              <Menu.RadioItem value="dark">Dark</Menu.RadioItem>
            </Menu.RadioGroup>
          </Menu.Group>
          <Menu.Sub onOpenChange={onSub}>
            <Menu.SubTrigger>Language</Menu.SubTrigger>
            <Menu.SubContent>
              <Menu.Item>Deutsch</Menu.Item>
            </Menu.SubContent>
          </Menu.Sub>
        </Menu.Content>
      </Menu>,
    );
    await userEvent.click(screen.getByRole("button", { name: "Account" }));
    expect(await screen.findByText("ada@example.com")).toBeInTheDocument();
    expect(ref.current).not.toBeNull();
    await userEvent.click(screen.getByRole("menuitemcheckbox", { name: "Compact rows" }));
    expect(onChecked).toHaveBeenCalledWith(true);
    await userEvent.click(screen.getByRole("menuitemradio", { name: "Dark" }));
    expect(onRadio).toHaveBeenCalledWith("dark");
    expect(screen.getByRole("separator")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("menuitem", { name: "Language" }));
    expect(await screen.findByRole("menuitem", { name: "Deutsch" })).toBeInTheDocument();
    expect(onSub).toHaveBeenCalledWith(true);
  });

  it("hands focus back to the submenu's own trigger and sizes the submenu to it", async () => {
    const user = userEvent.setup();
    render(
      <Menu>
        <Menu.Trigger>
          <button style={{ boxSizing: "border-box", width: "96px" }}>Account</button>
        </Menu.Trigger>
        <Menu.Content>
          <Menu.Item>Profile</Menu.Item>
          <Menu.Sub>
            <Menu.SubTrigger ref={(el) => el?.setAttribute("style", "box-sizing: border-box; width: 248px")}>Language</Menu.SubTrigger>
            <Menu.SubContent width="trigger">
              <Menu.Item>Deutsch</Menu.Item>
            </Menu.SubContent>
          </Menu.Sub>
        </Menu.Content>
      </Menu>,
    );
    await user.click(screen.getByRole("button", { name: "Account" }));
    await screen.findByRole("menuitem", { name: "Language" });
    await user.keyboard("{ArrowDown}{ArrowDown}{ArrowRight}");
    const deutsch = await screen.findByRole("menuitem", { name: "Deutsch" });
    expect(deutsch).toHaveFocus();
    expect(screen.getByRole("menu", { name: "Language" }).style.getPropertyValue("--k-anchor-width")).toBe("248px");
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("menuitem", { name: "Deutsch" })).toBeNull());
    expect(screen.getByRole("menuitem", { name: "Profile" })).toBeInTheDocument();
    expect(screen.getByRole("menuitem", { name: "Language" })).toHaveFocus();
  });

  it("opens a context menu on a right click", async () => {
    const onOpenChange = vi.fn();
    render(
      <Menu openOn="context" onOpenChange={onOpenChange}>
        <Menu.Trigger>
          <div className="block">
            <div>Row</div>
          </div>
        </Menu.Trigger>
        <Menu.Content header={<span>production</span>} footer={<span>Right-click actions</span>}>
          <Menu.Item>Copy id</Menu.Item>
        </Menu.Content>
      </Menu>,
    );
    fireEvent.contextMenu(screen.getByText("Row"));
    expect(await screen.findByRole("menuitem", { name: "Copy id" })).toBeInTheDocument();
    expect(screen.getByText("Right-click actions")).toBeInTheDocument();
    expect(onOpenChange).toHaveBeenCalledWith(true, "trigger-press");
  });
});

describe("Menu part refs", () => {
  it("reach the separator, the header, and the context menu's trigger area", () => {
    const separator = createRef<HTMLDivElement>();
    const header = createRef<HTMLDivElement>();
    const area = createRef<HTMLDivElement>();
    render(
      <>
        <Menu.Separator ref={separator} />
        <Menu.Header ref={header} name="Ada Lovelace" email="owner@example.com" />
        <Menu openOn="context">
          <Menu.Trigger>
            <div ref={area}>
              <span>production</span>
            </div>
          </Menu.Trigger>
        </Menu>
      </>,
    );
    expect(separator.current).toBe(screen.getByRole("separator"));
    expect(header.current).toHaveTextContent("Ada Lovelaceowner@example.com");
    expect(area.current).toContainElement(screen.getByText("production"));
  });
});

describe("Menu in its place", () => {
  it("stands open without taking the focus, and stays when an entry is chosen", async () => {
    render(
      <>
        <input aria-label="Search" />
        <Menu inline>
          <Menu.Trigger>
            <button>Key actions</button>
          </Menu.Trigger>
          <Menu.Content header={<Menu.Header name="checkout-web" />}>
            <Menu.Item>Rename</Menu.Item>
          </Menu.Content>
        </Menu>
      </>,
    );
    const search = screen.getByRole("textbox", { name: "Search" });
    search.focus();
    const rename = await screen.findByRole("menuitem", { name: "Rename" });
    expect(screen.getByRole("menu").closest("[data-base-ui-portal]")).toBeNull();
    await new Promise((done) => requestAnimationFrame(done));
    expect(search).toHaveFocus();
    await userEvent.click(rename);
    expect(screen.getByRole("menuitem", { name: "Rename" })).toBeInTheDocument();
  });
});
