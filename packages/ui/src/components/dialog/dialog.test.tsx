import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { AlertDialog, Dialog, LayerDialog } from "./dialog.js";
import { StepDialog, useStepDialog } from "./step-dialog.js";
import { Button } from "../button/button.js";
import { icons } from "../../icons/vocabulary.js";
import { List } from "../list/list.js";
import { TagInput } from "../input/tag-input.js";
import { Combobox } from "../combobox/combobox.js";
import { createRef, useState } from "react";
import { phone } from "../../../test/phone.js";
import { readFileSync } from "node:fs";
import { join } from "node:path";

beforeEach(() => vi.useFakeTimers({ toFake: ["requestAnimationFrame", "cancelAnimationFrame"] }));
afterEach(() => vi.useRealTimers());

const frames = () => act(() => vi.runAllTimersAsync());

function OpenedFromOutside() {
  const [open, setOpen] = useState(false);
  return (
    <>
      <Button onClick={() => setOpen(true)}>Rename key</Button>
      <Dialog open={open} onOpenChange={setOpen} title="Rename key">
        <input aria-label="Name" autoFocus />
      </Dialog>
    </>
  );
}

const QUESTION = {
  title: "Close without saving?",
  description: "What you entered here is lost.",
  confirmLabel: "Close without saving",
  cancelLabel: "Go back",
};

describe("Dialog", () => {
  it("opens from its trigger, closes with Escape and returns focus", async () => {
    render(
      <Dialog trigger={<Button>Create key</Button>} title="Create key" description="Applications use a key to call the gateway.">
        <p>Body</p>
      </Dialog>,
    );
    const trigger = screen.getByRole("button", { name: "Create key" });
    await userEvent.click(trigger);
    await frames();
    const dialog = screen.getByRole("dialog");
    expect(dialog).toHaveAccessibleName("Create key");
    await userEvent.keyboard("{Escape}");
    await frames();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(trigger).toHaveFocus();
  });
  it("asks before Escape or the close circle loses what was entered, and lets Cancel close at once", async () => {
    const onOpenChange = vi.fn();
    const dialog = (unsaved: boolean) => (
      <Dialog
        open
        onOpenChange={onOpenChange}
        unsaved={unsaved ? QUESTION : undefined}
        title="Edit role"
        footer={
          <Dialog.Close>
            <Button>Cancel</Button>
          </Dialog.Close>
        }
      >
        <input aria-label="Name" />
      </Dialog>
    );
    const { rerender } = render(dialog(true));
    await frames();
    await userEvent.keyboard("{Escape}");
    await frames();
    expect(screen.getByRole("alertdialog", { name: "Close without saving?" })).toHaveAccessibleDescription("What you entered here is lost.");
    await userEvent.keyboard("{Escape}");
    await frames();
    expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Close" }));
    await frames();
    await userEvent.click(screen.getByRole("button", { name: "Go back" }));
    await frames();
    expect(onOpenChange).not.toHaveBeenCalled();
    await userEvent.keyboard("{Escape}");
    await frames();
    await userEvent.click(screen.getByRole("button", { name: "Close without saving" }));
    expect(onOpenChange).toHaveBeenCalledExactlyOnceWith(false);
    await frames();
    await userEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(onOpenChange).toHaveBeenCalledTimes(2);
    rerender(dialog(false));
    await userEvent.keyboard("{Escape}");
    expect(onOpenChange).toHaveBeenCalledTimes(3);
  });
  it("closes a dialog that keeps its own state once the question is answered", async () => {
    render(
      <Dialog defaultOpen unsaved={QUESTION} title="Edit role">
        <input aria-label="Name" />
      </Dialog>,
    );
    await frames();
    await userEvent.keyboard("{Escape}");
    await frames();
    await userEvent.click(screen.getByRole("button", { name: "Close without saving" }));
    await frames();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });
  it("opens on its first field", async () => {
    render(
      <Dialog defaultOpen title="Rename" footer={<Button variant="primary">Save</Button>}>
        <p>Applications use the name in logs.</p>
        <input aria-label="Name" />
      </Dialog>,
    );
    await frames();
    expect(screen.getByRole("textbox", { name: "Name" })).toHaveFocus();
  });
  it.each([
    [
      "on its primary action when it has no field",
      <Button key="d" variant="primary">
        Done
      </Button>,
      "Done",
    ],
    [
      "on the safe action when the primary one destroys",
      <Button key="d" variant="danger">
        Delete key
      </Button>,
      "Cancel",
    ],
    [
      "on the safe action when the primary one is unavailable",
      <Button key="d" variant="primary" disabled disabledReason="Copy the key first">
        Done
      </Button>,
      "Cancel",
    ],
  ])("opens %s, never on the dialog box", async (_, primary, name) => {
    render(
      <Dialog
        defaultOpen
        title="Key created"
        footer={
          <>
            <Button>Cancel</Button>
            {primary}
          </>
        }
      >
        <p>The key is shown once.</p>
        <Button>Copy key</Button>
      </Dialog>,
    );
    await frames();
    expect(screen.getByRole("button", { name })).toHaveFocus();
  });
  it("without a field or a footer, opens on its first control, and on the dialog itself when it has none", async () => {
    const { unmount } = render(
      <Dialog defaultOpen title="Key created">
        <p>The key is shown once.</p>
        <Button>Copy key</Button>
      </Dialog>,
    );
    await frames();
    expect(screen.getByRole("button", { name: "Copy key" })).toHaveFocus();
    unmount();
    render(
      <Dialog defaultOpen title="Keyboard shortcuts">
        <p>Search and commands</p>
      </Dialog>,
    );
    await frames();
    expect(screen.getByRole("dialog", { name: "Keyboard shortcuts" })).toHaveFocus();
  });
  it("prefers the control marked data-autofocus over the first field", async () => {
    render(
      <Dialog defaultOpen title="Rename">
        <input aria-label="Name" />
        <input aria-label="Description" data-autofocus />
      </Dialog>,
    );
    await frames();
    expect(screen.getByRole("textbox", { name: "Description" })).toHaveFocus();
  });
  it("opens on the dialog itself where answers of one weight stand behind a link, so none is picked", async () => {
    render(
      <Dialog
        open
        title="Send a report?"
        footer={
          <>
            <a href="https://docs.example.com">What's sent</a>
            <Button>Don't send</Button>
            <Button>Send the report</Button>
          </>
        }
      >
        <p>Once a day.</p>
      </Dialog>,
    );
    await frames();
    expect(screen.getByRole("dialog", { name: "Send a report?" })).toHaveFocus();
  });

  it("leaves the focus to a field that takes it itself just before the dialog would give it", async () => {
    // Base UI looks where the focus is in a layout effect and asks for the first control in a microtask; in between, the field.
    const ask = globalThis.queueMicrotask;
    const between = vi.spyOn(globalThis, "queueMicrotask").mockImplementationOnce((answer) => {
      ask(() => {
        screen.getByRole("textbox", { name: "Address" }).focus();
        answer();
      });
    });
    render(
      <Dialog defaultOpen title="Invite">
        <button type="button">Paste a list</button>
        <input aria-label="Name" onFocus={(e) => e.currentTarget.blur()} />
        <input aria-label="Address" />
      </Dialog>,
    );
    await frames();
    between.mockRestore();
    expect(screen.getByRole("textbox", { name: "Address" })).toHaveFocus();
  });
  it("opens at its top in a low window: its first field takes the focus without being scrolled to", async () => {
    const focus = vi.spyOn(HTMLElement.prototype, "focus");
    render(
      <Dialog defaultOpen title="Delete organization?">
        <p>Every API key stops working.</p>
        <input aria-label="Name" />
      </Dialog>,
    );
    await frames();
    const name = screen.getByRole("textbox", { name: "Name" });
    expect(name).toHaveFocus();
    const calls = focus.mock.calls.filter((_, i) => focus.mock.contexts[i] === name);
    expect(calls).toEqual([[{ preventScroll: true }]]);
    focus.mockRestore();
  });
  describe("on a touch screen", () => {
    afterEach(() => vi.restoreAllMocks());
    it("takes the focus itself where a field would bring the keyboard up, and leaves it to a field on a computer", async () => {
      const Rename = () => (
        <Dialog defaultOpen title="Rename">
          <input aria-label="Name" />
        </Dialog>
      );
      const { unmount } = render(<Rename />);
      await frames();
      expect(screen.getByRole("textbox", { name: "Name" })).toHaveFocus();
      unmount();
      phone();
      render(<Rename />);
      await frames();
      expect(screen.getByRole("dialog", { name: "Rename" })).toHaveFocus();
    });
    it("still starts on a first control that is no field to type in", async () => {
      phone();
      render(
        <Dialog defaultOpen title="Alerts">
          <input type="checkbox" aria-label="Email" />
          <input aria-label="Address" />
        </Dialog>,
      );
      await frames();
      expect(screen.getByRole("checkbox", { name: "Email" })).toHaveFocus();
    });
    it("is inert while its content arrives, so a field with autoFocus can't bring the keyboard up", async () => {
      phone();
      const arrived = vi.fn();
      const Field = () => <input aria-label="Name" ref={(el) => void (el && arrived(!!el.closest("[inert]")))} />;
      render(
        <Dialog defaultOpen title="Rename">
          <Field />
        </Dialog>,
      );
      await frames();
      expect(arrived.mock.calls[0]).toEqual([true]);
      expect(screen.getByRole("textbox", { name: "Name" }).closest("[inert]")).toBeNull();
    });
    it("keeps the keyboard away from the next step too", async () => {
      phone();
      const steps = ["Name", "Address"].map((n) => ({ id: n, title: n, content: <input aria-label={n} /> }));
      render(<StepDialog open onOpenChange={() => {}} title="Invite" steps={steps} submitLabel="Invite" onSubmit={() => {}} />);
      await frames();
      await userEvent.click(screen.getByRole("button", { name: "Continue" }));
      expect(screen.getByRole("textbox", { name: "Address" })).toBeVisible();
      expect(screen.getByRole("dialog")).toHaveFocus();
    });
    it("asks for the word to type with the focus on Cancel", async () => {
      phone();
      render(<AlertDialog defaultOpen title="Delete?" description="It is gone then." confirmLabel="Delete" confirmText="acme" onConfirm={() => {}} />);
      await frames();
      expect(screen.getByRole("button", { name: "Cancel" })).toHaveFocus();
    });
  });
  it("opened from a button outside it, gives the focus back to that button when it closes", async () => {
    render(<OpenedFromOutside />);
    const opener = screen.getByRole("button", { name: "Rename key" });
    await userEvent.click(opener);
    await frames();
    expect(screen.getByRole("dialog")).toBeInTheDocument();
    expect(screen.getByRole("textbox", { name: "Name" })).toHaveFocus();
    await userEvent.keyboard("{Escape}");
    await frames();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(opener).toHaveFocus();
  });
  it("closing after another dialog opened leaves the focus and the search in the new one", async () => {
    function RenameThenAddOwner() {
      const [renaming, setRenaming] = useState(false);
      const [adding, setAdding] = useState(false);
      return (
        <>
          <Button onClick={() => setRenaming(true)}>Rename</Button>
          <Button onClick={() => setAdding(true)}>Add owner</Button>
          <Dialog open={renaming} onOpenChange={setRenaming} title="Rename the organization">
            <Button onClick={() => setRenaming(false)}>Save name</Button>
          </Dialog>
          <Dialog open={adding} onOpenChange={setAdding} title="Add an owner">
            <Combobox label="User" options={[{ value: "usr_lin", label: "Lin Park" }]} />
          </Dialog>
        </>
      );
    }
    let finishClosing = () => undefined as void;
    const closing = { finished: new Promise<void>((resolve) => (finishClosing = resolve)) } as unknown as Animation;
    const animations = vi.spyOn(Element.prototype, "getAnimations").mockImplementation(function (this: Element) {
      return this.closest("[data-ending-style]") ? [closing] : [];
    });
    render(<RenameThenAddOwner />);
    await userEvent.click(screen.getByRole("button", { name: "Rename" }));
    await frames();
    await userEvent.click(screen.getByRole("button", { name: "Save name" }));
    await userEvent.click(screen.getByRole("button", { name: "Add owner" }));
    await frames();
    const search = screen.getByRole("combobox", { name: "User" });
    await userEvent.type(search, "Lin");
    expect(screen.getByRole("dialog", { name: "Rename the organization", hidden: true })).toBeInTheDocument();
    finishClosing();
    await frames();
    animations.mockRestore();
    expect(screen.queryByRole("dialog", { name: "Rename the organization" })).not.toBeInTheDocument();
    expect(search).toHaveFocus();
    expect(search).toHaveValue("Lin");
    expect(screen.getByRole("option", { name: "Lin Park" })).toBeVisible();
  });
  it("⌘Enter submits", async () => {
    const onSubmit = vi.fn();
    render(
      <Dialog defaultOpen title="Rename" onSubmit={onSubmit}>
        <input aria-label="Name" />
      </Dialog>,
    );
    await frames();
    expect(screen.getByRole("dialog")).toBeInTheDocument();
    await userEvent.keyboard("{Meta>}{Enter}{/Meta}");
    expect(onSubmit).toHaveBeenCalledOnce();
  });
  it("Enter in a single-line field submits, like a form", async () => {
    const onSubmit = vi.fn();
    render(
      <Dialog defaultOpen title="Sign in again to continue" onSubmit={onSubmit}>
        <input aria-label="Password" type="password" />
      </Dialog>,
    );
    await frames();
    await userEvent.type(screen.getByLabelText("Password"), "correct horse{Enter}");
    expect(onSubmit).toHaveBeenCalledOnce();
  });
  it("Enter keeps its own meaning in a text area, a combobox, a search field, on a button and while an input method composes", async () => {
    const onSubmit = vi.fn();
    render(
      <Dialog defaultOpen title="Edit prompt" onSubmit={onSubmit}>
        <textarea aria-label="Prompt" />
        <input aria-label="Model" role="combobox" />
        <input aria-label="Name" />
        <input aria-label="Search models" type="search" />
        <input aria-label="Tag" onKeyDown={(e) => e.key === "Enter" && e.preventDefault()} />
        <input aria-label="Notify" type="checkbox" />
        <button type="button">Preview</button>
      </Dialog>,
    );
    await frames();
    await userEvent.type(screen.getByLabelText("Prompt"), "one{Enter}two");
    expect(screen.getByLabelText("Prompt")).toHaveValue("one\ntwo");
    await userEvent.type(screen.getByRole("combobox", { name: "Model" }), "{Enter}");
    await userEvent.type(screen.getByLabelText("Tag"), "eu{Enter}");
    screen.getByLabelText("Notify").focus();
    await userEvent.keyboard("{Enter}");
    screen.getByRole("button", { name: "Preview" }).focus();
    await userEvent.keyboard("{Enter}");
    await userEvent.type(screen.getByRole("searchbox", { name: "Search models" }), "gpt{Enter}");
    const field = screen.getByRole("textbox", { name: "Name" });
    fireEvent.keyDown(field, { key: "Enter", isComposing: true });
    fireEvent.keyDown(field, { key: "Enter", keyCode: 229 });
    expect(onSubmit).not.toHaveBeenCalled();
    fireEvent.keyDown(field, { key: "Enter", keyCode: 13 });
    expect(onSubmit).toHaveBeenCalledOnce();
    onSubmit.mockClear();
    await userEvent.type(screen.getByLabelText("Prompt"), "{Control>}{Enter}{/Control}");
    expect(onSubmit).toHaveBeenCalledOnce();
  });
  it("⌘Enter submits from a control that handles Enter itself", async () => {
    const onSubmit = vi.fn();
    render(
      <Dialog defaultOpen title="Edit limit" onSubmit={onSubmit}>
        <button type="button" role="switch" aria-checked="false" onKeyDown={(e) => e.key === "Enter" && e.preventDefault()}>
          Hard limit
        </button>
      </Dialog>,
    );
    await frames();
    screen.getByRole("switch").focus();
    await userEvent.keyboard("{Enter}");
    expect(onSubmit).not.toHaveBeenCalled();
    await userEvent.keyboard("{Meta>}{Enter}{/Meta}");
    expect(onSubmit).toHaveBeenCalledOnce();
  });
  it("Enter does nothing while the dialog is busy", async () => {
    const onSubmit = vi.fn();
    render(
      <Dialog defaultOpen busy title="Rename project" onSubmit={onSubmit}>
        <input aria-label="Name" />
      </Dialog>,
    );
    await frames();
    await userEvent.type(screen.getByLabelText("Name"), "Atlas{Enter}");
    expect(onSubmit).not.toHaveBeenCalled();
  });
});

