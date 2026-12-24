import { useState } from "react";
import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Input, SettingsGroup } from "@logicplanes/kaeso-ui";
import { CopyRow, CopyValue, EmptyRow, SavedField, useDraft } from "./setting-controls";

function Name({ saved, onSave, saving = false }: { saved: string; onSave: (name: string) => void; saving?: boolean }) {
  const draft = useDraft(saved);
  return (
    <SavedField
      changed={draft.changed}
      reason={draft.value.trim() ? undefined : "Enter a name"}
      saving={saving}
      onSave={() => onSave(draft.value)}
      onReset={draft.reset}
    >
      <Input aria-label="Name" value={draft.value} onChange={(e) => draft.edit(e.target.value)} />
    </SavedField>
  );
}

// The setting as the page has it: what was saved comes back as the new value.
function Setting({ onSave = vi.fn(), from = "Agents" }: { onSave?: (name: string) => void; from?: string }) {
  const [saved, setSaved] = useState(from);
  return (
    <>
      <Name
        saved={saved}
        onSave={(name) => {
          onSave(name);
          setSaved(name);
        }}
      />
      <button type="button" onClick={() => setSaved("Renamed elsewhere")}>
        Rename elsewhere
      </button>
    </>
  );
}

const save = () => screen.queryByRole("button", { name: "Save" });

describe("SavedField", () => {
  it("shows Save only while there is a change, and Escape takes the change back", async () => {
    const user = userEvent.setup();
    render(<Setting />);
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
    render(<Setting onSave={onSave} />);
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
    render(<Setting />);
    await user.type(screen.getByRole("textbox", { name: "Name" }), "!");
    await user.tab();
    expect(save()).toHaveFocus();
    await user.keyboard("{Enter}");
    expect(save()).not.toBeInTheDocument();
    expect(screen.getByRole("textbox", { name: "Name" })).toHaveFocus();
  });

  it("keeps Save, busy, while the change is saved", () => {
    render(<Name saved="Agents" onSave={vi.fn()} saving />);
    expect(screen.getByRole("button", { name: /Save/ })).toHaveAttribute("aria-busy", "true");
  });

  it("says under the field why the server refused the change", () => {
    render(
      <SavedField changed error="That name is taken." saving={false} onSave={vi.fn()} onReset={vi.fn()}>
        <Input aria-label="Name" defaultValue="Support" />
      </SavedField>,
    );
    expect(screen.getByRole("textbox", { name: "Name" })).toHaveAccessibleDescription(expect.stringContaining("That name is taken."));
    expect(save()).toBeEnabled();
  });

  it("follows a value that changes elsewhere, without offering to save the old one", async () => {
    const user = userEvent.setup();
    render(<Setting />);
    await user.click(screen.getByRole("button", { name: "Rename elsewhere" }));
    expect(screen.getByRole("textbox", { name: "Name" })).toHaveValue("Renamed elsewhere");
    expect(save()).not.toBeInTheDocument();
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
