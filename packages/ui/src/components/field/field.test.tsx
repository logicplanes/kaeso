import { useState, type ReactNode } from "react";
import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Combobox } from "../combobox/combobox.js";
import { DatePicker } from "../date-picker/date-picker.js";
import { TimeInput } from "../date-picker/time-input.js";
import { Dialog } from "../dialog/dialog.js";
import { Input } from "../input/input.js";
import { NumberInput } from "../input/number-input.js";
import { OTPInput } from "../input/otp-input.js";
import { TagInput } from "../input/tag-input.js";
import { Textarea } from "../input/textarea.js";
import { Radio, RadioGroup } from "../radio/radio.js";
import { Select } from "../select/select.js";
import { Field, Fieldset } from "./field.js";
import { withField } from "./use-field-control.js";

describe("labels", () => {
  it("Input's label names its input", () => {
    render(<Input label="Name" description="Shown in request logs." />);
    expect(screen.getByLabelText("Name")).toBeInstanceOf(HTMLInputElement);
    expect(screen.getByLabelText("Name")).toHaveAccessibleDescription("Shown in request logs.");
  });
  it("Select's label names its trigger", () => {
    render(<Select label="Project" options={[{ value: "a", label: "Checkout assistant" }]} defaultValue="a" />);
    expect(screen.getByRole("combobox", { name: /Project/ })).toBeInTheDocument();
  });
  it("Field names the control inside it", () => {
    render(
      <Field label="Email">
        <Input type="email" />
      </Field>,
    );
    expect(screen.getByLabelText("Email")).toBeInstanceOf(HTMLInputElement);
  });
  it("shrinks inside a row on a phone instead of pushing its row past the screen, in either layout", () => {
    const { container } = render(
      <>
        <Field label="Project name">
          <Input />
        </Field>
        <Field label="Time zone" layout="horizontal">
          <Input />
        </Field>
      </>,
    );
    for (const field of container.children) expect(field).toHaveClass("min-w-0");
  });
});

describe("errors", () => {
  it("shows the error under the control, marks the control and describes it to a screen reader", () => {
    render(<Input label="Monthly budget" error="Enter an amount of 0 or more." />);
    const input = screen.getByLabelText("Monthly budget");
    expect(input).toHaveAttribute("aria-invalid", "true");
    expect(input).toHaveAccessibleDescription("Enter an amount of 0 or more.");
    const message = screen.getByText("Enter an amount of 0 or more.");
    expect(message).not.toHaveClass("sr-only");
    expect(message).toHaveClass("text-danger-text");
    expect(screen.queryByRole("alert")).toBeNull();
  });
  it("marks a control invalid without any text", () => {
    render(
      <Field label="Name" invalid>
        <Input />
      </Field>,
    );
    expect(screen.getByLabelText("Name")).toHaveAttribute("aria-invalid", "true");
  });
});