type View = "search" | "review" | "custom" | "all";

function AddModels({ onSubmit, onOpenChange }: { onSubmit: (view: View) => void; onOpenChange?: (open: boolean) => void }) {
  const [view, setView] = useState<View>("search");
  const [model, setModel] = useState("");
  const search = {
    title: "Add models",
    content: (
      <>
        <input aria-label="Search models" data-autofocus />
        <List
          aria-label="Models in KPMR"
          items={[
            { id: "gpt-5-mini", title: "gpt-5-mini" },
            { id: "claude-haiku-4-5", title: "claude-haiku-4-5" },
          ]}
          onOpen={(item) => {
            setModel(item.id);
            setView("review");
          }}
        />
        <Button variant="link" onClick={() => setView("custom")}>
          Add a custom model
        </Button>
      </>
    ),
    footer: (
      <>
        <Button onClick={() => setView("all")}>Add every current model</Button>
        <Button variant="primary">Add models</Button>
      </>
    ),
  };
  const layers = {
    review: { title: `Review ${model}`, content: <input aria-label="Input price" />, footer: <Button variant="primary">Add model</Button> },
    custom: { title: "Add a custom model", content: <input aria-label="Model id" />, footer: <Button variant="primary">Continue</Button> },
    all: { title: "Add every current model", content: <p>Skips models already here.</p> },
  };
  return (
    <LayerDialog
      trigger={<Button>New models</Button>}
      onOpenChange={(o) => {
        if (!o) setView("search");
        onOpenChange?.(o);
      }}
      layer={view === "search" ? 0 : 1}
      onLayerChange={(l) => l === 0 && setView("search")}
      onSubmit={() => onSubmit(view)}
      layers={view === "search" ? [search] : [search, layers[view]]}
    />
  );
}

async function openAddModels(onSubmit: (view: View) => void = () => undefined) {
  render(<AddModels onSubmit={onSubmit} />);
  await userEvent.click(screen.getByRole("button", { name: "New models" }));
  await frames();
  expect(screen.getByRole("textbox", { name: "Search models" })).toHaveFocus();
}

const submit = () => userEvent.keyboard("{Meta>}{Enter}{/Meta}");

function TwoFactor() {
  const [codes, setCodes] = useState(false);
  return (
    <Dialog open title={codes ? "Store your recovery codes" : "Set up two-factor authentication"}>
      {codes ? (
        <input type="checkbox" aria-label="I stored these codes" />
      ) : (
        <button type="button" onClick={() => setCodes(true)}>
          Turn on
        </button>
      )}
    </Dialog>
  );
}

describe("Dialog content that changes", () => {
  it("keeps the same dialog and moves the focus into the new content when the focused control goes away", async () => {
    render(<TwoFactor />);
    await frames();
    const dialog = screen.getByRole("dialog");
    await userEvent.click(screen.getByRole("button", { name: "Turn on" }));
    await frames();
    expect(screen.getByRole("dialog")).toBe(dialog);
    expect(dialog).toHaveAccessibleName("Store your recovery codes");
    expect(screen.getByRole("checkbox", { name: "I stored these codes" })).toHaveFocus();
  });
  it("leaves the focus where it is while it stays in the dialog", async () => {
    function Growing() {
      const [more, setMore] = useState(false);
      return (
        <Dialog open title="Invite member">
          <button type="button" onClick={() => setMore(true)}>
            Add projects
          </button>
          {more && <input aria-label="Project" />}
        </Dialog>
      );
    }
    render(<Growing />);
    await frames();
    await userEvent.click(screen.getByRole("button", { name: "Add projects" }));
    expect(screen.getByRole("button", { name: "Add projects" })).toHaveFocus();
  });
});

