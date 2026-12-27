import { afterEach, describe, expect, it, vi } from "vitest";
import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { LocaleProvider } from "../../i18n/index.js";
import { Textarea, type TextareaProps } from "./textarea.js";

const writtenDefault = (field: HTMLElement) => field.textContent;

function Controlled({ start = "", ...props }: TextareaProps & { start?: string }) {
  const [text, setText] = useState(start);
  return <Textarea aria-label="Prompt" {...props} value={text} onChange={(e) => setText(e.target.value)} />;
}

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

describe("Textarea", () => {
  it("stops growing at exactly maxRows of its own line height, so no line is cut at the bottom", () => {
    vi.spyOn(HTMLElement.prototype, "scrollHeight", "get").mockReturnValue(600);
    render(
      <Textarea
        aria-label="System prompt"
        mono
        maxRows={8}
        style={{ lineHeight: "18px", paddingTop: "10px", paddingBottom: "10px" }}
        defaultValue="You answer in one sentence."
      />,
    );
    expect(screen.getByRole("textbox", { name: "System prompt" }).style.height).toBe(`${8 * 18 + 20}px`);
  });

  it("keeps its rows while hidden, so a later step of a dialog shows it full height with its placeholder readable", () => {
    let observed: ResizeObserverCallback = () => {};
    vi.stubGlobal(
      "ResizeObserver",
      class {
        constructor(callback: ResizeObserverCallback) {
          observed = callback;
        }
        observe() {}
        disconnect() {}
      },
    );
    const frames: FrameRequestCallback[] = [];
    vi.stubGlobal("requestAnimationFrame", (run: FrameRequestCallback) => frames.push(run));
    const height = vi.spyOn(HTMLElement.prototype, "scrollHeight", "get").mockReturnValue(0);
    render(
      <div hidden>
        <Textarea
          label="Sample text"
          placeholder="Paste a prompt to see what the rules find"
          style={{ lineHeight: "20px", paddingTop: "10px", paddingBottom: "10px" }}
        />
      </div>,
    );
    const field = screen.getByRole("textbox", { name: "Sample text", hidden: true });
    expect(field).toHaveAttribute("rows", "3");
    expect(field.style.height).toBe("auto");

    height.mockReturnValue(80);
    act(() => {
      observed([], {} as ResizeObserver);
      for (const run of frames.splice(0)) run(0);
    });
    expect(field.style.height).toBe("80px");
  });
});

describe("Textarea in a form", () => {
  it("writes its text into the page once the form is reset, not with every key, so a long prompt stays quick to type in", async () => {
    render(
      <form aria-label="Prompt">
        <Controlled start="Answer in" />
      </form>,
    );
    const field = screen.getByRole<HTMLTextAreaElement>("textbox", { name: "Prompt" });
    await userEvent.type(field, " one sentence.");
    expect(field).toHaveValue("Answer in one sentence.");
    expect(writtenDefault(field)).toBe("Answer in");
    screen.getByRole<HTMLFormElement>("form").reset();
    expect(field).toHaveValue("Answer in one sentence.");
  });

  it("goes back to what it began with when the form is reset, and counts and measures that", async () => {
    vi.stubGlobal("requestAnimationFrame", (run: FrameRequestCallback) => (run(0), 1));
    render(
      <form aria-label="Role">
        <Textarea label="Description" defaultValue="Reads" maxLength={10} />
        <Textarea label="Another" />
      </form>,
    );
    const field = screen.getByRole("textbox", { name: "Description" });
    await userEvent.type(field, " costs");
    expect(screen.getByRole("status")).toHaveTextContent("10 of 10 characters");
    act(() => screen.getByRole<HTMLFormElement>("form").reset());
    expect(field).toHaveValue("Reads");
    expect(screen.getByRole("status")).toBeEmptyDOMElement();
  });

  it("leaves the reset of another form alone", () => {
    render(
      <>
        <form aria-label="Other" />
        <Controlled start="Answer" />
      </>,
    );
    screen.getByRole<HTMLFormElement>("form").reset();
    expect(screen.getByRole("textbox", { name: "Prompt" })).toHaveValue("Answer");
  });

  it("keeps the focus and the field itself when an error comes and goes", async () => {
    const { rerender } = render(<Textarea aria-label="Message" error={undefined} />);
    const field = screen.getByRole("textbox", { name: "Message" });
    await userEvent.type(field, "Hello");
    rerender(<Textarea aria-label="Message" error="Write at least ten characters." />);
    expect(screen.getByRole("textbox", { name: "Message" })).toBe(field);
    expect(field).toHaveFocus();
    expect(field).toHaveAccessibleDescription("Write at least ten characters.");
    rerender(<Textarea aria-label="Message" error={undefined} />);
    expect(screen.getByRole("textbox", { name: "Message" })).toBe(field);
    expect(field).not.toHaveAttribute("aria-invalid");
  });
});

