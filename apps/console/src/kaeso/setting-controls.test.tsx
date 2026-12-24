import { useState } from "react";
import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Input, SettingsGroup } from "@logicplanes/kaeso-ui";
import { CopyRow, CopyValue, EmptyRow, SavedField } from "./setting-controls";

function Name({ onSave, saving = false }: { onSave: (name: string) => void; saving?: boolean }) {
  const [saved, setSaved] = useState("Agents");
  const [draft, setDraft] = useState(saved);
  return (
    <SavedField
      changed={draft !== saved}
      reason={draft.trim() ? undefined : "Enter a name"}
      saving={saving}
      onSave={() => {
        onSave(draft);
        setSaved(draft);
      }}
      onReset={() => setDraft(saved)}
    >
      <Input aria-label="Name" value={draft} onChange={(e) => setDraft(e.target.value)} />
    </SavedField>
  );
}

const save = () => screen.queryByRole("button", { name: "Save" });

describe("SavedField", () => {
  it("shows Save only while there is a change, and Escape takes the change back", async () => {
    const user = userEvent.setup();
    render(<Name onSave={vi.fn()} />);
    const field = screen.getByRole("textbox", { name: "Name" });
    expect(save()).not.toBeInTheDocument();
    await user.type(field, "!");
    expect(save()).toBeEnabled();
    await user.keyboard("{Escape}");
    expect(field).toHaveValue("Agents");
    expect(save()).not.toBeInTheDocument();
  });

  it("saves with Enter, and only with a change that can be saved", async () => {
    const user = userEvent.setup();
    const onSave = vi.fn();
    render(<Name onSave={onSave} />);
    const field = screen.getByRole("textbox", { name: "Name" });
    await user.click(field);
    await user.keyboard("{Enter}");
    await user.clear(field);
    await user.keyboard("{Enter}");
    expect(onSave).not.toHaveBeenCalled();
    expect(save()).toHaveAttribute("aria-disabled", "true");
    await user.keyboard("Support{Enter}");
    expect(onSave).toHaveBeenCalledExactlyOnceWith("Support");
  });

  it("gives the keyboard back to the field when Save leaves with the change", async () => {
    const user = userEvent.setup();
    render(<Name onSave={vi.fn()} />);
    await user.type(screen.getByRole("textbox", { name: "Name" }), "!");
    await user.tab();
    expect(save()).toHaveFocus();
    await user.keyboard("{Enter}");
    expect(save()).not.toBeInTheDocument();
    expect(screen.getByRole("textbox", { name: "Name" })).toHaveFocus();
  });

  it("keeps Save, busy, while the change is saved", () => {
    render(<Name onSave={vi.fn()} saving />);
    expect(screen.getByRole("button", { name: /Save/ })).toBeInTheDocument();
  });
});

describe("values to copy", () => {
  it("shows an id whole, with a button the keyboard reaches that copies it", async () => {
    const user = userEvent.setup();
    render(<CopyValue value="proj_01m5p292xvef2v2ss387kgrvt2" label="Copy project id" />);
    expect(screen.getByText("proj_01m5p292xvef2v2ss387kgrvt2")).toBeInTheDocument();
    await user.tab();
    expect(screen.getByRole("button", { name: "Copy project id" })).toHaveFocus();
    await user.keyboard("{Enter}");
    expect(await navigator.clipboard.readText()).toBe("proj_01m5p292xvef2v2ss387kgrvt2");
  });

  it("puts an address under its title and hint, with what else the row does beside the copy button", () => {
    render(
      <SettingsGroup aria-label="Single sign-on">
        <CopyRow title="Redirect URL" hint="Register it at the provider." value="https://kaeso.example.com/callback" label="Copy redirect URL">
          <button type="button">Switch</button>
        </CopyRow>
      </SettingsGroup>,
    );
    expect(screen.getByText("Register it at the provider.")).toBeInTheDocument();
    expect(screen.getByText("https://kaeso.example.com/callback")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Copy redirect URL" }).parentElement).toContainElement(screen.getByRole("button", { name: "Switch" }));
  });
});

describe("EmptyRow", () => {
  it("says what is missing in one line, with the action that adds the first", () => {
    render(<EmptyRow action={<button type="button">Choose</button>}>No guardrails yet.</EmptyRow>);
    expect(screen.getByRole("group")).toHaveTextContent("No guardrails yet.");
    expect(screen.getByRole("group")).toContainElement(screen.getByRole("button", { name: "Choose" }));
  });
});