describe("where the focus goes when a dialog opens", () => {
  const field = <input aria-label="Name" />;
  it("stays in the one that takes another's place, and goes back to what opened the first", async () => {
    function Limits() {
      const [shown, setShown] = useState<"no" | "loading" | "form">("no");
      return (
        <>
          <Button onClick={() => setShown("loading")}>Agent protection</Button>
          <button type="button" data-testid="loaded" onClick={() => setShown("form")} />
          {shown !== "no" && (
            <Dialog key={shown} open onOpenChange={() => setShown("no")} title="Agent protection" footer={shown === "form" && <Button>Save</Button>}>
              {shown === "form" && field}
            </Dialog>
          )}
        </>
      );
    }
    render(<Limits />);
    await userEvent.click(screen.getByRole("button", { name: "Agent protection" }));
    await frames();
    expect(screen.getByRole("dialog")).toHaveFocus();
    fireEvent.click(screen.getByTestId("loaded"));
    await frames();
    expect(screen.getByRole("textbox", { name: "Name" })).toHaveFocus();
    await userEvent.keyboard("{Escape}");
    await frames();
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(screen.getByRole("button", { name: "Agent protection" })).toHaveFocus();
  });
  it("follows to the first field once it has loaded, unless somebody has pressed a key by then", async () => {
    const dialog = (loaded: boolean) => (
      <Dialog open title="Choose guardrails" submitLabel="Save" onSubmit={() => undefined}>
        {loaded && field}
      </Dialog>
    );
    const { rerender, unmount } = render(dialog(false));
    await frames();
    expect(screen.getByRole("button", { name: "Save" })).toHaveFocus();
    rerender(dialog(true));
    expect(screen.getByRole("textbox", { name: "Name" })).toHaveFocus();
    unmount();
    const second = render(dialog(false));
    await frames();
    await userEvent.tab({ shift: true });
    await userEvent.tab();
    second.rerender(dialog(true));
    expect(screen.getByRole("button", { name: "Save" })).toHaveFocus();
  });
});

it("opens on a button without its tooltip, so one Escape closes it", async () => {
  function ToRead() {
    const [open, setOpen] = useState(true);
    return (
      <Dialog open={open} onOpenChange={setOpen} title="Connect a coding tool">
        <Button icon={icons.copy} aria-label="Copy the command" />
      </Dialog>
    );
  }
  render(<ToRead />);
  await frames();
  expect(screen.getByRole("button", { name: "Copy the command" })).toHaveFocus();
  await userEvent.keyboard("{Escape}");
  await frames();
  expect(screen.queryByRole("dialog")).toBeNull();
});

