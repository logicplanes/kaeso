import { describe, expect, it, vi } from "vitest";
import { useState, type DragEvent } from "react";
import { fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Attachments, type Attachment } from "./attachments.js";
import { Composer } from "./composer.js";
import { UserMessage } from "./response-view.js";

const PIXEL = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8DwHwAFBQIAX8jx0gAAAABJRU5ErkJggg==";
const photo: Attachment = { id: "a1", name: "dock.png", type: "image/png", src: PIXEL };
const invoice: Attachment = { id: "a2", name: "invoice-2026-10.pdf", type: "application/pdf" };
const memo: Attachment = { id: "a3", name: "standup.m4a", type: "audio/mp4" };
const notes: Attachment = { id: "a4", name: "notes.txt", type: "text/plain" };

const file = (name: string, type: string) => new File(["x"], name, { type });

function Attaching({ onSubmit, disabled }: { onSubmit?: (text: string, files: Attachment[]) => void; disabled?: boolean }) {
  const [items, setItems] = useState<Attachment[]>([]);
  return (
    <Composer
      disabled={disabled}
      attachments={items}
      accept="image/*,application/pdf"
      onAttach={(files) =>
        setItems((now) => [
          ...now,
          ...files.map((f, i) => ({ id: `${f.name}${i}`, name: f.name, type: f.type, ...(f.type.startsWith("image/") ? { src: PIXEL } : {}) })),
        ])
      }
      onRemoveAttachment={(id) => setItems((now) => now.filter((a) => a.id !== id))}
      onSubmit={(text) => onSubmit?.(text, items)}
    />
  );
}

describe("Attachments", () => {
  it("shows an image as a picture and every other file by its name and kind, each with a named remove button", async () => {
    const onRemove = vi.fn();
    render(<Attachments items={[photo, invoice, memo, notes]} onRemove={onRemove} />);
    const list = screen.getByRole("list", { name: "Attachments" });
    expect(within(list).getAllByRole("listitem")).toHaveLength(4);
    expect(screen.getByRole("img", { name: "dock.png" })).toHaveAttribute("src", PIXEL);
    expect(screen.getByText("invoice-2026-10.pdf")).toBeInTheDocument();
    expect(screen.getByText("standup.m4a")).toBeInTheDocument();
    expect(["PDF", "M4A", "TXT"].map((kind) => screen.getByText(kind).tagName)).toEqual(["SPAN", "SPAN", "SPAN"]);
    expect(screen.getByRole("button", { name: "Remove dock.png" })).toHaveClass("controls-on-picture");
    await userEvent.click(screen.getByRole("button", { name: "Remove dock.png" }));
    await userEvent.click(screen.getByRole("button", { name: "Remove notes.txt" }));
    expect(onRemove.mock.calls).toEqual([["a1"], ["a4"]]);
  });

  it("draws nothing without files, and without onRemove opens a picture instead of removing it", async () => {
    const { container, rerender } = render(<Attachments items={[]} />);
    expect(container).toBeEmptyDOMElement();
    rerender(<Attachments items={[photo, invoice]} align="end" />);
    expect(screen.getByRole("list", { name: "Attachments" })).toHaveClass("justify-end");
    expect(screen.queryByRole("button", { name: /^Remove/ })).toBeNull();
    await userEvent.click(screen.getByRole("button"));
    expect(await screen.findByRole("dialog", { name: "dock.png" })).toBeInTheDocument();
  });
});

