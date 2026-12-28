import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createRef, useState } from "react";
import { TagInput } from "./tag-input.js";
import { Dialog } from "../dialog/dialog.js";

describe("TagInput", () => {
  it("reports the text typed before it becomes a tag, and an empty draft once it does", async () => {
    const onDraft = vi.fn();
    render(<TagInput aria-label="Emails" onInputValueChange={onDraft} />);
    await userEvent.type(screen.getByRole("textbox", { name: "Emails" }), "ada@example.com");
    expect(onDraft).toHaveBeenLastCalledWith("ada@example.com");
    await userEvent.tab();
    expect(onDraft).toHaveBeenLastCalledWith("");
    expect(screen.getByText("ada@example.com")).toBeInTheDocument();
  });
  it("adds a tag at a separator or Enter, skips duplicates, and removes the last with two presses of Backspace", async () => {
    const onChange = vi.fn();
    render(<TagInput aria-label="Emails" placeholder="Add emails" onValueChange={onChange} />);
    const input = screen.getByRole("textbox", { name: "Emails" });
    expect(input).toHaveAttribute("placeholder", "Add emails");
    await userEvent.type(input, "ada@example.com,lin@example.com{Enter}ada@example.com ");
    expect(onChange).toHaveBeenLastCalledWith(["ada@example.com", "lin@example.com"]);
    expect(input).not.toHaveAttribute("placeholder");
    await userEvent.type(input, "{Backspace}");
    expect(onChange).toHaveBeenLastCalledWith(["ada@example.com", "lin@example.com"]);
    expect(screen.getByRole("status")).toHaveTextContent("lin@example.com selected. Press Enter to change it or Backspace to remove it.");
    await userEvent.type(input, "{Backspace}");
    expect(onChange).toHaveBeenLastCalledWith(["ada@example.com"]);
    expect(screen.getByRole("status")).toHaveTextContent("Removed lin@example.com");
  });

  it("moves through the tags with the arrows from the start of the field, and Escape lets go", async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<TagInput aria-label="Emails" defaultValue={["ada@example.com", "lin@example.com", "sam@example.com"]} onValueChange={onChange} />);
    const input = screen.getByRole("textbox", { name: "Emails" });
    await user.click(input);
    await user.keyboard("{ArrowLeft}{ArrowLeft}");
    expect(screen.getByRole("status")).toHaveTextContent("lin@example.com selected");
    expect(screen.getByText("lin@example.com").closest("[data-force]")).toHaveAttribute("data-force", "focus");
    await user.keyboard("{ArrowRight}{ArrowRight}");
    expect(screen.getByRole("status")).toBeEmptyDOMElement();
    await user.keyboard("{ArrowLeft}{Escape}{Delete}");
    expect(onChange).not.toHaveBeenCalled();
    await user.keyboard("{ArrowLeft}{Delete}");
    expect(onChange).toHaveBeenLastCalledWith(["ada@example.com", "lin@example.com"]);
    expect(input).toHaveFocus();
  });

  it("returns focus to the field after a tag's remove button, and says what went", async () => {
    const user = userEvent.setup();
    render(<TagInput aria-label="Emails" defaultValue={["ada@example.com", "lin@example.com"]} />);
    await user.click(screen.getByRole("button", { name: "Remove ada@example.com" }));
    expect(screen.getByRole("textbox", { name: "Emails" })).toHaveFocus();
    expect(screen.getByRole("status")).toHaveTextContent("Removed ada@example.com");
    expect(screen.queryByText("ada@example.com")).toBeNull();
  });

  it("splits pasted lists and adds the draft on blur", async () => {
    const onChange = vi.fn();
    render(<TagInput aria-label="Emails" name="emails" onValueChange={onChange} />);
    const input = screen.getByRole("textbox", { name: "Emails" });
    fireEvent.paste(input, { clipboardData: { getData: () => "a@example.com; b@example.com\nc@example.com" } });
    expect(onChange).toHaveBeenLastCalledWith(["a@example.com", "b@example.com", "c@example.com"]);
    fireEvent.paste(input, { clipboardData: { getData: () => "single" } });
    expect(onChange).toHaveBeenCalledTimes(1);
    fireEvent.paste(input, { clipboardData: { getData: () => "e@example.com\tf@example.com" } });
    expect(onChange).toHaveBeenLastCalledWith(["a@example.com", "b@example.com", "c@example.com", "e@example.com", "f@example.com"]);
    await userEvent.clear(input);
    await userEvent.type(input, "d@example.com");
    await userEvent.tab();
    expect(onChange).toHaveBeenLastCalledWith(["a@example.com", "b@example.com", "c@example.com", "e@example.com", "f@example.com", "d@example.com"]);
    expect(document.querySelector('input[type="hidden"]')).toHaveValue("a@example.com,b@example.com,c@example.com,e@example.com,f@example.com,d@example.com");
  });

  it("removes a tag with its button and keeps a controlled value", async () => {
    const onChange = vi.fn();
    render(<TagInput aria-label="Tags" value={["prod", "eu"]} onValueChange={onChange} />);
    await userEvent.click(screen.getByRole("button", { name: "Remove prod" }));
    expect(onChange).toHaveBeenCalledWith(["eu"]);
    expect(screen.getByText("prod")).toBeInTheDocument();
  });

  it("marks invalid tags and the field, with the first message as the error", () => {
    render(<TagInput label="Emails" defaultValue={["ok@example.com", "nope"]} validate={(t) => (t.includes("@") ? true : `${t} is not an email`)} />);
    expect(screen.getByRole("textbox", { name: "Emails" })).toHaveAttribute("aria-invalid", "true");
    expect(screen.getAllByText("nope is not an email").length).toBeGreaterThan(0);
  });

  it("is read-only when disabled, focuses its input on a press of the frame, and forwards its ref", () => {
    const ref = createRef<HTMLInputElement>();
    const { container, rerender } = render(<TagInput ref={ref} aria-label="Tags" defaultValue={["prod"]} />);
    const frame = container.querySelector("[class*='material-field']")!;
    fireEvent.mouseDown(frame);
    expect(ref.current).toHaveFocus();
    const fnRef = vi.fn();
    rerender(<TagInput ref={fnRef} disabled aria-label="Tags" defaultValue={["prod"]} data-force="hover" />);
    expect(fnRef).toHaveBeenCalled();
    expect(screen.queryByRole("button", { name: "Remove prod" })).toBeNull();
    expect(container.querySelector("[data-disabled]")).toHaveAttribute("data-force", "hover");
  });

  it("splits pasted text only at its own separators", () => {
    const onChange = vi.fn();
    render(<TagInput aria-label="Models" separators={[","]} onValueChange={onChange} />);
    const input = screen.getByRole("textbox", { name: "Models" });
    fireEvent.paste(input, { clipboardData: { getData: () => "gpt 4o" } });
    expect(onChange).not.toHaveBeenCalled();
    fireEvent.paste(input, { clipboardData: { getData: () => "claude-sonnet,gpt-4o" } });
    expect(onChange).toHaveBeenLastCalledWith(["claude-sonnet", "gpt-4o"]);
  });

  it("is required until it holds a tag", () => {
    const { rerender } = render(<TagInput aria-label="Emails" required value={[]} />);
    expect(screen.getByRole("textbox", { name: "Emails" })).toBeRequired();
    rerender(<TagInput aria-label="Emails" required value={["ada@example.com"]} />);
    const input = screen.getByRole("textbox", { name: "Emails" });
    expect(input).not.toHaveAttribute("required");
    expect(input).toHaveAttribute("aria-required", "true");
  });

  const field = (name = "Emails") => screen.getByRole<HTMLInputElement>("textbox", { name });
  const names = () => screen.queryAllByRole("button", { name: /^Remove / }).map((b) => b.getAttribute("aria-label")?.slice(7));
  const isEmail = (v: string) => /^\S+@\S+\.\S+$/.test(v) || `${v} is not an email`;

  it("turns a pressed tag back into text in its own place, and Escape or Enter puts it there again", async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<TagInput label="Emails" defaultValue={["ada@example.com", "lin@example", "sam@example.com"]} validate={isEmail} onValueChange={onChange} />);
    await user.click(screen.getByRole("button", { name: "Change lin@example" }));
    expect(field()).toHaveFocus();
    expect(field()).toHaveValue("lin@example");
    expect(field().selectionStart).toBe(11);
    expect(screen.getByText("lin@example is not an email")).toBeInTheDocument();
    await user.keyboard("{Escape}");
    expect(onChange, "it never left the value").not.toHaveBeenCalled();
    expect(names()).toEqual(["ada@example.com", "lin@example", "sam@example.com"]);
    expect(field()).toHaveValue("");
    await user.click(screen.getByRole("button", { name: "Change lin@example" }));
    await user.keyboard(".com");
    expect(field()).not.toHaveAttribute("aria-invalid");
    await user.keyboard("{Enter}");
    expect(onChange).toHaveBeenLastCalledWith(["ada@example.com", "lin@example.com", "sam@example.com"]);
    expect(screen.queryByText("lin@example is not an email")).toBeNull();
    await user.keyboard("next@example.com,");
    expect(names()).toEqual(["ada@example.com", "lin@example.com", "sam@example.com", "next@example.com"]);
  });

  it("changes a tag by keyboard, keeps what was being typed, and takes out one that is emptied", async () => {
    const user = userEvent.setup();
    render(<TagInput aria-label="Emails" defaultValue={["ada@example.com", "lin@example.com"]} />);
    await user.click(field());
    await user.keyboard("{ArrowLeft}{ArrowLeft}{Enter}");
    expect(field()).toHaveValue("ada@example.com");
    expect(screen.getByRole("status")).toHaveTextContent("Changing ada@example.com");
    await user.clear(field());
    await user.keyboard("{Enter}");
    expect(names()).toEqual(["lin@example.com"]);
    await user.keyboard("sam@example.com");
    await user.click(screen.getByRole("button", { name: "Change lin@example.com" }));
    expect(names()).toEqual(["sam@example.com"]);
    await user.click(screen.getByRole("button", { name: "Remove sam@example.com" }));
    expect(field()).toHaveValue("lin@example.com");
    await user.tab();
    expect(names()).toEqual(["lin@example.com"]);
  });

  it("takes a long text without an address in it at once", () => {
    const onValueChange = vi.fn();
    render(<TagInput aria-label="Emails" onValueChange={onValueChange} />);
    const text = `<${"!@".repeat(50_000)}`;
    const start = performance.now();
    fireEvent.paste(screen.getByRole("textbox", { name: "Emails" }), { clipboardData: { getData: () => `${text}, a@example.com` } });
    expect(performance.now() - start).toBeLessThan(1_000);
    expect(onValueChange).toHaveBeenLastCalledWith([text, "a@example.com"]);
  });

  it("takes pasted text where the cursor stands, once each, with other keyboards' commas and names around addresses", async () => {
    const user = userEvent.setup();
    render(<TagInput aria-label="Emails" />);
    await user.click(field());
    await user.keyboard("old");
    await user.tripleClick(field());
    await user.paste("a@example.com, a@example.com\nb@example.com");
    expect(names()).toEqual(["a@example.com", "b@example.com"]);
    await user.paste("c@example.com，d@example.com、e@example.com；f@example.com");
    await user.paste('"Park, Lin" <lin@example.com>, Ada Lovelace <ada@example.com>; <sam@example.com>');
    expect(names().slice(2)).toEqual([
      "c@example.com",
      "d@example.com",
      "e@example.com",
      "f@example.com",
      "lin@example.com",
      "ada@example.com",
      "sam@example.com",
    ]);
    expect(screen.getByRole("status")).toHaveTextContent("Added 3");
    await user.keyboard("ada@example.com,");
    expect(screen.getByRole("status")).toHaveTextContent("ada@example.com is already there");
  });

  it("splits what is typed at a separator anywhere in it, and leaves the rest with the cursor before it", async () => {
    const user = userEvent.setup();
    render(<TagInput aria-label="Emails" />);
    await user.click(field());
    await user.keyboard("onetwo{ArrowLeft}{ArrowLeft}{ArrowLeft},");
    expect(names()).toEqual(["one"]);
    expect(field()).toHaveValue("two");
    expect(field().selectionStart).toBe(0);
  });

  it("waits for an input method to finish before it splits, and leaves it Enter", () => {
    render(<TagInput aria-label="Tags" />);
    const input = field("Tags");
    fireEvent.compositionStart(input);
    fireEvent.input(input, { target: { value: "ni hao" }, isComposing: true });
    expect(names()).toEqual([]);
    fireEvent.keyDown(input, { key: "Enter", isComposing: true });
    expect(input).toHaveValue("ni hao");
    fireEvent.input(input, { target: { value: "你好，" }, isComposing: true });
    fireEvent.compositionEnd(input);
    expect(names()).toEqual(["你好"]);
    expect(input).toHaveValue("");
  });

  it("is one stop for Tab, says how many it holds, and a held Backspace takes no tag", async () => {
    const user = userEvent.setup();
    render(<TagInput aria-label="Emails" defaultValue={["ada@example.com", "lin@example.com"]} />);
    await user.tab();
    expect(field()).toHaveFocus();
    expect(field()).toHaveAccessibleDescription("2 entries, reached with the left arrow key");
    await user.keyboard("x{Backspace>9/}");
    expect(names()).toEqual(["ada@example.com", "lin@example.com"]);
    await user.tab();
    expect(document.body).toHaveFocus();
  });

  it("keeps what is typed while another window has the focus", () => {
    render(<TagInput aria-label="Emails" />);
    field().focus();
    fireEvent.change(field(), { target: { value: "ada@exam" } });
    fireEvent.blur(field());
    expect(field()).toHaveValue("ada@exam");
  });

  it("shows why the chosen tag is wrong, and leaves a finger's keyboard down when a tag is taken out", async () => {
    const user = userEvent.setup();
    render(<TagInput label="Emails" defaultValue={["one", "two", "ada@example.com"]} validate={isEmail} />);
    expect(screen.getByText("one is not an email")).toBeInTheDocument();
    await user.pointer({ keys: "[TouchA]", target: screen.getByRole("button", { name: "Remove ada@example.com" }) });
    expect(field()).not.toHaveFocus();
    await user.click(field());
    await user.keyboard("{ArrowLeft}");
    expect(screen.getByText("two is not an email")).toBeInTheDocument();
    await user.keyboard("{ArrowLeft}");
    expect(screen.getByText("one is not an email")).toBeInTheDocument();
  });

  it("can be read only or off with its reason, and nothing in it can be pressed then", async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    const { rerender } = render(<TagInput aria-label="Emails" name="emails" readOnly defaultValue={["ada@example.com"]} onValueChange={onChange} />);
    expect(field()).toHaveAttribute("readonly");
    await user.type(field(), "x,{Backspace}{Backspace}");
    fireEvent.paste(field(), { clipboardData: { getData: () => "a,b" } });
    rerender(
      <TagInput label="Emails" name="emails" disabled disabledReason="Only owners invite." defaultValue={["ada@example.com"]} onValueChange={onChange} />,
    );
    expect(field()).toHaveAttribute("aria-disabled", "true");
    expect(field()).toHaveAccessibleDescription("Only owners invite.");
    await user.type(field(), "x,{Backspace}{Backspace}");
    expect(onChange).not.toHaveBeenCalled();
    expect(screen.queryByRole("button")).toBeNull();
    expect(document.querySelector('input[type="hidden"]')).toBeDisabled();
  });

  describe("a tag that is being changed", () => {
    function Limit({ onSave }: { onSave: (alerts: string[]) => void }) {
      const [alerts, setAlerts] = useState(["50", "80", "100"]);
      return (
        <Dialog open title="Edit limit" onSubmit={() => onSave(alerts)} submitLabel="Save">
          <TagInput aria-label="Alert at" value={alerts} onValueChange={setAlerts} />
        </Dialog>
      );
    }

    it("stays in the value until another takes its place in one step, so nothing saved meanwhile loses it", async () => {
      const user = userEvent.setup();
      const onChange = vi.fn();
      const { container } = render(<TagInput aria-label="Emails" name="alerts" defaultValue={["50", "80", "100"]} onValueChange={onChange} />);
      const saved = () => container.querySelector<HTMLInputElement>('input[name="alerts"]')?.value;
      await user.click(screen.getByRole("button", { name: "Change 80" }));
      await user.clear(field());
      await user.keyboard("9");
      expect(onChange).not.toHaveBeenCalled();
      expect(saved()).toBe("50,80,100");
      await user.keyboard("0{Enter}");
      expect(onChange.mock.calls).toEqual([[["50", "90", "100"]]]);
      expect(saved()).toBe("50,90,100");
    });

    it("keeps another one that is removed meanwhile out, and itself in", async () => {
      const user = userEvent.setup();
      const onChange = vi.fn();
      render(<TagInput aria-label="Emails" defaultValue={["50", "80", "100"]} onValueChange={onChange} />);
      await user.click(screen.getByRole("button", { name: "Change 80" }));
      await user.click(screen.getByRole("button", { name: "Remove 50" }));
      expect(onChange).toHaveBeenLastCalledWith(["80", "100"]);
      await user.keyboard("{Escape}");
      expect(names()).toEqual(["80", "100"]);
    });

    it.each(["Meta", "Control"])("takes %s and Enter itself, so the form is saved with the new one by the next press", async (key) => {
      const user = userEvent.setup();
      const onSave = vi.fn();
      render(<Limit onSave={onSave} />);
      await user.click(await screen.findByRole("button", { name: "Change 80" }));
      const input = screen.getByRole("textbox", { name: "Alert at" });
      await user.clear(input);
      await user.keyboard(`90{${key}>}{Enter}{/${key}}`);
      expect(onSave).not.toHaveBeenCalled();
      await user.keyboard(`{${key}>}{Enter}{/${key}}`);
      expect(onSave).toHaveBeenCalledExactlyOnceWith(["50", "90", "100"]);
    });
  });
});
