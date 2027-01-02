import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { Dialog, DialogScope } from "@logicplanes/taso/dialog";
import { StepDialog } from "./step-dialog.js";
import { Button } from "@logicplanes/taso/button";

const SECRET = "sk-kso-example-secret";

beforeEach(() => vi.useFakeTimers({ toFake: ["requestAnimationFrame", "cancelAnimationFrame"] }));
afterEach(() => vi.useRealTimers());

const frames = () => act(() => vi.runAllTimersAsync());

function CreateKeyFlow({ open, onClose }: { open: boolean; onClose: () => void }) {
  const [name, setName] = useState("");
  const [created, setCreated] = useState<string | null>(null);
  if (created)
    return (
      <Dialog open={open} onOpenChange={(o) => !o && onClose()} title="Key created" footer={<Button onClick={onClose}>Done</Button>}>
        <p>{created}</p>
      </Dialog>
    );
  return (
    <StepDialog
      open={open}
      onOpenChange={(o) => !o && onClose()}
      title="Create key"
      submitLabel="Create key"
      onSubmit={() => setCreated(SECRET)}
      steps={[
        { id: "name", title: "What is it for?", content: <input aria-label="Name" value={name} onChange={(e) => setName(e.target.value)} /> },
        { id: "expiry", title: "When does it expire?", content: <p>In 90 days</p> },
      ]}
    />
  );
}

function KeysPage({ scoped = true }: { scoped?: boolean }) {
  const [open, setOpen] = useState(false);
  const flow = <CreateKeyFlow open={open} onClose={() => setOpen(false)} />;
  return (
    <>
      <Button onClick={() => setOpen(true)}>New key</Button>
      {scoped ? <DialogScope open={open}>{flow}</DialogScope> : flow}
    </>
  );
}

async function createKey() {
  await userEvent.click(screen.getByRole("button", { name: "New key" }));
  await frames();
  await userEvent.type(screen.getByRole("textbox", { name: "Name" }), "checkout-web");
  await userEvent.click(screen.getByRole("button", { name: "Continue" }));
  await frames();
  await userEvent.click(screen.getByRole("button", { name: "Create key" }));
  await frames();
}

function holdAnimations() {
  let finish = () => undefined as void;
  const finished = new Promise<void>((resolve) => {
    finish = resolve;
  });
  const running = { finished } as unknown as Animation;
  const spy = vi.spyOn(Element.prototype, "getAnimations").mockImplementation(function (this: Element) {
    return this.closest("[data-ending-style]") ? [running] : [];
  });
  return {
    finish: async () => {
      finish();
      await frames();
    },
    restore: () => spy.mockRestore(),
  };
}

describe("DialogScope", () => {
  it("opens a flow whose result lived beside its dialog on the first step again, without the secret", async () => {
    render(<KeysPage />);
    await createKey();
    expect(screen.getByRole("dialog", { name: "Key created" })).toHaveTextContent(SECRET);
    await userEvent.click(screen.getByRole("button", { name: "Done" }));
    await frames();
    expect(screen.queryByText(SECRET)).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "New key" }));
    await frames();
    expect(screen.getByRole("dialog", { name: "Create key" })).toHaveTextContent("Step 1 of 2");
    expect(screen.getByRole("textbox", { name: "Name" })).toHaveValue("");
    expect(document.body).not.toHaveTextContent(SECRET);
  });

  it("shows the old result again without a scope, the bug it prevents", async () => {
    render(<KeysPage scoped={false} />);
    await createKey();
    await userEvent.click(screen.getByRole("button", { name: "Done" }));
    await frames();
    await userEvent.click(screen.getByRole("button", { name: "New key" }));
    await frames();
    expect(screen.getByRole("dialog", { name: "Key created" })).toHaveTextContent(SECRET);
  });

  it("starts fresh after cancelling half-way", async () => {
    render(<KeysPage />);
    await userEvent.click(screen.getByRole("button", { name: "New key" }));
    await frames();
    await userEvent.type(screen.getByRole("textbox", { name: "Name" }), "checkout-web");
    await userEvent.click(screen.getByRole("button", { name: "Continue" }));
    await frames();
    await userEvent.keyboard("{Escape}");
    await frames();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "New key" }));
    await frames();
    expect(screen.getByRole("heading", { name: "What is it for?" })).toBeVisible();
    expect(screen.getByRole("textbox", { name: "Name" })).toHaveValue("");
  });

  it("keeps the content while the dialog animates out and forgets it once the dialog is gone", async () => {
    const animations = holdAnimations();
    try {
      render(<KeysPage />);
      await createKey();
      await userEvent.click(screen.getByRole("button", { name: "Done" }));
      await frames();
      expect(screen.getByText(SECRET)).toBeInTheDocument();
      expect(screen.queryByRole("heading", { name: "What is it for?" })).not.toBeInTheDocument();
      await animations.finish();
      await waitFor(() => expect(screen.queryByText(SECRET)).not.toBeInTheDocument());
    } finally {
      animations.restore();
    }
  });

  it("starts a new session for a flow reopened before its dialog has finished closing", async () => {
    const animations = holdAnimations();
    try {
      render(<KeysPage />);
      await createKey();
      await userEvent.click(screen.getByRole("button", { name: "Done" }));
      await frames();
      expect(screen.getByText(SECRET)).toBeInTheDocument();
      await userEvent.click(screen.getByRole("button", { name: "New key", hidden: true }));
      await frames();
      expect(screen.queryByText(SECRET)).not.toBeInTheDocument();
      expect(screen.getByRole("textbox", { name: "Name" })).toHaveValue("");
    } finally {
      animations.restore();
    }
  });
});