describe("Composer with attachments", () => {
  it("attaches picked files, offers only the accepted types, and sends with only a file", async () => {
    const sent = vi.fn();
    render(<Attaching onSubmit={sent} />);
    const send = screen.getByRole("button", { name: "Send" });
    expect(send).toHaveAttribute("aria-disabled", "true");
    const input = document.querySelector("input[type=file]") as HTMLInputElement;
    expect(input).toHaveAttribute("accept", "image/*,application/pdf");
    expect(input).toHaveAttribute("multiple");
    await userEvent.upload(input, [file("dock.png", "image/png"), file("invoice.pdf", "application/pdf")]);
    expect(screen.getByRole("img", { name: "dock.png" })).toBeInTheDocument();
    expect(screen.getByText("invoice.pdf")).toBeInTheDocument();
    expect(input.value).toBe("");
    await userEvent.click(screen.getByRole("button", { name: "Remove invoice.pdf" }));
    expect(screen.queryByText("invoice.pdf")).toBeNull();
    await userEvent.click(send);
    expect(sent).toHaveBeenCalledWith("", [expect.objectContaining({ name: "dock.png" })]);
  });

  it("opens the file picker from Attach files", async () => {
    render(<Attaching />);
    const input = document.querySelector("input[type=file]") as HTMLInputElement;
    const click = vi.spyOn(input, "click");
    await userEvent.click(screen.getByRole("button", { name: "Attach files" }));
    expect(click).toHaveBeenCalled();
  });

  it("takes files dropped on it, says so while they are over it, and ignores a drag without files", () => {
    render(<Attaching />);
    const form = screen.getByRole("textbox", { name: "Prompt" }).closest("form") as HTMLFormElement;
    const text = { types: ["text/plain"], files: [] };
    fireEvent.dragEnter(form, { dataTransfer: text });
    expect(form).not.toHaveAttribute("data-drop");
    const dropped = file("receipt.png", "image/png");
    const files = { types: ["Files"], files: [dropped], dropEffect: "none" };
    expect(screen.queryByText("Attach files")).toBeNull();
    fireEvent.dragEnter(form, { dataTransfer: files });
    expect(form).toHaveAttribute("data-drop");
    expect(screen.getByText("Attach files")).toBeInTheDocument();
    fireEvent.dragOver(form, { dataTransfer: files });
    fireEvent.dragOver(form, { dataTransfer: text });
    fireEvent.dragLeave(form, { dataTransfer: files, relatedTarget: document.body });
    expect(form).not.toHaveAttribute("data-drop");
    fireEvent.dragEnter(form, { dataTransfer: files });
    fireEvent.drop(form, { dataTransfer: { types: ["Files"], files: [] } });
    expect(form).not.toHaveAttribute("data-drop");
    fireEvent.drop(form, { dataTransfer: files });
    expect(screen.getByRole("img", { name: "receipt.png" })).toBeInTheDocument();
  });

  it("attaches pasted files, and keeps pasted text as text", () => {
    render(<Attaching />);
    const box = screen.getByRole("textbox", { name: "Prompt" });
    const image = file("screenshot.png", "image/png");
    const onlyFile = fireEvent.paste(box, { clipboardData: { files: [image], getData: () => "" } });
    expect(onlyFile).toBe(false);
    expect(screen.getByRole("img", { name: "screenshot.png" })).toBeInTheDocument();
    const withText = fireEvent.paste(box, { clipboardData: { files: [file("chart.png", "image/png")], getData: () => "Q3 chart" } });
    expect(withText).toBe(true);
    expect(fireEvent.paste(box, { clipboardData: { files: [], getData: () => "plain" } })).toBe(true);
    expect(screen.getAllByRole("listitem")).toHaveLength(2);
  });

  it("takes no files while disabled and hides remove buttons", () => {
    render(<Composer disabled attachments={[photo]} onAttach={() => undefined} onRemoveAttachment={() => undefined} />);
    expect(screen.getByRole("button", { name: "Attach files" })).toBeDisabled();
    expect(screen.queryByRole("button", { name: "Remove dock.png" })).toBeNull();
    const form = screen.getByRole("textbox", { name: "Prompt" }).closest("form") as HTMLFormElement;
    fireEvent.dragEnter(form, { dataTransfer: { types: ["Files"], files: [] } });
    expect(form).not.toHaveAttribute("data-drop");
  });

  it("has no Attach button without onAttach", () => {
    render(<Composer />);
    expect(screen.queryByRole("button", { name: "Attach files" })).toBeNull();
  });
});

