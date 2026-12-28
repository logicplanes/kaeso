import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import userEvent from "@testing-library/user-event";
import { Switch } from "./switch.js";
import { Field } from "../field/field.js";
import { Segmented } from "../segmented/segmented.js";
import { icons } from "../../icons/vocabulary.js";

describe("Switch", () => {
  it("toggles with a click and reports its state", async () => {
    const onChange = vi.fn();
    render(<Switch label="Send budget alerts" onCheckedChange={onChange} />);
    const s = screen.getByRole("switch", { name: "Send budget alerts" });
    expect(s).toHaveAttribute("aria-checked", "false");
    await userEvent.click(s);
    expect(onChange).toHaveBeenLastCalledWith(true);
    expect(s).toHaveAttribute("aria-checked", "true");
  });

  it("with a disabled reason, stays focusable and doesn't change", async () => {
    const onChange = vi.fn();
    render(<Switch aria-label="Require single sign-on" disabled disabledReason="Connect an identity provider first" onCheckedChange={onChange} />);
    const s = screen.getByRole("switch", { name: "Require single sign-on" });
    expect(s).toHaveAttribute("aria-disabled", "true");
    expect(s).not.toHaveAttribute("disabled");
    await userEvent.click(s);
    expect(onChange).not.toHaveBeenCalled();
    expect(s).toHaveAttribute("aria-checked", "false");
  });

  it("keeps focus when it becomes disabled with a reason while focused", () => {
    const { rerender } = render(<Switch aria-label="Require single sign-on" />);
    const s = screen.getByRole("switch", { name: "Require single sign-on" });
    s.focus();
    rerender(<Switch aria-label="Require single sign-on" disabled disabledReason="Connect an identity provider first" />);
    expect(document.activeElement).toBe(s);
    expect(s).toHaveAttribute("aria-disabled", "true");
    rerender(<Switch aria-label="Require single sign-on" />);
    expect(document.activeElement).toBe(s);
  });

  it("goes where it was pressed while that is saved, but says on or off only once it is set", async () => {
    const onChange = vi.fn();
    const { rerender } = render(<Switch aria-label="Require two-factor" checked={false} saving onCheckedChange={onChange} />);
    const s = screen.getByRole("switch", { name: "Require two-factor" });
    expect(s).toHaveAttribute("data-saving", "on");
    expect(s).toHaveAttribute("aria-busy", "true");
    expect(s, "it isn't required yet").not.toBeChecked();
    await userEvent.click(s);
    expect(onChange).not.toHaveBeenCalled();
    rerender(<Switch aria-label="Require two-factor" checked onCheckedChange={onChange} />);
    expect(s).toBeChecked();
    expect(s).not.toHaveAttribute("data-saving");
    rerender(<Switch aria-label="Require two-factor" checked saving={false} onCheckedChange={onChange} />);
    expect(s).toHaveAttribute("data-saving", "off");
    expect(s, "it is still required").toBeChecked();
  });

  it("draws a state being saved neither on nor off, with the thumb where it is going", () => {
    const css = readFileSync(join(__dirname, "../../styles/kaeso.css"), "utf8");
    const track = css.slice(css.indexOf("@utility choice-track {"), css.indexOf("@utility choice-thumb {"));
    const saving = track.indexOf("&[data-saving] {");
    expect(track.slice(saving)).toContain("background-color: var(--track-saving);");
    expect(saving, "after the on track, so it wins").toBeGreaterThan(track.indexOf("background-color: var(--track-on);"));
    expect(track.slice(saving)).toMatch(/--thumb-at: 0;[^]*&\[data-saving="on"\] \{\s*--thumb-at: 1;/);
  });

  it("says what is wrong with it under its label, whether it is on or off", () => {
    render(<Switch label="Also serves embeddings" description="At /v1/embeddings." error="The server has no such path." defaultChecked />);
    const s = screen.getByRole("switch", { name: "Also serves embeddings" });
    expect(s).toHaveAttribute("aria-invalid", "true");
    expect(s).toHaveAccessibleDescription("At /v1/embeddings. The server has no such path.");
    expect(screen.getByText("The server has no such path.")).toHaveClass("text-danger-text");
  });

  it("alone in a field, takes the field's name, notes and state, and a press on the label", async () => {
    const onChange = vi.fn();
    const field = (disabled: boolean) => (
      <Field label="Shared links" description="Anyone with the link can read them." error="Not allowed here." disabled={disabled}>
        <Switch onCheckedChange={onChange} />
      </Field>
    );
    const { rerender } = render(field(false));
    const s = screen.getByRole("switch", { name: "Shared links" });
    expect(s).toHaveAccessibleDescription("Anyone with the link can read them. Not allowed here.");
    expect(s).toHaveAttribute("aria-invalid", "true");
    await userEvent.click(screen.getByText("Shared links"));
    expect(onChange).toHaveBeenCalledWith(true);
    rerender(field(true));
    expect(s).toHaveAttribute("data-disabled");
  });

  it("keeps its own name and id in a field that holds several", () => {
    render(
      <Field label="Features" id="features">
        <Switch label="Embeddings" />
        <Switch aria-label="Images" />
      </Field>,
    );
    for (const name of ["Embeddings", "Images"]) expect(screen.getByRole("switch", { name })).not.toHaveAttribute("id", "features");
  });

  it("only read, doesn't change and offers no press; off, its words stay readable", async () => {
    const onChange = vi.fn();
    render(
      <>
        <Switch label="Response cache" readOnly defaultChecked onCheckedChange={onChange} />
        <Switch label="Keep media" disabled />
      </>,
    );
    const s = screen.getByRole("switch", { name: "Response cache" });
    await userEvent.click(screen.getByText("Response cache"));
    expect(onChange).not.toHaveBeenCalled();
    expect(s).toBeChecked();
    expect(s).toHaveClass("cursor-default");
    expect(screen.getByText("Keep media")).toHaveClass("text-fg-tertiary");
  });

  it("moves its thumb by its own travel per size, not Tailwind's translate that Safari replays on hover", () => {
    render(
      <>
        <Switch size="sm" aria-label="Small" defaultChecked />
        <Switch size="md" aria-label="Medium" defaultChecked />
        <Switch size="lg" aria-label="Large" defaultChecked />
      </>,
    );
    const thumbs = ["Small", "Medium", "Large"].map((name) => screen.getByRole("switch", { name }).firstElementChild as HTMLElement);
    expect(thumbs.map((t) => t.style.getPropertyValue("--k-thumb-travel"))).toEqual(["12px", "16px", "20px"]);
    for (const t of thumbs) {
      expect(t).toHaveClass("choice-thumb");
      expect(t.className).not.toMatch(/translate-x/);
    }
  });
});

describe("Segmented", () => {
  it("moves the selection with the arrow keys", async () => {
    const onChange = vi.fn();
    render(
      <Segmented
        aria-label="Period"
        defaultValue="7d"
        onValueChange={onChange}
        options={[
          { value: "24h", label: "24h" },
          { value: "7d", label: "7d" },
          { value: "30d", label: "30d" },
        ]}
      />,
    );
    screen.getByRole("radio", { name: "7d" }).focus();
    await userEvent.keyboard("{ArrowRight}");
    expect(onChange).toHaveBeenLastCalledWith("30d");
  });

  const PRESETS = [
    { value: "observer", label: "Observer" },
    { value: "builder", label: "Builder" },
    { value: "operator", label: "Operator" },
    { value: "full", label: "Full access" },
  ];
  const room = (width: number) => {
    const radios = (el: HTMLElement) => [...(el.parentElement?.querySelectorAll('[role="radio"]') ?? [])];
    return [
      vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockImplementation(function (this: HTMLElement) {
        return this.getAttribute("role") === "radio" ? 80 : 0;
      }),
      vi.spyOn(HTMLElement.prototype, "offsetLeft", "get").mockImplementation(function (this: HTMLElement) {
        return radios(this).indexOf(this) * 80;
      }),
      vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockImplementation(function (this: HTMLElement) {
        return this.getAttribute("role") === "radiogroup" ? width : 0;
      }),
    ];
  };

  it("stays still when its options fit", () => {
    const spies = room(320);
    try {
      render(<Segmented aria-label="Most an agent may do" defaultValue="full" options={PRESETS} />);
      const group = screen.getByRole("radiogroup", { name: "Most an agent may do" });
      expect(group).toHaveClass("max-w-full");
      expect(group).not.toHaveClass("overflow-x-auto");
      expect(group.scrollLeft).toBe(0);
    } finally {
      for (const s of spies) s.mockRestore();
    }
  });

  it("scrolls sideways when its options are wider than the room, keeping the chosen one in view", async () => {
    const spies = room(200);
    try {
      render(<Segmented aria-label="Most an agent may do" defaultValue="full" options={PRESETS} />);
      const group = screen.getByRole("radiogroup", { name: "Most an agent may do" });
      expect(group).toHaveClass("max-w-full", "overflow-x-auto", "overflow-y-hidden");
      expect(group.scrollLeft).toBe(120);
      await userEvent.click(screen.getByRole("radio", { name: "Observer" }));
      expect(group.scrollLeft).toBe(0);
      await userEvent.click(screen.getByRole("radio", { name: "Builder" }));
      expect(group.scrollLeft).toBe(0);
    } finally {
      for (const s of spies) s.mockRestore();
    }
  });

  it("names a segment by its label, and an icon-only one by its aria-label", () => {
    render(
      <Segmented
        aria-label="View"
        options={[
          { value: "list", label: "List", "aria-label": "Show as a list" },
          { value: "board", icon: icons.board, "aria-label": "Board" },
        ]}
      />,
    );
    expect(screen.getByRole("radio", { name: "List" })).not.toHaveAttribute("aria-label");
    expect(screen.getByRole("radio", { name: "Board" })).toBeInTheDocument();
  });

  it("names a switch by its label alone and describes it with its description", async () => {
    const onChange = vi.fn();
    render(<Switch label="Send budget alerts" description="An email when spend passes 80% of the budget." onCheckedChange={onChange} />);
    const control = screen.getByRole("switch", { name: "Send budget alerts" });
    expect(control).toHaveAccessibleDescription("An email when spend passes 80% of the budget.");
    await userEvent.click(screen.getByText("An email when spend passes 80% of the budget."));
    expect(onChange).toHaveBeenCalledWith(true);
  });

  it("draws the track and thumb from the shared choice utilities, rung like a field and ink when on", () => {
    render(
      <>
        <Switch aria-label="Require two-factor authentication" />
        <Switch aria-label="No limit" defaultChecked />
      </>,
    );
    for (const name of ["Require two-factor authentication", "No limit"]) {
      const track = screen.getByRole("switch", { name });
      expect(track).toHaveClass("choice-track", "focus-ring");
      expect(track).toHaveAttribute("data-choice");
      expect(track.firstElementChild).toHaveClass("choice-thumb");
    }
  });
});
