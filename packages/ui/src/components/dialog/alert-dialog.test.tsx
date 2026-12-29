import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { AlertDialog, Dialog } from "./dialog.js";
import { typedMatches } from "../../utils/typed-matches.js";
import { Button } from "../button/button.js";

beforeEach(() => vi.useFakeTimers({ toFake: ["requestAnimationFrame", "cancelAnimationFrame"] }));
afterEach(() => vi.useRealTimers());

const frames = () => act(() => vi.runAllTimersAsync());

describe("AlertDialog", () => {
  it("opens from its trigger, confirms and closes", async () => {
    const onConfirm = vi.fn();
    const onOpenChange = vi.fn();
    render(
      <AlertDialog
        trigger={<Button>Archive key</Button>}
        title="Archive production?"
        description="Apps that use it stop working."
        confirmLabel="Archive key"
        tone="warning"
        onConfirm={onConfirm}
        onOpenChange={onOpenChange}
      />,
    );
    await userEvent.click(screen.getByRole("button", { name: "Archive key" }));
    await frames();
    const dialog = screen.getByRole("alertdialog");
    expect(dialog).toHaveAccessibleDescription("Apps that use it stop working.");
    await userEvent.click(screen.getAllByRole("button", { name: "Archive key" }).at(-1)!);
    expect(onConfirm).toHaveBeenCalled();
    expect(onOpenChange).toHaveBeenLastCalledWith(false);
    await frames();
    expect(screen.queryByRole("alertdialog")).toBeNull();
  });

  it("waits for typed confirmation, then stays busy until the promise settles", async () => {
    let finish = () => {};
    const onConfirm = vi.fn(() => new Promise<void>((r) => (finish = r)));
    render(
      <AlertDialog
        defaultOpen
        title="Delete production?"
        description="This can't be undone."
        confirmLabel="Delete key"
        confirmText="production"
        onConfirm={onConfirm}
      />,
    );
    await frames();
    const confirm = screen.getByRole("button", { name: "Delete key" });
    expect(confirm).toHaveAttribute("aria-disabled", "true");
    expect(confirm).toHaveAccessibleDescription("Type production to confirm");
    const field = screen.getByRole("textbox", { name: "Type production to confirm" });
    expect(field).toHaveFocus();
    expect(screen.queryByRole("alert")).toBeNull();
    await userEvent.type(field, "Prod{Enter}");
    expect(onConfirm).not.toHaveBeenCalled();
    expect(screen.getByRole("alert")).toHaveTextContent("Enter it exactly as shown, capitals too");
    expect(field).toHaveFocus();
    await userEvent.clear(field);
    await userEvent.type(field, "production");
    expect(screen.queryByRole("alert")).toBeNull();
    await userEvent.type(field, "{Enter}");
    expect(onConfirm).toHaveBeenCalledTimes(1);
    expect(screen.getByRole("button", { name: "Delete key" })).toHaveAttribute("aria-busy", "true");
    await act(async () => finish());
    await frames();
    expect(screen.queryByRole("alertdialog")).toBeNull();
  });

  it("confirms once while busy and stays open for another try when the work fails", async () => {
    let fail = () => {};
    const onConfirm = vi.fn(() => new Promise<void>((_, reject) => (fail = () => reject(new Error("Couldn't reach the gateway.")))));
    render(
      <AlertDialog
        defaultOpen
        title="Delete production?"
        description="This can't be undone."
        confirmLabel="Delete key"
        confirmText="production"
        onConfirm={onConfirm}
      />,
    );
    await frames();
    const field = screen.getByRole("textbox", { name: "Type production to confirm" });
    await userEvent.type(field, "production{Enter}{Enter}");
    expect(onConfirm).toHaveBeenCalledTimes(1);
    await act(async () => fail());
    await frames();
    expect(screen.getByRole("alertdialog")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Delete key" })).not.toHaveAttribute("aria-busy", "true");
    await userEvent.type(field, "{Enter}");
    expect(onConfirm).toHaveBeenCalledTimes(2);
  });

  it("keeps a controlled state and renders inline with a custom cancel label", async () => {
    const onConfirm = vi.fn();
    const onOpenChange = vi.fn();
    const { rerender } = render(
      <AlertDialog
        open
        title="Remove member?"
        description="Lin loses access."
        confirmLabel="Remove"
        cancelLabel="Keep"
        tone="info"
        onConfirm={onConfirm}
        onOpenChange={onOpenChange}
      />,
    );
    await frames();
    await userEvent.click(screen.getByRole("button", { name: "Keep" }));
    expect(onOpenChange).toHaveBeenCalledWith(false);
    expect(screen.getByRole("alertdialog")).toBeInTheDocument();
    rerender(<AlertDialog inline title="Remove member?" description="Lin loses access." confirmLabel="Remove" onConfirm={onConfirm} />);
    expect(screen.getByRole("heading", { name: "Remove member?" })).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Remove" }));
    expect(onConfirm).toHaveBeenCalled();
    expect(screen.getByRole("button", { name: "Cancel" })).toBeInTheDocument();
  });
});

describe("Dialog inline and close", () => {
  it("renders in place with a heading, a description and a close button", () => {
    render(
      <Dialog inline size="sm" title="Create key" description="One sentence." footer={<Button>Create key</Button>}>
        <p>Body</p>
      </Dialog>,
    );
    expect(screen.getByRole("heading", { name: "Create key" })).toBeInTheDocument();
    expect(screen.getByText("One sentence.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Close" })).toBeInTheDocument();
  });

  it("hides its close button and closes from Dialog.Close", async () => {
    const onOpenChange = vi.fn();
    render(
      <Dialog
        defaultOpen
        hideClose
        title="Invite people"
        onOpenChange={onOpenChange}
        footer={
          <Dialog.Close>
            <Button>Done</Button>
          </Dialog.Close>
        }
      />,
    );
    expect(screen.queryByRole("button", { name: "Close" })).toBeNull();
    await frames();
    await userEvent.click(screen.getByRole("button", { name: "Done" }));
    expect(onOpenChange).toHaveBeenCalledWith(false);
  });
});