describe("required", () => {
  it("marks the native control required, with or without a label", () => {
    render(
      <>
        <Input label="Project name" required />
        <Input aria-label="Search projects" required />
        <Textarea label="Notes" required />
        <Textarea aria-label="Reason" required />
      </>,
    );
    expect(screen.getByRole("textbox", { name: "Project name" })).toBeRequired();
    expect(screen.getByRole("textbox", { name: "Search projects" })).toBeRequired();
    expect(screen.getByRole("textbox", { name: "Notes" })).toBeRequired();
    expect(screen.getByRole("textbox", { name: "Reason" })).toBeRequired();
  });

  it("names a fieldset by its legend and describes it by its description", () => {
    render(
      <Fieldset legend="New key" description="Keys authenticate your applications.">
        <Field label="Name">
          <Input />
        </Field>
      </Fieldset>,
    );
    const group = screen.getByRole("group", { name: "New key" });
    expect(group).toHaveAccessibleDescription("Keys authenticate your applications.");
  });

  it("dims a disabled field's label and says when it is optional", () => {
    const { container } = render(
      <Field label="Rate limit" optional disabled>
        <Input />
      </Field>,
    );
    const label = container.querySelector("label");
    expect(label).toHaveAttribute("data-disabled");
    expect(label).toHaveTextContent("Rate limitOptional");
    expect(screen.getByRole("textbox", { name: "Rate limit Optional" })).toBeInTheDocument();
  });

  it("sets the label as large as the value it names, optional at the line's end, and a legend as a section's head without a line", () => {
    render(
      <>
        <Fieldset legend="Limits">
          <Field label="Requests per minute" optional description="Across every key in the project.">
            <Input />
          </Field>
        </Fieldset>
        <Fieldset legend="New key" description="Keys authenticate your applications.">
          <Input aria-label="Key name" />
        </Fieldset>
      </>,
    );
    const label = screen.getByText("Requests per minute").closest("label");
    expect(label).toHaveClass("text-body", "font-medium", "justify-between");
    expect(screen.getByText("Optional")).toHaveClass("text-fg-secondary");
    expect(screen.getByText("Across every key in the project.")).toHaveClass("text-small", "text-fg-secondary");
    expect(screen.getByText("Limits")).toHaveClass("text-body-lg", "font-semibold");
    expect(document.querySelector(".hairline-b-strong")).toBeNull();
  });

  it("puts the label beside the control where the field itself has the room, whatever the window has", () => {
    const { container } = render(
      <Field label="Time zone" layout="horizontal">
        <Input />
      </Field>,
    );
    expect(container.firstChild).toHaveClass("@container");
    expect(screen.getByText("Time zone")).toHaveClass("w-240", "@max-settings-row:basis-full");
  });
});

describe("a field that is off", () => {
  it("turns off what stands in it, unless that says otherwise", () => {
    render(
      <Field label="Rate limit" disabled>
        <Input aria-label="Text" />
        <Textarea aria-label="Lines" />
        <NumberInput aria-label="Number" />
        <Select aria-label="Choice" options={[{ value: "a", label: "A" }]} />
        <Combobox aria-label="Search" options={[]} />
        <TagInput aria-label="Tags" />
        <OTPInput aria-label="Code" />
        <TimeInput aria-label="Time" />
        <DatePicker aria-label="Day" />
        <Input aria-label="Still on" disabled={false} />
      </Field>,
    );
    const all = [...document.querySelectorAll<HTMLInputElement>("input:not([type=hidden], [aria-hidden=true]), textarea, button[role=combobox]")];
    expect(all.filter((e) => !e.disabled).map((e) => e.getAttribute("aria-label"))).toEqual(["Still on"]);
    expect(document.querySelector("[data-picker], button[aria-haspopup=dialog]")).toBeDisabled();
  });
});

describe("a message that comes and goes", () => {
  const controls: [string, (error: string | undefined) => ReactNode][] = [
    ["Input", (error) => <Input aria-label="It" error={error} />],
    ["NumberInput", (error) => <NumberInput aria-label="It" error={error} />],
    ["Textarea", (error) => <Textarea aria-label="It" error={error} />],
    ["Select", (error) => <Select aria-label="It" options={[{ value: "a", label: "A" }]} error={error} />],
    ["Combobox", (error) => <Combobox aria-label="It" options={[]} error={error} />],
    ["DatePicker", (error) => <DatePicker aria-label="It" error={error} />],
    ["a description", (description) => <Input aria-label="It" description={description} />],
  ];
  it.each(controls)("leaves the control, its focus and its cursor where they are without a visible label: %s", (_, control) => {
    const { container, rerender } = render(control(undefined));
    const el = container.querySelector<HTMLElement>("input:not([type=hidden], [aria-hidden=true]), textarea, button")!;
    el.focus();
    rerender(control("Enter another one."));
    expect(document.activeElement).toBe(el);
    expect(el).toHaveAccessibleDescription(/Enter another one\.$/);
    rerender(control(undefined));
    expect(document.activeElement).toBe(el);
    expect(el).not.toHaveAccessibleDescription(/Enter/);
  });

  it("lets one go on typing addresses when one of them is wrong", async () => {
    const user = userEvent.setup();
    render(<TagInput aria-label="Emails" validate={(v) => v.includes("@") || "Enter an email address."} />);
    await user.type(screen.getByRole("textbox"), "noor lin@example.com ");
    expect(screen.getByRole("textbox")).toHaveFocus();
    expect(screen.getByText("lin@example.com")).toBeInTheDocument();
    expect(screen.getByRole("textbox")).toHaveAccessibleDescription(/^Enter an email address\./);
  });

  it("wraps a control by hand as before", () => {
    render(<>{withField({ label: "Name", id: "name" }, <input id="name" />)}</>);
    expect(screen.getByLabelText("Name")).toBeInstanceOf(HTMLInputElement);
    expect(withField({}, "control")).toBe("control");
  });
});

