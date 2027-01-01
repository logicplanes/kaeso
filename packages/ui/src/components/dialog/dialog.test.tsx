import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { AlertDialog, Dialog } from "@logicplanes/taso/dialog";
import { StepDialog, useStepDialog } from "./step-dialog.js";
import { Button } from "@logicplanes/taso/button";
import { TagInput } from "@logicplanes/taso/input";
import { createRef, useState } from "react";
import { phone } from "../../../test/phone.js";

beforeEach(() => vi.useFakeTimers({ toFake: ["requestAnimationFrame", "cancelAnimationFrame"] }));
afterEach(() => vi.useRealTimers());

const frames = () => act(() => vi.runAllTimersAsync());

describe("Dialog", () => {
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
    it("stands in the middle of the window with every step, and only its styles say where", async () => {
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

describe("dialog refs", () => {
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

describe("what leaves and what stays", () => {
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