describe("Textarea with a limit", () => {
  it("says how full it is once little room is left, and reads it out when nothing more fits", async () => {
    render(<Controlled start="1234567" maxLength={10} />);
    const field = screen.getByRole("textbox", { name: "Prompt" });
    expect(screen.queryByText("7 of 10 characters")).toBeNull();
    await userEvent.type(field, "8");
    expect(screen.getByText("8 of 10 characters")).toBeInTheDocument();
    expect(screen.getByRole("status")).toBeEmptyDOMElement();
    await userEvent.type(field, "9012");
    expect(field).toHaveValue("1234567890");
    expect(screen.getByRole("status")).toHaveTextContent("10 of 10 characters");
  });

  it("writes the numbers as the language does", () => {
    render(
      <LocaleProvider locale="de">
        <Textarea aria-label="Kommentar" maxLength={2000} defaultValue={"a".repeat(1900)} />
      </LocaleProvider>,
    );
    expect(screen.getByText(/1\.900 .+ 2\.000/)).toBeInTheDocument();
  });
});

describe("Textarea for code", () => {
  it("keeps the browser from marking, correcting and capitalizing what is typed", () => {
    render(
      <>
        <Textarea aria-label="Schema" mono />
        <Textarea aria-label="Comment" />
        <Textarea aria-label="Snippet" mono spellCheck />
      </>,
    );
    const schema = screen.getByRole("textbox", { name: "Schema" });
    expect(schema).toHaveAttribute("spellcheck", "false");
    expect(schema).toHaveAttribute("autocapitalize", "off");
    expect(schema).toHaveAttribute("autocorrect", "off");
    expect(screen.getByRole("textbox", { name: "Comment" })).not.toHaveAttribute("spellcheck");
    expect(screen.getByRole("textbox", { name: "Snippet" })).toHaveAttribute("spellcheck", "true");
  });
});

describe("Textarea's edges", () => {
  it("fades its text where there is more of it, and only there", () => {
    vi.spyOn(HTMLElement.prototype, "scrollHeight", "get").mockReturnValue(600);
    vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(176);
    render(<Textarea aria-label="Prompt" />);
    const field = screen.getByRole("textbox", { name: "Prompt" });
    const above = () => field.style.getPropertyValue("--scroll-area-overflow-y-start");
    const below = () => field.style.getPropertyValue("--scroll-area-overflow-y-end");
    expect([above(), below()]).toEqual(["", "424px"]);
    field.scrollTop = 424;
    field.dispatchEvent(new Event("scroll"));
    expect([above(), below()]).toEqual(["424px", ""]);
  });

  it("shows all the rows it was given, also more than it grows to by itself", () => {
    vi.spyOn(HTMLElement.prototype, "scrollHeight", "get").mockReturnValue(600);
    render(<Textarea aria-label="Metadata" rows={12} style={{ lineHeight: "20px", paddingTop: "8px", paddingBottom: "8px" }} />);
    expect(screen.getByRole("textbox", { name: "Metadata" }).style.height).toBe("256px");
  });

  it("can be sized by hand instead, and then keeps the height one gave it", async () => {
    render(<Textarea aria-label="Comment" resize="vertical" />);
    const field = screen.getByRole("textbox", { name: "Comment" });
    field.style.height = "300px";
    await userEvent.type(field, "Friendly.");
    expect(field.style.height).toBe("300px");
  });
});