describe("a form that is refused", () => {
  const TAKEN = "Another key has this name.";
  function CreateKey({ wrong, slow }: { wrong: ("name" | "where" | "budget")[]; slow?: Promise<void> }) {
    const [refused, setRefused] = useState<string[]>([]);
    const send = async () => {
      setRefused([]);
      await slow;
      setRefused(wrong);
    };
    const error = (field: string) => (refused.includes(field) ? TAKEN : undefined);
    return (
      <Dialog open onOpenChange={() => {}} title="Create key" onSubmit={() => void send()} footer={<button onClick={() => void send()}>Create</button>}>
        <Input label="Name" error={error("name")} />
        <Field label="Where" error={error("where")}>
          <RadioGroup aria-label="Where" defaultValue="b">
            <Radio value="a" label="Here" />
            <Radio value="b" label="There" />
          </RadioGroup>
        </Field>
        <NumberInput label="Budget" error={error("budget")} onBlur={() => {}} />
      </Dialog>
    );
  }

  it("takes the focus to the first field that is wrong, which reads its message", async () => {
    const user = userEvent.setup();
    render(<CreateKey wrong={["name", "budget"]} />);
    await user.click(screen.getByRole("button", { name: "Create" }));
    expect(screen.getByRole("textbox", { name: "Name" })).toHaveFocus();
    expect(screen.getByRole("textbox", { name: "Name" })).toHaveAccessibleDescription(TAKEN);
    await user.click(screen.getByRole("button", { name: "Create" }));
    expect(screen.getByRole("textbox", { name: "Name" })).toHaveFocus();
  });

  it("does so when it was sent with Enter from another field, and for a group of choices", async () => {
    const user = userEvent.setup();
    render(<CreateKey wrong={["where"]} />);
    await user.type(screen.getByRole("textbox", { name: "Name" }), "checkout-web{Enter}");
    expect(screen.getByRole("radio", { name: "There" })).toHaveFocus();
  });

  it("leaves the focus with whoever went on in the meantime", async () => {
    const user = userEvent.setup();
    let answer = () => {};
    const slow = new Promise<void>((done) => (answer = done));
    render(<CreateKey wrong={["name"]} slow={slow} />);
    await user.click(screen.getByRole("button", { name: "Create" }));
    await user.click(screen.getByRole("spinbutton", { name: "Budget" }));
    answer();
    expect(await screen.findByText(TAKEN)).toBeInTheDocument();
    expect(screen.getByRole("spinbutton", { name: "Budget" })).toHaveFocus();
  });

  it("holds nobody back who leaves a field that is checked on leaving", async () => {
    const user = userEvent.setup();
    function Checked() {
      const [error, setError] = useState<string>();
      return (
        <form>
          <Input label="Name" error={error} onBlur={() => setError("Enter a name.")} />
          <button type="button">Cancel</button>
        </form>
      );
    }
    render(<Checked />);
    await user.click(screen.getByRole("textbox"));
    await user.tab();
    expect(screen.getByText("Enter a name.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Cancel" })).toHaveFocus();
  });
});