describe("a dialog that sends one thing", () => {
  it("has Cancel and the button that names it, with Enter for the same, and closes at once with Cancel", async () => {
    const onSubmit = vi.fn();
    const onOpenChange = vi.fn();
    render(
      <Dialog open title="Remove price?" tone="danger" submitLabel="Remove price" onSubmit={onSubmit} onOpenChange={onOpenChange} unsaved={QUESTION}>
        <input aria-label="Starts" />
      </Dialog>,
    );
    await frames();
    await userEvent.keyboard("{Enter}");
    await userEvent.click(screen.getByRole("button", { name: "Remove price" }));
    expect(onSubmit).toHaveBeenCalledTimes(2);
    expect(screen.getByRole("button", { name: "Remove price" })).toHaveClass("material-danger");
    await userEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(onOpenChange).toHaveBeenCalledWith(false);
  });
  it("says at its foot what is missing when Enter is pressed too early, and leaves the focus in the field", async () => {
    const onSubmit = vi.fn();
    function CreateProject() {
      const [name, setName] = useState("");
      return (
        <Dialog open title="Create project" submitLabel="Create project" blockedReason={name ? null : "Give the project a name"} onSubmit={onSubmit}>
          <input aria-label="Name" value={name} onChange={(e) => setName(e.target.value)} />
        </Dialog>
      );
    }
    render(<CreateProject />);
    await frames();
    expect(screen.queryByRole("alert")).toBeNull();
    expect(screen.getByRole("button", { name: "Create project" })).toHaveAccessibleDescription("Give the project a name");
    await userEvent.keyboard("{Enter}");
    expect(screen.getByRole("alert")).toHaveTextContent("Give the project a name");
    expect(screen.getByRole("alert").closest("[data-dialog-footer]")).not.toBeNull();
    expect(onSubmit).not.toHaveBeenCalled();
    expect(screen.getByRole("textbox")).toHaveFocus();
    await userEvent.keyboard("Search");
    expect(screen.queryByRole("alert")).toBeNull();
    await userEvent.keyboard("{Enter}");
    expect(onSubmit).toHaveBeenCalledOnce();
  });
  it("puts what else can be done before the two, and waits while it is busy", async () => {
    render(
      <Dialog
        open
        busy
        title="Edit limit"
        submitLabel="Save"
        onSubmit={() => undefined}
        footerStart={<Button variant="danger-secondary">Remove limit</Button>}
      />,
    );
    await frames();
    const footer = screen.getByRole("button", { name: "Save" }).closest("[data-dialog-footer]") as HTMLElement;
    expect([...footer.querySelectorAll("button")].map((b) => b.textContent)).toEqual(["Remove limit", "Cancel", "Save"]);
    expect(screen.getByRole("button", { name: "Cancel" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Save" })).toHaveAttribute("aria-busy", "true");
  });
});

describe("busy dialogs", () => {
  it("stay open on a press outside when persistent, as a dialog with steps does, and still close with Escape", async () => {
    const onOpenChange = vi.fn();
    const { rerender } = render(<Dialog open persistent onOpenChange={onOpenChange} title="Create key" />);
    await frames();
    await userEvent.click(document.querySelector<HTMLElement>(".bg-overlay")!);
    expect(onOpenChange).not.toHaveBeenCalled();
    await userEvent.keyboard("{Escape}");
    expect(onOpenChange).toHaveBeenCalledWith(false);
    onOpenChange.mockClear();
    rerender(
      <StepDialog
        open
        onOpenChange={onOpenChange}
        title="Create key"
        submitLabel="Create key"
        onSubmit={() => undefined}
        steps={[
          { id: "name", title: "What is it for?", content: <input aria-label="Name" /> },
          { id: "expiry", title: "When does it expire?", content: null },
        ]}
      />,
    );
    await frames();
    await userEvent.click(document.querySelector<HTMLElement>(".bg-overlay")!);
    expect(onOpenChange).not.toHaveBeenCalled();
    expect(screen.getByRole("button", { name: "Continue" }).textContent).toBe("Continue");
  });

  it.each([
    ["closes, when it says that nothing would be lost", null, {}, true],
    ["asks, when it says what would be", { title: "Leave?", description: "It is lost.", confirmLabel: "Leave", cancelLabel: "Go back" }, {}, "asks"],
    ["stays, when it says neither", undefined, {}, false],
    ["stays, when it deletes something", null, { tone: "danger" as const }, false],
    ["stays, with what was just made", null, { result: { title: "Key created", content: <p>sk-1</p>, footer: null } }, false],
  ])("a step dialog with one step, pressed outside, %s", async (_, unsaved, more, closes) => {
    const onOpenChange = vi.fn();
    const steps = [{ id: "name", content: <input aria-label="Name" /> }];
    const { rerender } = render(<p />);
    rerender(
      <StepDialog open onOpenChange={onOpenChange} title="Create key" submitLabel="Create" onSubmit={() => {}} steps={steps} unsaved={unsaved} {...more} />,
    );
    await frames();
    await userEvent.click(document.querySelector<HTMLElement>(".bg-overlay")!);
    await frames();
    expect(onOpenChange.mock.calls).toEqual(closes === true ? [[false]] : []);
    expect(screen.queryAllByRole("alertdialog")).toHaveLength(closes === "asks" ? 1 : 0);
  });
  it("stay open while their work is underway: Escape, a press outside, the close circle, Cancel and ⌘Enter do nothing", async () => {
    const onOpenChange = vi.fn();
    const onSubmit = vi.fn();
    function Saving() {
      const [busy, setBusy] = useState(true);
      return (
        <Dialog
          open
          busy={busy}
          onOpenChange={onOpenChange}
          onSubmit={onSubmit}
          title="Rename key"
          footer={
            <>
              <Dialog.Close>
                <Button>Cancel</Button>
              </Dialog.Close>
              <Button onClick={() => setBusy(false)}>Saved</Button>
            </>
          }
        >
          <input aria-label="Name" />
        </Dialog>
      );
    }
    render(<Saving />);
    await frames();
    expect(screen.getByRole("button", { name: "Close" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Cancel" })).toBeDisabled();
    await userEvent.keyboard("{Escape}");
    await userEvent.click(document.querySelector<HTMLElement>(".bg-overlay")!);
    await userEvent.click(screen.getByRole("button", { name: "Cancel" }));
    screen.getByRole("textbox", { name: "Name" }).focus();
    await userEvent.keyboard("{Control>}{Enter}{/Control}{Meta>}{Enter}{/Meta}");
    await frames();
    expect(onOpenChange).not.toHaveBeenCalled();
    expect(onSubmit).not.toHaveBeenCalled();
    await userEvent.click(screen.getByRole("button", { name: "Saved" }));
    expect(screen.getByRole("button", { name: "Close" })).toBeEnabled();
    screen.getByRole("textbox", { name: "Name" }).focus();
    await userEvent.keyboard("{Control>}{Enter}{/Control}");
    expect(onSubmit).toHaveBeenCalledOnce();
    await userEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(onOpenChange).toHaveBeenCalledWith(false);
  });
  it("include a layer dialog, whose Back waits so no other layer can start a second request", async () => {
    const onLayerChange = vi.fn();
    render(
      <LayerDialog
        open
        busy
        layer={1}
        onLayerChange={onLayerChange}
        layers={[
          { title: "Add models", content: <p>Search</p> },
          { title: "Review values", content: <p>Prices</p> },
        ]}
      />,
    );
    await frames();
    const back = screen.getByRole("button", { name: "Back" });
    expect(back).toBeDisabled();
    await userEvent.click(back);
    expect(onLayerChange).not.toHaveBeenCalled();
    expect(screen.getByRole("dialog")).toHaveAccessibleName("Review values");
  });
  it("keep an uncontrolled dialog open too", async () => {
    render(
      <Dialog defaultOpen busy title="Rename key">
        <p>Saving</p>
      </Dialog>,
    );
    await frames();
    await userEvent.keyboard("{Escape}");
    await frames();
    expect(screen.getByRole("dialog", { name: "Rename key" })).toBeInTheDocument();
  });
  it("include a step dialog while it submits, with Back and Cancel waiting", async () => {
    const onOpenChange = vi.fn();
    render(
      <StepDialog
        open
        onOpenChange={onOpenChange}
        submitting
        title="Create key"
        submitLabel="Create key"
        onSubmit={() => undefined}
        steps={[{ id: "name", title: "What is it for?", content: <input aria-label="Name" /> }]}
      />,
    );
    await frames();
    expect(screen.getByRole("button", { name: "Cancel" })).toBeDisabled();
    await userEvent.keyboard("{Escape}");
    await frames();
    expect(onOpenChange).not.toHaveBeenCalled();
  });
  it("include an alert dialog while the promise it waits for is pending, with Cancel waiting", async () => {
    const onOpenChange = vi.fn();
    let finish: () => void = () => undefined;
    render(
      <AlertDialog
        open
        onOpenChange={onOpenChange}
        title="Delete key?"
        description="Apps using it stop working."
        confirmLabel="Delete key"
        onConfirm={() => new Promise<void>((resolve) => (finish = resolve))}
      />,
    );
    await frames();
    await userEvent.click(screen.getByRole("button", { name: "Delete key" }));
    expect(screen.getByRole("button", { name: "Cancel" })).toBeDisabled();
    await userEvent.keyboard("{Escape}");
    await frames();
    expect(onOpenChange).not.toHaveBeenCalled();
    await act(async () => finish());
    expect(onOpenChange).toHaveBeenCalledWith(false);
  });
});

describe("LayerDialog", () => {
  it("keeps one header height and goes back a layer", async () => {
    function Wizard() {
      return (
        <LayerDialog
          defaultOpen
          layers={[
            { title: "Add model", content: <p>Search</p> },
            { title: "Review values", content: <p>Prices</p> },
          ]}
          layer={1}
        />
      );
    }
    render(<Wizard />);
    await frames();
    expect(screen.getByRole("dialog")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Back" })).toBeInTheDocument();
    expect(screen.getByText("Review values")).toBeInTheDocument();
  });
  it("opened from a List row with Enter, moves the focus into the new layer, and Back returns it to the row", async () => {
    const onSubmit = vi.fn();
    await openAddModels(onSubmit);
    await userEvent.tab();
    await userEvent.keyboard("{ArrowDown}");
    const row = screen.getByRole("gridcell", { name: /claude-haiku-4-5/ });
    expect(row).toHaveFocus();
    await userEvent.keyboard("{Enter}");
    expect(screen.getByRole("dialog")).toHaveAccessibleName("Review claude-haiku-4-5");
    expect(screen.getByRole("textbox", { name: "Input price" })).toHaveFocus();
    await submit();
    expect(onSubmit).toHaveBeenLastCalledWith("review");
    act(() => screen.getByRole("button", { name: "Back" }).focus());
    await userEvent.keyboard("{Enter}");
    expect(screen.getByRole("dialog")).toHaveAccessibleName("Add models");
    expect(screen.queryByRole("button", { name: "Back" })).toBeNull();
    expect(row).toHaveFocus();
    await submit();
    expect(onSubmit).toHaveBeenLastCalledWith("search");
    expect(onSubmit).toHaveBeenCalledTimes(2);
  });
  it("opened from a button, lands on the new layer's first field, and Back returns to the button", async () => {
    const onSubmit = vi.fn();
    await openAddModels(onSubmit);
    const opener = screen.getByRole("button", { name: "Add a custom model" });
    await userEvent.click(opener);
    expect(screen.getByRole("textbox", { name: "Model id" })).toHaveFocus();
    await submit();
    expect(onSubmit).toHaveBeenLastCalledWith("custom");
    await userEvent.click(screen.getByRole("button", { name: "Back" }));
    expect(opener).toHaveFocus();
    await submit();
    expect(onSubmit).toHaveBeenLastCalledWith("search");
  });
  it("on a layer without a field, lands on its primary action, and Back returns to the footer button that opened it", async () => {
    const onSubmit = vi.fn();
    function Review() {
      const [layer, setLayer] = useState(0);
      return (
        <LayerDialog
          defaultOpen
          layer={layer}
          onLayerChange={setLayer}
          onSubmit={() => onSubmit(layer)}
          layers={[
            { title: "Add models", content: <input aria-label="Search models" />, footer: <Button onClick={() => setLayer(1)}>Review values</Button> },
            { title: "Review values", content: <p>Prices come from KPMR.</p>, footer: <Button variant="primary">Add model</Button> },
          ]}
        />
      );
    }
    render(<Review />);
    await frames();
    const opener = screen.getByRole("button", { name: "Review values" });
    act(() => opener.focus());
    await userEvent.keyboard("{Enter}");
    expect(screen.getByRole("button", { name: "Add model" })).toHaveFocus();
    await submit();
    expect(onSubmit).toHaveBeenLastCalledWith(1);
    await userEvent.click(screen.getByRole("button", { name: "Back" }));
    expect(opener).toHaveFocus();
    await submit();
    expect(onSubmit).toHaveBeenLastCalledWith(0);
  });
  it("returns to the first control of the layer it shows when the opener is gone", async () => {
    const onSubmit = vi.fn();
    await openAddModels(onSubmit);
    await userEvent.click(screen.getByRole("button", { name: "Add every current model" }));
    expect(screen.getByRole("dialog")).toHaveAccessibleName("Add every current model");
    expect(screen.getByRole("button", { name: "Back" })).toHaveFocus();
    await submit();
    expect(onSubmit).toHaveBeenLastCalledWith("all");
    await userEvent.keyboard("{Enter}");
    expect(screen.getByRole("textbox", { name: "Search models" })).toHaveFocus();
    await submit();
    expect(onSubmit).toHaveBeenLastCalledWith("search");
  });
  it("starts a new layer at the top and gives the layer below its scroll position back", async () => {
    await openAddModels();
    const body = screen.getByRole("dialog").querySelector<HTMLElement>("[data-dialog-body]")!;
    body.scrollTop = 120;
    await userEvent.click(screen.getByRole("button", { name: "Add a custom model" }));
    expect(body.scrollTop).toBe(0);
    await userEvent.click(screen.getByRole("button", { name: "Back" }));
    expect(body.scrollTop).toBe(120);
  });
  it("closed from a layer, leaves the layers below alone and gives the focus back to its trigger", async () => {
    const onOpenChange = vi.fn();
    render(<AddModels onSubmit={() => undefined} onOpenChange={onOpenChange} />);
    const trigger = screen.getByRole("button", { name: "New models" });
    await userEvent.click(trigger);
    await frames();
    const opener = screen.getByRole("button", { name: "Add a custom model" });
    await userEvent.click(opener);
    expect(screen.getByRole("textbox", { name: "Model id" })).toHaveFocus();
    const focusedBelow = vi.fn();
    opener.addEventListener("focus", focusedBelow);
    await userEvent.click(screen.getByRole("button", { name: "Close" }));
    await frames();
    expect(focusedBelow).not.toHaveBeenCalled();
    expect(onOpenChange).toHaveBeenLastCalledWith(false);
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(trigger).toHaveFocus();
  });
  it("closes on Escape from a second layer, as a cancel of the whole task", async () => {
    const onOpenChange = vi.fn();
    render(<AddModels onSubmit={() => undefined} onOpenChange={onOpenChange} />);
    const trigger = screen.getByRole("button", { name: "New models" });
    await userEvent.click(trigger);
    await frames();
    await userEvent.click(screen.getByRole("button", { name: "Add a custom model" }));
    expect(screen.getByRole("dialog")).toHaveAccessibleName("Add a custom model");
    await userEvent.keyboard("{Escape}");
    await frames();
    expect(onOpenChange).toHaveBeenLastCalledWith(false);
    expect(trigger).toHaveFocus();
  });
});

describe("StepDialog", () => {
  it("with a single step that has no title is a plain form: the step's sentence stands under the dialog's title", () => {
    render(
      <StepDialog
        open
        title="Create key"
        submitLabel="Create key"
        onSubmit={() => {}}
        steps={[{ id: "key", description: "For deploy-bot.", content: <input aria-label="Name" /> }]}
      />,
    );
    const dialog = screen.getByRole("dialog", { name: "Create key" });
    expect(dialog).toHaveAccessibleDescription("For deploy-bot.");
    expect(screen.getAllByRole("heading")).toHaveLength(1);
    expect(screen.queryByText("Step 1 of 1")).not.toBeInTheDocument();
  });
  it("goes one step at a time and submits on the last", async () => {
    const onSubmit = vi.fn();
    function Demo() {
      return (
        <StepDialog
          open
          title="Create key"
          submitLabel="Create key"
          onSubmit={onSubmit}
          steps={[
            { id: "name", title: "What is it for?", content: <input aria-label="Name" /> },
            { id: "expiry", title: "When does it expire?", content: <input aria-label="Days" /> },
          ]}
        />
      );
    }
    render(<Demo />);
    await frames();
    const dialog = screen.getByRole("dialog");
    expect(dialog).toHaveAccessibleDescription("Step 1 of 2");
    expect(screen.getByRole("heading", { name: "What is it for?" })).toBeVisible();
    await userEvent.click(screen.getByRole("textbox", { name: "Name" }));
    await userEvent.keyboard("{Enter}");
    expect(dialog).toHaveAccessibleDescription("Step 2 of 2");
    await userEvent.click(screen.getByRole("button", { name: "Back" }));
    expect(dialog).toHaveAccessibleDescription("Step 1 of 2");
    await userEvent.click(screen.getByRole("button", { name: "Continue" }));
    await userEvent.click(screen.getByRole("button", { name: "Create key" }));
    expect(onSubmit).toHaveBeenCalledOnce();
  });
  it("counts no steps while an answer still decides how many follow", async () => {
    function Demo() {
      const [kind, setKind] = useState("");
      return (
        <StepDialog
          open
          title="Add key"
          submitLabel="Add key"
          onSubmit={() => {}}
          counted={!!kind}
          steps={[
            { id: "kind", title: "What kind?", content: <input aria-label="Kind" value={kind} onChange={(e) => setKind(e.target.value)} /> },
            ...(kind === "long" ? [{ id: "more", title: "Which one?", content: <input aria-label="One" /> }] : []),
            { id: "key", title: "Paste it", content: <input aria-label="Key" /> },
          ]}
        />
      );
    }
    render(<Demo />);
    await frames();
    const dialog = screen.getByRole("dialog");
    expect(dialog).not.toHaveAccessibleDescription();
    await userEvent.type(screen.getByRole("textbox", { name: "Kind" }), "long{Enter}");
    expect(dialog).toHaveAccessibleDescription("Step 2 of 3");
  });
  it("waits for a step's check before it continues, and stays when the check fails", async () => {
    let answer: (ok: boolean) => void = () => {};
    const onContinue = vi.fn(() => new Promise<boolean>((resolve) => (answer = resolve)));
    render(
      <StepDialog
        open
        title="Add custom provider"
        submitLabel="Add custom provider"
        onSubmit={() => {}}
        steps={[
          { id: "connect", title: "Where is it?", content: <input aria-label="Base URL" />, continueLabel: "Detect settings", onContinue },
          { id: "review", title: "Check what Kaeso found", content: <p>OpenAI Chat Completions</p> },
        ]}
      />,
    );
    await frames();
    const dialog = screen.getByRole("dialog");
    await userEvent.click(screen.getByRole("button", { name: "Detect settings" }));
    expect(onContinue).toHaveBeenCalledOnce();
    expect(screen.getByRole("button", { name: "Cancel" })).toBeDisabled();
    await userEvent.click(screen.getByRole("button", { name: "Detect settings" }));
    expect(onContinue).toHaveBeenCalledOnce();
    await act(async () => answer(false));
    expect(dialog).toHaveAccessibleDescription("Step 1 of 2");
    expect(screen.getByRole("button", { name: "Cancel" })).toBeEnabled();
    await userEvent.click(screen.getByRole("button", { name: "Detect settings" }));
    await act(async () => answer(true));
    expect(dialog).toHaveAccessibleDescription("Step 2 of 2");
    expect(screen.getByRole("heading", { name: "Check what Kaeso found" })).toBeVisible();
  });
  it("leaves Enter to a field that takes it, such as one that adds what was typed as a tag", async () => {
    render(
      <StepDialog
        open
        title="Invite members"
        submitLabel="Send"
        onSubmit={() => {}}
        steps={[
          { id: "who", title: "Who?", content: <TagInput aria-label="Email addresses" /> },
          { id: "role", title: "Which role?", content: <input aria-label="Role" /> },
        ]}
      />,
    );
    await frames();
    const dialog = screen.getByRole("dialog");
    await userEvent.type(screen.getByRole("textbox", { name: "Email addresses" }), "ada@example.com{Enter}");
    expect(screen.getByText("ada@example.com")).toBeInTheDocument();
    expect(dialog).toHaveAccessibleDescription("Step 1 of 2");
    await userEvent.keyboard("{Enter}");
    expect(dialog).toHaveAccessibleDescription("Step 2 of 2");
  });
  it("stays on its step on the Enter that confirms what an input method composed, and on Enter in a search field", async () => {
    render(
      <StepDialog
        open
        title="Add models"
        submitLabel="Add models"
        onSubmit={() => {}}
        steps={[
          {
            id: "pick",
            title: "Which models?",
            content: (
              <>
                <input aria-label="Display name" />
                <input aria-label="Search models" type="search" />
              </>
            ),
          },
          { id: "review", title: "Add them?", content: <p>2 models</p> },
        ]}
      />,
    );
    await frames();
    const dialog = screen.getByRole("dialog");
    const name = screen.getByRole("textbox", { name: "Display name" });
    fireEvent.keyDown(name, { key: "Enter", isComposing: true });
    fireEvent.keyDown(name, { key: "Enter", keyCode: 229 });
    await userEvent.type(screen.getByRole("searchbox", { name: "Search models" }), "qwen{Enter}");
    expect(dialog).toHaveAccessibleDescription("Step 1 of 2");
    fireEvent.keyDown(name, { key: "Enter", keyCode: 13 });
    await frames();
    expect(dialog).toHaveAccessibleDescription("Step 2 of 2");
  });
  describe.each([
    ["⌘Enter", "{Meta>}{Enter}{/Meta}"],
    ["Ctrl+Enter", "{Control>}{Enter}{/Control}"],
  ])("from the keyboard alone, with %s", (_, submitKeys) => {
    function ThreeSteps({ onSubmit }: { onSubmit: () => void }) {
      return (
        <StepDialog
          open
          title="Create key"
          submitLabel="Create key"
          onSubmit={onSubmit}
          steps={[
            { id: "name", title: "What is it for?", content: <input aria-label="Name" /> },
            { id: "expiry", title: "When does it expire?", content: <input aria-label="Days" /> },
            { id: "review", title: "Ready to create it?", content: <p>The key is shown once, right after it is created.</p> },
          ]}
        />
      );
    }
    it("walks every step, the focus in the step it shows", async () => {
      const onSubmit = vi.fn();
      render(<ThreeSteps onSubmit={onSubmit} />);
      await frames();
      const dialog = screen.getByRole("dialog");
      const live = dialog.querySelector("[aria-live=polite]");
      expect(screen.getByRole("textbox", { name: "Name" })).toHaveFocus();
      expect(live).toHaveTextContent(/^$/);

      await userEvent.keyboard("Batch exports");
      await userEvent.keyboard(submitKeys);
      expect(dialog).toHaveAccessibleDescription("Step 2 of 3");
      expect(screen.getByRole("textbox", { name: "Days" })).toHaveFocus();
      expect(live).toHaveTextContent("Step 2 of 3: When does it expire?");

      await userEvent.keyboard("30");
      await userEvent.keyboard(submitKeys);
      expect(dialog).toHaveAccessibleDescription("Step 3 of 3");
      expect(screen.getByRole("button", { name: "Create key" })).toHaveFocus();
      expect(screen.getByRole("heading", { name: "Ready to create it?" }).closest("section")).toHaveAccessibleName("Ready to create it?");
      expect(live).toHaveTextContent("Step 3 of 3: Ready to create it?");

      await userEvent.keyboard(submitKeys);
      expect(onSubmit).toHaveBeenCalledOnce();
    });
    it("goes back with the focus in the previous step", async () => {
      render(<ThreeSteps onSubmit={() => undefined} />);
      await frames();
      const dialog = screen.getByRole("dialog");
      expect(screen.getByRole("textbox", { name: "Name" })).toHaveFocus();
      await userEvent.keyboard("{Enter}");
      expect(screen.getByRole("textbox", { name: "Days" })).toHaveFocus();
      await userEvent.keyboard(submitKeys);
      expect(screen.getByRole("button", { name: "Create key" })).toHaveFocus();
      await userEvent.tab({ shift: true });
      expect(screen.getByRole("button", { name: "Back" })).toHaveFocus();
      await userEvent.keyboard("{Enter}");
      expect(dialog).toHaveAccessibleDescription("Step 2 of 3");
      expect(screen.getByRole("textbox", { name: "Days" })).toHaveFocus();
      expect(dialog.querySelector("[aria-live=polite]")).toHaveTextContent("Step 2 of 3: When does it expire?");
      await userEvent.click(screen.getByRole("button", { name: "Back" }));
      expect(screen.getByRole("textbox", { name: "Name" })).toHaveFocus();
    });
  });
  it("lands on Back, not the destructive submit, on a last step without a field", async () => {
    render(
      <StepDialog
        open
        tone="danger"
        title="Delete project"
        submitLabel="Delete project"
        onSubmit={() => undefined}
        steps={[
          { id: "name", title: "Which project?", content: <input aria-label="Project" /> },
          { id: "confirm", title: "Delete it?", content: <p>Its keys stop working at once.</p> },
        ]}
      />,
    );
    await frames();
    await userEvent.keyboard("{Enter}");
    expect(screen.getByRole("button", { name: "Back" })).toHaveFocus();
  });
  it("opens on its first step's field, not on a field of a later step", async () => {
    render(
      <StepDialog
        open
        title="Key created"
        submitLabel="Done"
        onSubmit={() => undefined}
        defaultStep={1}
        steps={[
          { id: "name", title: "Name", content: <input aria-label="Name" /> },
          { id: "done", title: "Copy the key", content: <p>It is shown once.</p> },
        ]}
      />,
    );
    await frames();
    expect(screen.getByRole("button", { name: "Done" })).toHaveFocus();
  });
  it("names each step by its own heading when two step dialogs share step ids", async () => {
    const steps = (name: string) => [{ id: "name", title: name, content: <input aria-label={name} /> }];
    render(
      <>
        <StepDialog inline title="Create key" submitLabel="Create key" onSubmit={() => undefined} steps={steps("Key name")} />
        <StepDialog inline title="Create project" submitLabel="Create project" onSubmit={() => undefined} steps={steps("Project name")} />
      </>,
    );
    await frames();
    expect(screen.getByRole("region", { name: "Key name" })).toContainElement(screen.getByRole("textbox", { name: "Key name" }));
    expect(screen.getByRole("region", { name: "Project name" })).toContainElement(screen.getByRole("textbox", { name: "Project name" }));
  });
  it("won't continue past a blocked step", async () => {
    render(
      <StepDialog
        open
        title="Create key"
        submitLabel="Create key"
        onSubmit={() => undefined}
        steps={[
          { id: "a", title: "Name", blockedReason: "Enter a name", content: <input aria-label="Name" /> },
          { id: "b", title: "Expiry", content: null },
        ]}
      />,
    );
    await frames();
    expect(screen.getByRole("dialog")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Continue" })).toHaveAttribute("aria-disabled", "true");
  });
  describe("size", () => {
    afterEach(() => vi.unstubAllGlobals());
    function Heights({ heights }: { heights: number[] }) {
      return (
        <StepDialog
          open
          title="Add limit"
          submitLabel="Add limit"
          onSubmit={() => undefined}
          steps={heights.map((h, i) => ({
            id: `s${i}`,
            title: `Step ${i + 1}`,
            content: (
              <div data-h={h}>
                <input aria-label={`Field ${i + 1}`} />
              </div>
            ),
          }))}
        />
      );
    }
    const shownStep = (dialog: HTMLElement) => [...dialog.querySelectorAll("section")].find((s) => !s.hidden)!;
    const fixedSizes = (dialog: HTMLElement) =>
      [dialog, ...dialog.querySelectorAll<HTMLElement>("*")].filter((el) => el.style.height || el.style.minHeight || el.style.maxHeight || el.style.width);

    const byPointer = () => document.documentElement.setAttribute("data-k-pointer", "");
    afterEach(() => document.documentElement.removeAttribute("data-k-pointer"));

    it("is there at once after a key, so whoever types ahead of it is not kept waiting, and a key held down answers one step", async () => {
      render(<Heights heights={[40, 300, 40]} />);
      await frames();
      const dialog = screen.getByRole("dialog");
      const field = (name: string) => screen.getByRole("textbox", { name });
      fireEvent.keyDown(field("Field 1"), { key: "Enter" });
      expect(shownStep(dialog)).not.toHaveAttribute("data-enter");
      expect(fireEvent.keyDown(field("Field 2"), { key: "Enter", repeat: true })).toBe(false);
      expect(fireEvent.keyDown(screen.getByRole("button", { name: "Continue" }), { key: "Enter", repeat: true })).toBe(false);
      expect(field("Field 2")).toBeVisible();
      fireEvent.keyDown(field("Field 2"), { key: "Enter", metaKey: true });
      expect(field("Field 3")).toBeVisible();
    });
    it("leaves every step at its own height: no fixed height, shorter and taller, and the drift on step changes only", async () => {
      byPointer();
      render(<Heights heights={[40, 300, 40]} />);
      await frames();
      const dialog = screen.getByRole("dialog");
      expect(fixedSizes(dialog)).toEqual([]);
      expect(shownStep(dialog)).not.toHaveAttribute("data-enter");
      await userEvent.click(screen.getByRole("button", { name: "Continue" }));
      expect(fixedSizes(dialog)).toEqual([]);
      expect(shownStep(dialog)).toHaveAttribute("data-enter", "forward");
      expect(screen.getByRole("textbox", { name: "Field 2" })).toHaveFocus();
      await userEvent.click(screen.getByRole("button", { name: "Back" }));
      expect(fixedSizes(dialog)).toEqual([]);
      expect(shownStep(dialog)).toHaveAttribute("data-enter", "back");
      expect(screen.getByRole("textbox", { name: "Field 1" })).toHaveFocus();
    });
    it("keeps clear of the window's edges, and in the app for Mac of the line of its buttons", () => {
      const css = readFileSync(join(__dirname, "../../styles/kaeso.css"), "utf8");
      const clear = String.raw`max\(24px, var\(--k-shell-titlebar, 0px\)\)`;
      expect(css).toMatch(new RegExp(String.raw`@utility dialog-limits \{\s*max-height: calc\(100dvh - 2 \* ${clear}\);`));
      expect(css).toMatch(new RegExp(String.raw`@utility dialog-middle \{\s*padding-block: ${clear};`));
    });
    it("stands in the middle of the window with every step, and only the room over it says where", async () => {
      render(<Heights heights={[40, 300]} />);
      await frames();
      const dialog = screen.getByRole("dialog");
      expect(dialog.parentElement).toHaveClass("fixed", "inset-0", "flex", "flex-col", "items-center", "dialog-middle");
      expect(dialog).toHaveClass("dialog-limits", "min-h-0");
      expect(dialog.querySelector("[data-dialog-frame]")).toHaveClass("flex-1", "min-h-0");
      await userEvent.click(screen.getByRole("button", { name: "Continue" }));
      expect(dialog.getAttributeNames().filter((n) => n.startsWith("data-step"))).toEqual([]);
      expect(dialog.style.cssText).not.toMatch(/top|margin|height/);
    });
    it("starts a step at the top of the body", async () => {
      render(<Heights heights={[40, 300]} />);
      await frames();
      const body = screen.getByRole("dialog").querySelector<HTMLElement>("[data-dialog-body]")!;
      body.scrollTop = 120;
      await userEvent.click(screen.getByRole("button", { name: "Continue" }));
      expect(body.scrollTop).toBe(0);
    });
    it("with reduced motion, swaps the step without its drift", async () => {
      vi.stubGlobal("matchMedia", (q: string) => ({
        matches: q.includes("reduce"),
        media: q,
        addEventListener() {},
        removeEventListener() {},
        addListener() {},
        removeListener() {},
      }));
      render(<Heights heights={[40, 300]} />);
      await frames();
      const dialog = screen.getByRole("dialog");
      await userEvent.click(screen.getByRole("button", { name: "Continue" }));
      expect(shownStep(dialog)).not.toHaveAttribute("data-enter");
      expect(screen.getByRole("textbox", { name: "Field 2" })).toHaveFocus();
    });
  });
  describe("result", () => {
    function CreateKey() {
      const [created, setCreated] = useState(false);
      return (
        <StepDialog
          open
          title="Create key"
          submitLabel="Create key"
          onSubmit={() => setCreated(true)}
          steps={[{ id: "name", title: "What is it for?", content: <input aria-label="Name" /> }]}
          result={
            created
              ? {
                  title: "Key created",
                  description: "Copy the key now: it's shown once.",
                  size: "lg",
                  content: <button type="button">Copy key</button>,
                  footer: <Button>Done</Button>,
                }
              : undefined
          }
        />
      );
    }
    it("shows what the last step made in the same dialog, at its own size, with the focus and the announcement in it", async () => {
      render(<CreateKey />);
      await frames();
      const dialog = screen.getByRole("dialog");
      expect(dialog).toHaveClass("w-440");
      await userEvent.click(screen.getByRole("button", { name: "Create key" }));
      await frames();
      expect(screen.getByRole("dialog")).toBe(dialog);
      expect(dialog).toHaveAccessibleName("Key created");
      expect(dialog).toHaveAccessibleDescription("Copy the key now: it's shown once.");
      expect(dialog).toHaveClass("w-720");
      expect(dialog.querySelector("[data-dialog-frame]")).toHaveClass("w-720", "self-center");
      expect(screen.queryByRole("textbox", { name: "Name" })).toBeNull();
      expect(screen.queryByRole("button", { name: "Continue" })).toBeNull();
      expect(screen.getByRole("button", { name: "Done" })).toHaveFocus();
      expect(dialog.querySelector("[aria-live]")).toHaveTextContent("Key created");
      expect(dialog.querySelector("section")).toHaveAttribute("data-enter", "forward");
    });
  });
});

describe("Dialog anchor", () => {
  it("stands in the middle of the window, and with anchor top on a line of its own", () => {
    const { rerender } = render(
      <Dialog open title="Rename key">
        <p>Body</p>
      </Dialog>,
    );
    expect(screen.getByRole("dialog").parentElement).not.toHaveClass("dialog-line");
    rerender(
      <Dialog open anchor="top" title="Rename key">
        <p>Body</p>
      </Dialog>,
    );
    expect(screen.getByRole("dialog").parentElement).toHaveClass("dialog-line");
    expect(screen.getByRole("dialog").parentElement!.style.getPropertyValue("--k-head")).toBe("");
  });
  it("is in the middle for a question too", () => {
    render(<AlertDialog open title="Delete this key?" description="Apps that use it stop working." confirmLabel="Delete key" onConfirm={() => undefined} />);
    expect(screen.getByRole("alertdialog").parentElement).toHaveClass("dialog-middle");
  });
});

describe("dialog refs", () => {
  it("reach Dialog's frame when inline", () => {
    const ref = createRef<HTMLDivElement>();
    render(
      <Dialog ref={ref} inline title="Rename key">
        <p>The new name shows in logs.</p>
      </Dialog>,
    );
    expect(ref.current).toHaveAttribute("data-dialog-frame");
    expect(ref.current).toContainElement(screen.getByRole("heading", { name: "Rename key" }));
  });
  it("reach AlertDialog's dialog when open, and its frame when inline", async () => {
    const ref = createRef<HTMLDivElement>();
    const { unmount } = render(
      <AlertDialog ref={ref} open title="Revoke key?" description="Requests with it fail at once." confirmLabel="Revoke key" onConfirm={vi.fn()} />,
    );
    expect(ref.current).toBe(await screen.findByRole("alertdialog", { name: "Revoke key?" }));
    unmount();
    render(<AlertDialog ref={ref} inline title="Revoke key?" description="Requests with it fail at once." confirmLabel="Revoke key" onConfirm={vi.fn()} />);
    expect(ref.current).toContainElement(screen.getByRole("heading", { name: "Revoke key?" }));
    expect(ref.current).toContainElement(screen.getByRole("button", { name: "Revoke key" }));
  });
  it("reach LayerDialog's dialog", async () => {
    const ref = createRef<HTMLDivElement>();
    render(<LayerDialog ref={ref} open layers={[{ title: "Add a provider", content: <p>Choose one to connect.</p> }]} />);
    const dialog = await screen.findByRole("dialog", { name: "Add a provider" });
    expect(ref.current).toBe(dialog);
  });
  it("reach StepDialog's dialog when open, and its frame when inline", async () => {
    const ref = createRef<HTMLDivElement>();
    const steps = [{ id: "name", title: "What is it for?", content: <input aria-label="Name" /> }];
    const { unmount } = render(<StepDialog ref={ref} open title="Create key" submitLabel="Create key" onSubmit={vi.fn()} steps={steps} />);
    expect(ref.current).toBe(await screen.findByRole("dialog", { name: "Create key" }));
    unmount();
    render(<StepDialog ref={ref} inline title="Create key" submitLabel="Create key" onSubmit={vi.fn()} steps={steps} />);
    expect(ref.current).toHaveAttribute("data-dialog-frame");
    expect(ref.current).toContainElement(screen.getByRole("textbox", { name: "Name" }));
  });
});

describe("dialog toolbar and footer start", () => {
  it("keeps the toolbar outside the scrolling body, focuses its search first and puts the footer start before the actions", async () => {
    render(
      <Dialog
        open
        title="Add models"
        toolbar={<input aria-label="Search models" data-autofocus />}
        footerStart={<Button>Add a custom model</Button>}
        footer={<Button variant="primary">Add models</Button>}
      >
        <input aria-label="Notes" />
      </Dialog>,
    );
    await frames();
    const search = screen.getByRole("textbox", { name: "Search models" });
    expect(search.closest("[data-dialog-toolbar]")).not.toBeNull();
    expect(search.closest("[data-dialog-body]")).toBeNull();
    expect(search).toHaveFocus();
    const footer = screen.getByRole("button", { name: "Add models" }).closest("[data-dialog-footer]") as HTMLElement;
    expect([...footer.querySelectorAll("button")].map((b) => b.textContent)).toEqual(["Add a custom model", "Add models"]);
  });

  it("draws a hairline under the header once the body scrolls, and over the footer while content is below", () => {
    render(
      <Dialog open title="Add models" footer={<Button variant="primary">Add models</Button>}>
        <p>gpt-5</p>
      </Dialog>,
    );
    const dialog = screen.getByRole("dialog");
    const header = dialog.querySelector<HTMLElement>("[data-dialog-header]")!;
    const body = dialog.querySelector<HTMLElement>("[data-dialog-body]")!;
    const footer = dialog.querySelector<HTMLElement>("[data-dialog-footer]")!;
    expect(header).not.toHaveClass("hairline-b-strong");
    expect(footer).not.toHaveClass("hairline-t-strong");
    Object.defineProperty(body, "scrollHeight", { configurable: true, value: 800 });
    Object.defineProperty(body, "clientHeight", { configurable: true, value: 400 });
    body.scrollTop = 120;
    fireEvent.scroll(body);
    expect(header).toHaveClass("hairline-b-strong");
    expect(footer).toHaveClass("hairline-t-strong");
  });

  it("shows a footer start on its own, without other actions", () => {
    render(<Dialog open title="Add models" footerStart={<Button>Add a custom model</Button>} />);
    expect(screen.getByRole("button", { name: "Add a custom model" }).closest("[data-dialog-footer]")).not.toBeNull();
  });

  it("shows a layer's own toolbar only on that layer", async () => {
    const user = userEvent.setup();
    function Layers() {
      const [layer, setLayer] = useState(0);
      return (
        <LayerDialog
          open
          layer={layer}
          onLayerChange={setLayer}
          layers={[
            {
              title: "Add models",
              toolbar: <input aria-label="Search models" />,
              content: <Button onClick={() => setLayer(1)}>Review</Button>,
              footerStart: <Button onClick={() => setLayer(1)}>Add a custom model</Button>,
            },
            { title: "Review", content: <input aria-label="Display name" /> },
          ]}
        />
      );
    }
    render(<Layers />);
    expect(screen.getByRole("textbox", { name: "Search models" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Review" }));
    expect(screen.queryByRole("textbox", { name: "Search models" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Back" }));
    expect(screen.getByRole("button", { name: "Review" })).toHaveFocus();
    await user.click(screen.getByRole("button", { name: "Add a custom model" }));
    await user.click(screen.getByRole("button", { name: "Back" }));
    expect(screen.getByRole("button", { name: "Add a custom model" })).toHaveFocus();
  });
});

describe("StepDialog advance", () => {
  it("continues from inside a step once the step is no longer blocked", async () => {
    const user = userEvent.setup();
    function Pick() {
      const [choice, setChoice] = useState<string | null>(null);
      function Choices() {
        const step = useStepDialog();
        return (
          <Button
            onClick={() => {
              setChoice("groq");
              step?.advance();
            }}
          >
            Groq
          </Button>
        );
      }
      return (
        <StepDialog
          open
          title="Add provider key"
          submitLabel="Add key"
          onSubmit={() => {}}
          steps={[
            { id: "provider", title: "Which provider?", blockedReason: choice ? undefined : "Choose a provider", content: <Choices /> },
            { id: "key", title: `Paste your ${choice ?? ""} key`, content: <input aria-label="Key" /> },
          ]}
        />
      );
    }
    render(<Pick />);
    await user.click(screen.getByRole("button", { name: "Groq" }));
    expect(await screen.findByRole("heading", { name: "Paste your groq key" })).toBeVisible();
    expect(screen.getByText("Step 2 of 2")).toBeInTheDocument();
  });
});

describe("StepDialog finishLabel", () => {
  const steps = (blocked?: string) => [
    { id: "name", title: "What is it for?", content: <input aria-label="Name" />, finishLabel: "Create now" },
    { id: "expiry", title: "When does it expire?", content: <p>In 90 days</p>, blockedReason: blocked },
  ];

  it("on a phone, submits from a step whose later ones are fine as they are, in Cancel's place", () => {
    phone();
    const onSubmit = vi.fn();
    const { rerender } = render(<StepDialog open title="Create key" submitLabel="Create key" steps={steps()} onSubmit={onSubmit} />);
    expect(screen.queryByRole("button", { name: "Cancel" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Create now" }));
    expect(onSubmit).toHaveBeenCalledTimes(1);
    rerender(<StepDialog open title="Create key" submitLabel="Create key" steps={steps("Pick the day it expires")} onSubmit={onSubmit} />);
    expect(screen.queryByRole("button", { name: "Create now" })).toBeNull();
    expect(screen.getByRole("button", { name: "Cancel" })).toBeInTheDocument();
    vi.restoreAllMocks();
  });

  it("goes step by step in a wide window", () => {
    render(<StepDialog open title="Create key" submitLabel="Create key" steps={steps()} onSubmit={() => {}} />);
    expect(screen.queryByRole("button", { name: "Create now" })).toBeNull();
  });
});

describe("StepDialog refusedStep", () => {
  it("goes back to the step whose field was refused, every time it is refused", async () => {
    const user = userEvent.setup();
    function CreateAccount() {
      const [refused, setRefused] = useState<string | undefined>(undefined);
      return (
        <StepDialog
          open
          title="Create service account"
          submitLabel="Create service account"
          onSubmit={() => setRefused("name")}
          refusedStep={refused}
          steps={[
            {
              id: "name",
              title: "What uses it?",
              content: <input aria-label="Name" onChange={() => setRefused(undefined)} />,
            },
            { id: "rights", title: "What can its keys do?", content: <p>Developer</p> },
          ]}
        />
      );
    }
    render(<CreateAccount />);
    await frames();
    await user.click(screen.getByRole("button", { name: "Continue" }));
    expect(await screen.findByText("Step 2 of 2")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Create service account" }));
    expect(await screen.findByText("Step 1 of 2")).toBeInTheDocument();
    await frames();
    expect(screen.getByRole("textbox", { name: "Name" })).toHaveFocus();

    await user.type(screen.getByRole("textbox", { name: "Name" }), "x");
    await user.click(screen.getByRole("button", { name: "Continue" }));
    await user.click(await screen.findByRole("button", { name: "Create service account" }));
    expect(await screen.findByText("Step 1 of 2")).toBeInTheDocument();
  });

  it("stays on the step it is on when the refused id names no step", async () => {
    const user = userEvent.setup();
    const { rerender } = render(
      <StepDialog
        open
        title="Create key"
        submitLabel="Create key"
        onSubmit={() => undefined}
        steps={[
          { id: "name", title: "What is it for?", content: <input aria-label="Name" /> },
          { id: "expiry", title: "When does it expire?", content: <p>In 90 days</p> },
        ]}
      />,
    );
    await frames();
    await user.click(screen.getByRole("button", { name: "Continue" }));
    expect(await screen.findByText("Step 2 of 2")).toBeInTheDocument();
    rerender(
      <StepDialog
        open
        title="Create key"
        submitLabel="Create key"
        onSubmit={() => undefined}
        refusedStep="limits"
        steps={[
          { id: "name", title: "What is it for?", content: <input aria-label="Name" /> },
          { id: "expiry", title: "When does it expire?", content: <p>In 90 days</p> },
        ]}
      />,
    );
    await frames();
    expect(screen.getByText("Step 2 of 2")).toBeInTheDocument();
  });
});

describe("Dialog backdrop", () => {
  it("keeps the focus in a persistent dialog when the backdrop is pressed, so typing and ⌘Enter still reach it", async () => {
    const onSubmit = vi.fn();
    render(
      <Dialog open persistent title="Create key" onSubmit={onSubmit}>
        <input aria-label="Name" />
      </Dialog>,
    );
    await frames();
    const field = screen.getByRole("textbox", { name: "Name" });
    expect(field).toHaveFocus();
    const viewport = screen.getByRole("dialog").parentElement!;
    await userEvent.click(viewport);
    await frames();
    expect(screen.getByRole("dialog")).toBeInTheDocument();
    expect(field).toHaveFocus();
    await userEvent.keyboard("{Meta>}{Enter}{/Meta}");
    expect(onSubmit).toHaveBeenCalledTimes(1);
  });
});

describe("StepDialog when a step is blocked", () => {
  it("says why Continue waits, on the step and to a screen reader, when Enter is pressed", async () => {
    render(
      <StepDialog
        open
        title="Create key"
        submitLabel="Create key"
        onSubmit={() => undefined}
        steps={[
          { id: "name", title: "What is it for?", blockedReason: "Enter a name", content: <input aria-label="Name" /> },
          { id: "expiry", title: "When does it expire?", content: <input aria-label="Days" /> },
        ]}
      />,
    );
    await frames();
    const field = screen.getByRole("textbox", { name: "Name" });
    expect(screen.queryByText("Enter a name", { selector: "[data-dialog-refused]" })).toBeNull();
    fireEvent.keyDown(field, { key: "Enter" });
    expect(screen.getByText("Enter a name", { selector: "[data-dialog-refused]" })).toBeInTheDocument();
    expect(screen.getByRole("alert")).toHaveTextContent("Enter a name");
    expect(screen.getByRole("heading", { name: "What is it for?" })).toBeInTheDocument();
  });
});

describe("StepDialog Continue", () => {
  it("keeps focus when the step becomes blocked while Continue is focused", async () => {
    const steps = (blockedReason?: string) => [
      { id: "name", title: "What is it for?", ...(blockedReason ? { blockedReason } : {}), content: <input aria-label="Name" /> },
      { id: "expiry", title: "When does it expire?", content: <input aria-label="Days" /> },
    ];
    const { rerender } = render(<StepDialog open title="Create key" submitLabel="Create key" onSubmit={() => undefined} steps={steps()} />);
    await frames();
    const next = screen.getByRole("button", { name: "Continue" });
    next.focus();
    rerender(<StepDialog open title="Create key" submitLabel="Create key" onSubmit={() => undefined} steps={steps("Enter a name")} />);
    expect(document.activeElement).toBe(next);
    expect(next).toHaveAttribute("aria-disabled", "true");
  });
});

describe("LayerDialog header", () => {
  it("keeps Back, the title and the close circle on one line from the second layer on", async () => {
    render(
      <LayerDialog
        inline
        layer={1}
        layers={[
          { title: "Add models", content: <p>Catalogue</p> },
          { title: "Add a custom model", content: <input aria-label="Model id" /> },
        ]}
      />,
    );
    const header = screen.getByRole("heading", { name: "Add a custom model" }).closest("[data-dialog-header]")!;
    expect(header.firstElementChild).toHaveAttribute("data-dialog-start");
    expect(header.lastElementChild).toHaveAttribute("data-dialog-close");
    expect(header.querySelector("[data-dialog-start]")).toContainElement(screen.getByRole("button", { name: "Back" }));
    expect(header.querySelector("[data-dialog-close]")).toContainElement(screen.getByRole("button", { name: "Close" }));
  });
});

describe("LayerDialog on a phone", () => {
  // The height itself is measured in a browser (apps/console/first-load/small-window.spec.ts).
  it("marks the bar it searches with, by which it keeps one height while its rows change", () => {
    render(<LayerDialog open layers={[{ title: "Add models", toolbar: <input aria-label="Search models" />, content: <p>Rows</p> }]} />);
    expect(screen.getByRole("textbox", { name: "Search models" }).closest("[data-dialog-toolbar]")).not.toBeNull();
  });
});

describe("what leaves and what stays", () => {
  const unsaved = { title: "Close without saving?", description: "What you entered will be lost.", confirmLabel: "Discard", cancelLabel: "Keep editing" };
  it("makes staying the main button of the question before what was entered is lost, last and with the focus", async () => {
    render(
      <Dialog open title="Create key" unsaved={unsaved}>
        <input aria-label="Name" />
      </Dialog>,
    );
    await userEvent.click(await screen.findByRole("button", { name: "Close" }));
    const question = await screen.findByRole("alertdialog", { name: "Close without saving?" });
    await frames();
    const stay = screen.getByRole("button", { name: "Keep editing" });
    expect(stay).toHaveClass("material-primary");
    expect(screen.getByRole("button", { name: "Discard" })).toHaveClass("material-secondary");
    expect([...question.querySelectorAll("button")].at(-1)).toBe(stay);
    expect(stay).toHaveFocus();
  });
  it("puts the focus of a deletion on Cancel, and leaves its ring to the keyboard", async () => {
    render(<AlertDialog open title="Delete key?" description="Its requests stay." confirmLabel="Delete key" onConfirm={vi.fn()} />);
    await frames();
    const cancel = screen.getByRole("button", { name: "Cancel" });
    expect(cancel).toHaveFocus();
    expect(cancel).toHaveClass("focus-ring");
    expect(cancel.className).not.toMatch(/(^| )focus:/);
  });
  it("takes two quick presses on Continue for one: until the next step has arrived, its button and Enter wait", async () => {
    const steps = ["one", "two", "three"].map((id) => ({ id, title: `Step ${id}`, content: <input aria-label={id} /> }));
    render(<StepDialog open title="Create key" submitLabel="Create key" onSubmit={vi.fn()} steps={steps} />);
    await frames();
    let arrived = () => {};
    const arrival = { playState: "running", finished: new Promise<void>((resolve) => (arrived = resolve)) };
    const playing = vi
      .spyOn(Element.prototype, "getAnimations")
      .mockImplementation(() => (arrival.playState === "running" ? [arrival as unknown as Animation] : []));
    const foot = () => screen.getByRole("dialog").querySelector<HTMLElement>("[data-dialog-footer]")!;
    arrival.playState = "finished";
    fireEvent.click(screen.getByRole("button", { name: "Continue" }));
    arrival.playState = "running";
    fireEvent.click(screen.getByRole("button", { name: "Continue" }));
    fireEvent.keyDown(screen.getByRole("textbox", { name: "two" }), { key: "Enter" });
    expect(screen.getByRole("heading", { name: "Step two" })).toBeVisible();
    arrival.playState = "finished";
    arrived();
    await frames();
    expect(foot().style.pointerEvents).toBe("");
    fireEvent.click(screen.getByRole("button", { name: "Continue" }));
    expect(screen.getByRole("heading", { name: "Step three" })).toBeVisible();
    playing.mockRestore();
  });
  it("is never wider than its plate, so a window narrower than it cuts nothing off", async () => {
    render(
      <>
        <Dialog open size="lg" title="Compare models">
          rows
        </Dialog>
        <AlertDialog open title="Delete?" description="It is gone then." confirmLabel="Delete" cancelLabel="Cancel" onConfirm={vi.fn()} />
      </>,
    );
    await frames();
    for (const frame of [document.querySelector("[data-dialog-frame]"), document.querySelector("[data-answers]")!.parentElement])
      expect(frame).toHaveClass("max-w-full");
  });
  it("comes from its starting place also when it is put into the page already open", async () => {
    const seen: string[] = [];
    const watch = new MutationObserver((records) => {
      for (const r of records)
        for (const n of r.addedNodes) if (n instanceof Element && n.querySelector("[role=dialog][data-starting-style]")) seen.push("start");
    });
    watch.observe(document.body, { childList: true, subtree: true });
    render(
      <Dialog open title="Rename key">
        <input aria-label="Name" />
      </Dialog>,
    );
    await frames();
    watch.disconnect();
    expect(screen.getByRole("dialog", { name: "Rename key" })).toHaveAttribute("data-open");
    expect(screen.getByRole("textbox", { name: "Name" })).toHaveFocus();
    expect(seen.length + Number(screen.getByRole("dialog").hasAttribute("data-starting-style"))).toBeGreaterThan(0);
  });
  it("counts the steps beside the task and makes the question the headline", async () => {
    render(
      <StepDialog
        open
        title="Add a limit"
        submitLabel="Add limit"
        onSubmit={vi.fn()}
        steps={[
          { id: "a", title: "What should it limit?", content: <input aria-label="Kind" /> },
          { id: "b", title: "How much?", content: <input aria-label="Amount" /> },
        ]}
      />,
    );
    const dialog = await screen.findByRole("dialog", { name: "Add a limit" });
    expect(dialog).toHaveAccessibleDescription("Step 1 of 2");
    expect(screen.getByRole("heading", { name: "Add a limit" })).toHaveClass("text-body", "text-fg-secondary");
    // The count stays on its line, however long the task before it is.
    expect(screen.getByRole("heading", { name: "Add a limit" })).toHaveClass("truncate");
    expect(screen.getByText("Step 1 of 2")).toHaveClass("whitespace-nowrap");
    expect(dialog.querySelector("[data-dialog-header]")).not.toHaveClass("flex-wrap");
    expect(screen.getByRole("heading", { name: "What should it limit?" })).toHaveClass("text-title-sm");
  });
});

describe("a dialog under another one", () => {
  function SignInOver() {
    const [over, setOver] = useState(false);
    const [renders, setRenders] = useState(0);
    return (
      <>
        <Dialog open title="Create key">
          <input aria-label="Name" />
          <span>{renders}</span>
        </Dialog>
        <Dialog open={over} onOpenChange={setOver} title="Sign in again">
          <input aria-label="Password" type="password" />
        </Dialog>
        <button type="button" data-testid="ask" onClick={() => setOver(true)} />
        <button type="button" data-testid="again" onClick={() => setRenders((n) => n + 1)} />
      </>
    );
  }
  // Pressed by a script: the pointer never leaves the dialog, as when an answer from the server draws the lower one again.
  const press = (id: string) => act(() => screen.getByTestId(id).click());

  it("leaves the focus above when it draws again, also while nothing has it, so a password never lands in it", async () => {
    render(<SignInOver />);
    await frames();
    expect(screen.getByLabelText("Name")).toHaveFocus();
    press("ask");
    await frames();
    const password = screen.getByLabelText("Password");
    expect(password).toHaveFocus();
    press("again");
    await frames();
    expect(password).toHaveFocus();
    act(() => password.blur());
    press("again");
    await frames();
    expect(screen.getByLabelText("Name")).not.toHaveFocus();
  });

  it("isn't saved by Enter in a layer that was opened from it", async () => {
    const onSubmit = vi.fn();
    render(
      <Dialog open title="Add key" onSubmit={onSubmit} submitLabel="Add">
        <Combobox
          label="Owner"
          options={[
            { value: "ada", label: "Ada" },
            { value: "lin", label: "Lin" },
          ]}
        />
      </Dialog>,
    );
    await frames();
    await userEvent.type(screen.getByRole("combobox", { name: "Owner" }), "li");
    await userEvent.keyboard("{ArrowDown}{Control>}{Enter}{/Control}");
    expect(onSubmit).not.toHaveBeenCalled();
  });
});