describe("AlertDialog confirmation by keyboard", () => {
  const typed = (onConfirm: () => void) =>
    render(
      <AlertDialog
        open
        title="Delete Northwind Labs?"
        description="Its projects, keys and logs are deleted after 30 days."
        confirmLabel="Delete organization"
        confirmText="Northwind Labs"
        onConfirm={onConfirm}
      />,
    );

  it("ignores the Enter that commits an input method's text, and confirms on the next Enter", async () => {
    const onConfirm = vi.fn();
    typed(onConfirm);
    await frames();
    const field = screen.getByRole("textbox", { name: "Type Northwind Labs to confirm" });
    fireEvent.change(field, { target: { value: "Northwind Labs" } });
    fireEvent.keyDown(field, { key: "Enter", isComposing: true });
    fireEvent.keyDown(field, { key: "Enter", keyCode: 229 });
    expect(onConfirm).not.toHaveBeenCalled();
    expect(screen.getByRole("alertdialog")).toBeInTheDocument();
    fireEvent.keyDown(field, { key: "Enter" });
    expect(onConfirm).toHaveBeenCalledTimes(1);
  });
});

describe("AlertDialog and the key that opened it", () => {
  it("takes no answer from an Enter that is still held down", async () => {
    for (const [tone, on] of [
      ["danger", "Cancel"],
      ["info", "Send invitation"],
    ] as const) {
      const onConfirm = vi.fn();
      const onOpenChange = vi.fn();
      const props = { title: "Send it again?", description: "The old link stops working.", confirmLabel: "Send invitation" };
      const { unmount } = render(<AlertDialog defaultOpen tone={tone} {...props} onConfirm={onConfirm} onOpenChange={onOpenChange} />);
      await frames();
      const button = screen.getByRole("button", { name: on });
      expect(button).toHaveFocus();
      expect(fireEvent.keyDown(button, { key: "Enter", repeat: true })).toBe(false);
      expect(fireEvent.keyDown(button, { key: "Enter" })).toBe(true);
      expect(onConfirm).not.toHaveBeenCalled();
      expect(onOpenChange).not.toHaveBeenCalled();
      unmount();
    }
  });
});

describe("AlertDialog tones", () => {
  it("starts on Cancel for danger and warning, and on the confirm for info", async () => {
    const props = {
      open: true,
      title: "Rotate the key?",
      description: "Applications need the new key.",
      confirmLabel: "Rotate key",
      onConfirm: () => undefined,
    };
    for (const [tone, focused] of [
      ["danger", "Cancel"],
      ["warning", "Cancel"],
      ["info", "Rotate key"],
    ] as const) {
      const { unmount } = render(<AlertDialog {...props} tone={tone} />);
      await frames();
      expect(screen.getByRole("button", { name: focused })).toHaveFocus();
      unmount();
    }
  });

  it("names the action on a danger button only when it destroys", () => {
    const props = { inline: true, title: "Disable this key?", description: "Requests with it fail.", confirmLabel: "Disable key", onConfirm: () => undefined };
    const { unmount } = render(<AlertDialog {...props} tone="warning" />);
    expect(screen.getByRole("button", { name: "Disable key" }).className).not.toMatch(/material-danger/);
    unmount();
    render(<AlertDialog {...props} tone="danger" />);
    expect(screen.getByRole("button", { name: "Disable key" }).className).toMatch(/material-danger/);
  });
});

describe("typedMatches", () => {
  it("counts as typed what only the keyboard made different, and nothing else", () => {
    for (const [typed, text] of [
      ["production ", "production"],
      ["Checkout assistant", "Checkout  assistant"],
      ["Lin\u2019s \u201cdraft\u201d", 'Lin\'s "draft"'],
      ["old \u2014 new", "old -- new"],
      ["\uff34\uff25\uff33\uff34", "TEST"],
      ["Pru\u0308fung", "Pr\u00fcfung"],
    ] as const)
      expect(typedMatches(typed, text), typed).toBe(true);
    for (const [typed, text] of [
      ["", "production"],
      ["Production", "production"],
      ["productio", "production"],
      ["check out", "checkout"],
    ] as const)
      expect(typedMatches(typed, text), typed).toBe(false);
  });
});

describe("AlertDialog with long content", () => {
  it("scrolls the title, description and field, and keeps the buttons outside the scroll", () => {
    render(
      <AlertDialog inline title="Delete this key?" description="Applications stop authenticating." confirmLabel="Delete key" onConfirm={() => undefined} />,
    );
    const heading = screen.getByRole("heading", { name: "Delete this key?" });
    const body = heading.closest("[data-dialog-body]");
    expect(body).toHaveClass("overflow-y-auto");
    expect(body).not.toContainElement(screen.getByRole("button", { name: "Delete key" }));
  });
});