describe("Composer's files by keyboard and beside the box", () => {
  const two = [file("a.pdf", "application/pdf"), file("b.pdf", "application/pdf"), file("c.pdf", "application/pdf")];

  it("hands the focus to the next file's button as one is removed, and after the last to the text box", async () => {
    render(<Attaching />);
    await userEvent.upload(document.querySelector("input[type=file]") as HTMLInputElement, two);
    screen.getByRole("button", { name: "Remove b.pdf" }).focus();
    await userEvent.keyboard("{Enter}");
    expect(screen.getByRole("button", { name: "Remove c.pdf" })).toHaveFocus();
    await userEvent.keyboard("{Enter}");
    expect(screen.getByRole("button", { name: "Remove a.pdf" })).toHaveFocus();
    await userEvent.keyboard("{Enter}");
    expect(screen.queryByRole("list")).toBeNull();
    expect(screen.getByRole("textbox", { name: "Prompt" })).toHaveFocus();
  });

  it("names what was added, once each time", async () => {
    render(<Attaching />);
    const input = document.querySelector("input[type=file]") as HTMLInputElement;
    await userEvent.upload(input, two.slice(0, 2));
    expect(screen.getByText("Attached: a.pdf, b.pdf")).toHaveAttribute("role", "status");
    await userEvent.upload(input, two[2]!);
    expect(screen.getByText("Attached: c.pdf")).toBeInTheDocument();
    for (const name of ["a.pdf", "b.pdf", "c.pdf"]) await userEvent.click(screen.getByRole("button", { name: `Remove ${name}` }));
    expect(screen.queryByText(/^Attached/)).toBeNull();
  });

  it("with dropAnywhere takes files dropped anywhere on the page once, but for a part of it that takes them itself", () => {
    const onAttach = vi.fn();
    const own = vi.fn((e: DragEvent) => e.preventDefault());
    const { unmount } = render(
      <>
        <p>The conversation</p>
        <div onDrop={own}>Another box</div>
        <Composer dropAnywhere onAttach={onAttach} />
      </>,
    );
    const form = screen.getByRole("textbox", { name: "Prompt" }).closest("form") as HTMLFormElement;
    const page = screen.getByText("The conversation");
    const carried = { types: ["Files"], files: [two[0]], dropEffect: "none" };
    expect(fireEvent.dragOver(page, { dataTransfer: { types: ["text/plain"], files: [] } })).toBe(true);
    fireEvent.dragEnter(page, { dataTransfer: carried });
    expect(form).toHaveAttribute("data-drop");
    fireEvent.dragLeave(page, { dataTransfer: carried, relatedTarget: null });
    expect(form).not.toHaveAttribute("data-drop");
    expect(fireEvent.dragOver(page, { dataTransfer: carried })).toBe(false);
    expect(fireEvent.drop(page, { dataTransfer: carried })).toBe(false);
    expect(form).not.toHaveAttribute("data-drop");
    fireEvent.drop(form, { dataTransfer: carried });
    expect(onAttach).toHaveBeenCalledTimes(2);
    fireEvent.dragEnter(page, { dataTransfer: carried });
    fireEvent.drop(screen.getByText("Another box"), { dataTransfer: carried });
    expect(own).toHaveBeenCalledTimes(1);
    expect(onAttach).toHaveBeenCalledTimes(2);
    expect(form).not.toHaveAttribute("data-drop");
    unmount();
    expect(fireEvent.drop(document.body, { dataTransfer: carried })).toBe(true);
  });

  it("refuses files it doesn't take, so the browser doesn't open them in the page's place", () => {
    for (const box of [<Composer key="none" />, <Composer key="off" disabled onAttach={() => undefined} />]) {
      const { unmount } = render(box);
      const form = screen.getByRole("textbox", { name: "Prompt" }).closest("form") as HTMLFormElement;
      const carried = { types: ["Files"], files: [two[0]], dropEffect: "copy" };
      expect(fireEvent.dragOver(form, { dataTransfer: carried })).toBe(false);
      expect(form).not.toHaveAttribute("data-drop");
      expect(fireEvent.drop(form, { dataTransfer: carried })).toBe(false);
      unmount();
    }
  });
});

describe("UserMessage with attachments", () => {
  it("shows the files above the prompt's bubble, and only the files for a prompt without text", () => {
    const { rerender } = render(<UserMessage attachments={[photo, invoice]}>What is on this invoice?</UserMessage>);
    const message = screen.getByRole("group", { name: "Prompt" });
    expect(within(message).getByRole("img", { name: "dock.png" })).toBeInTheDocument();
    expect(within(message).getByText("What is on this invoice?").tagName).toBe("P");
    rerender(<UserMessage attachments={[photo]}>{""}</UserMessage>);
    expect(within(message).queryByRole("paragraph")).toBeNull();
    expect(message.querySelector("p")).toBeNull();
  });
});
