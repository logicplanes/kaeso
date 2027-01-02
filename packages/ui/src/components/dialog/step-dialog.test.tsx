import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { StepDialog } from "./step-dialog.js";
import { Button } from "@logicplanes/taso/button";
import { phone } from "../../../test/phone.js";

beforeEach(() => vi.useFakeTimers({ toFake: ["requestAnimationFrame", "cancelAnimationFrame"] }));
afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

const frames = () => act(() => vi.runAllTimersAsync());
const body = () => screen.getByRole("dialog").querySelector<HTMLElement>("[data-dialog-body]")!;
const foot = () => [...document.querySelectorAll("[data-dialog-footer] button")].filter((b) => !b.closest("[hidden]")).map((b) => b.textContent);

function AddModels({ onSubmit = () => undefined, picked = false }: { onSubmit?: () => void; picked?: boolean }) {
  const [view, setView] = useState("list");
  const list = {
    id: "list",
    description: "Search the catalogue.",
    toolbar: <input type="search" aria-label="Search models" />,
    content: <Button onClick={() => setView("review")}>Review gpt-5</Button>,
    footerStart: <Button onClick={() => setView("custom")}>Add a custom model</Button>,
    ...(picked ? { actions: <Button>Clear selection</Button> } : {}),
  };
  const next = {
    review: { id: "review", title: "Review gpt-5", description: "Its prices.", content: <input aria-label="Display name" /> },
    custom: { id: "custom", title: "Add a custom model", content: <input aria-label="Model id" /> },
  }[view];
  return (
    <StepDialog
      open
      title="Add models"
      counted={false}
      steps={next ? [list, next] : [list]}
      step={view}
      onStepChange={setView}
      submitLabel={view === "custom" ? "Continue" : "Add model"}
      onSubmit={onSubmit}
    />
  );
}

describe("StepDialog from a list to what was chosen", () => {
  it("is the dialog itself on a first step without a title, and a headline under its quiet title after that", async () => {
    render(<AddModels />);
    await frames();
    const dialog = screen.getByRole("dialog", { name: "Add models" });
    expect(dialog).toHaveAccessibleDescription("Search the catalogue.");
    expect(screen.getAllByRole("heading").map((h) => h.textContent)).toEqual(["Add models"]);
    await userEvent.click(screen.getByRole("button", { name: "Review gpt-5" }));
    expect(screen.getAllByRole("heading").map((h) => h.textContent)).toEqual(["Add models", "Review gpt-5"]);
    expect(screen.getByRole("region", { name: "Review gpt-5" })).toHaveTextContent("Its prices.");
    expect(screen.queryByText(/Step \d of/)).not.toBeInTheDocument();
  });
  it("leads to one of several steps and back to the control that opened it, wherever that stands, scrolled as it was", async () => {
    render(<AddModels />);
    await frames();
    for (const [opener, field] of [
      ["Review gpt-5", "Display name"],
      ["Add a custom model", "Model id"],
    ] as const) {
      body().scrollTop = 120;
      await userEvent.click(screen.getByRole("button", { name: opener }));
      expect(screen.getByRole("textbox", { name: field })).toHaveFocus();
      expect(body().scrollTop).toBe(0);
      expect(screen.queryByRole("searchbox")).not.toBeInTheDocument();
      await userEvent.click(screen.getByRole("button", { name: "Back" }));
      expect(screen.getByRole("button", { name: opener })).toHaveFocus();
      expect(body().scrollTop).toBe(120);
    }
  });
  it("returns to the list's first control when the control that led away is gone", async () => {
    function Shrinking() {
      const [view, setView] = useState("list");
      const [used, setUsed] = useState(false);
      const open = () => {
        setUsed(true);
        setView("custom");
      };
      const list = {
        id: "list",
        toolbar: <input type="search" aria-label="Search models" />,
        content: used ? null : <Button onClick={open}>Add a custom model</Button>,
      };
      const custom = { id: "custom", title: "Add a custom model", content: <input aria-label="Model id" /> };
      return (
        <StepDialog
          open
          title="Add models"
          counted={false}
          steps={view === "custom" ? [list, custom] : [list]}
          step={view}
          onStepChange={setView}
          submitLabel="Add"
          onSubmit={() => undefined}
        />
      );
    }
    render(<Shrinking />);
    await frames();
    await userEvent.click(screen.getByRole("button", { name: "Add a custom model" }));
    expect(screen.getByRole("textbox", { name: "Model id" })).toHaveFocus();
    await userEvent.click(screen.getByRole("button", { name: "Back" }));
    expect(screen.getByRole("searchbox", { name: "Search models" })).toHaveFocus();
  });
  it("closed from a later step, gives the focus back to its trigger", async () => {
    function Closing() {
      const [open, setOpen] = useState(false);
      const [view, setView] = useState("list");
      const list = { id: "list", content: <Button onClick={() => setView("custom")}>Add a custom model</Button> };
      const custom = { id: "custom", title: "Add a custom model", content: <input aria-label="Model id" /> };
      return (
        <>
          <Button onClick={() => setOpen(true)}>New models</Button>
          <StepDialog
            open={open}
            onOpenChange={setOpen}
            title="Add models"
            counted={false}
            steps={view === "custom" ? [list, custom] : [list]}
            step={view}
            onStepChange={setView}
            submitLabel="Add"
            onSubmit={() => undefined}
          />
        </>
      );
    }
    render(<Closing />);
    const trigger = screen.getByRole("button", { name: "New models" });
    await userEvent.click(trigger);
    await frames();
    await userEvent.click(screen.getByRole("button", { name: "Add a custom model" }));
    expect(screen.getByRole("textbox", { name: "Model id" })).toHaveFocus();
    await userEvent.keyboard("{Escape}");
    await frames();
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(trigger).toHaveFocus();
  });
  it("submits from the step shown", async () => {
    const onSubmit = vi.fn();
    render(<AddModels onSubmit={onSubmit} />);
    await frames();
    await userEvent.click(screen.getByRole("button", { name: "Review gpt-5" }));
    await userEvent.keyboard("{Control>}{Enter}{/Control}");
    expect(onSubmit).toHaveBeenCalledTimes(1);
  });
  it("gives a step's own actions the place of Cancel", async () => {
    const { rerender } = render(<AddModels />);
    await frames();
    expect(foot()).toEqual(["Add a custom model", "Cancel", "Add model"]);
    rerender(<AddModels picked />);
    expect(foot()).toEqual(["Add a custom model", "Clear selection", "Add model"]);
  });
  it("leaves Cancel out on a phone, where the sheet has a close circle and the other way needs the room", async () => {
    phone();
    render(<AddModels />);
    await frames();
    expect(foot()).toEqual(["Add a custom model", "Add model"]);
  });
  it("has no main button without a label for it", async () => {
    render(
      <StepDialog
        open
        title="Add models"
        counted={false}
        defaultStep={1}
        steps={[
          { id: "list", content: null },
          { id: "lines", title: "Model lines", content: <p>gpt-latest</p> },
        ]}
      />,
    );
    await frames();
    expect(foot()).toEqual(["Back"]);
  });
});

describe("StepDialog's headline", () => {
  it("stands under a quiet title also where the steps aren't counted, and in a form of one step", async () => {
    const { unmount } = render(
      <StepDialog
        open
        title="Add provider key"
        counted={false}
        submitLabel="Add key"
        steps={[
          { id: "provider", title: "Which provider is the key for?", content: <input aria-label="Provider" /> },
          { id: "key", title: "Paste your key", content: <input aria-label="API key" /> },
        ]}
      />,
    );
    await frames();
    const [title, question] = screen.getAllByRole("heading");
    expect(title!.className).not.toContain("text-title-sm");
    expect(question!.className).toContain("text-title-sm");
    await userEvent.click(screen.getByRole("button", { name: "Continue" }));
    expect(document.querySelector("[aria-live=polite]")).toHaveTextContent(/^Paste your key$/);
    unmount();

    render(
      <StepDialog open title="Export logs" submitLabel="Export" steps={[{ id: "format", title: "Which format?", content: <input aria-label="Format" /> }]} />,
    );
    await frames();
    expect(screen.getAllByRole("heading")[0]!.className).not.toContain("text-title-sm");
  });
  it("leaves the page's focus alone where it is drawn in its place with a result", () => {
    render(
      <StepDialog
        inline
        title="Create key"
        steps={[{ id: "name", content: null }]}
        result={{ title: "Key created", content: <p>sk-kso-…</p>, footer: <Button>Done</Button> }}
      />,
    );
    expect(document.body).toHaveFocus();
  });
});

describe("StepDialog's Back", () => {
  const steps = [
    { id: "name", title: "Who?", content: [<input key="a" aria-label="Name" />, <input key="b" aria-label="Team" />] },
    { id: "expiry", title: "When?", content: <input aria-label="Days" /> },
  ];
  it("returns to the field one was in, scrolled as it was; what the server refused begins at the step's first field", async () => {
    const dialog = (refusedStep?: string) => <StepDialog open title="Create key" submitLabel="Create key" steps={steps} refusedStep={refusedStep} />;
    const { rerender } = render(dialog());
    await frames();
    await userEvent.click(screen.getByRole("textbox", { name: "Team" }));
    body().scrollTop = 80;
    await userEvent.keyboard("{Enter}");
    expect(screen.getByRole("textbox", { name: "Days" })).toHaveFocus();
    await userEvent.click(screen.getByRole("button", { name: "Back" }));
    expect(screen.getByRole("textbox", { name: "Team" })).toHaveFocus();
    expect(body().scrollTop).toBe(80);

    await userEvent.keyboard("{Enter}");
    rerender(dialog("name"));
    expect(screen.getByRole("textbox", { name: "Name" })).toHaveFocus();
    expect(body().scrollTop).toBe(0);
  });
});

it("opens on its own first field while a toast, a dialog too, lies behind it in the page", async () => {
  const toast = document.createElement("div");
  toast.setAttribute("role", "dialog");
  toast.tabIndex = 0;
  const form = (open: boolean) => (
    <StepDialog open={open} title="Create key" submitLabel="Create key" steps={[{ id: "key", content: <input aria-label="Name" /> }]} />
  );
  const { rerender } = render(form(false));
  rerender(form(true));
  document.body.append(toast);
  await frames();
  expect(screen.getByRole("textbox", { name: "Name" })).toHaveFocus();
  toast.remove();
});
