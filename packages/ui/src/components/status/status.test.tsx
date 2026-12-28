import { afterEach, describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { icons } from "../../icons/vocabulary.js";
import { Status } from "./status.js";

/** Without an observer, cut-off text measures itself as it mounts (text/truncated.test.tsx covers the observer). */
const cutOff = () => {
  vi.stubGlobal("ResizeObserver", undefined);
  vi.spyOn(HTMLElement.prototype, "scrollWidth", "get").mockReturnValue(200);
};

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

describe("Status", () => {
  it("puts a mark before the word when given one", () => {
    const { container } = render(
      <Status tone="success" icon={icons.success}>
        Up to date
      </Status>,
    );
    expect(container.firstElementChild).toHaveClass("text-success-text");
    expect(container.firstElementChild).toHaveTextContent("Up to date");
    expect(container.querySelector("svg")).not.toBeNull();
  });

  it("is the word alone without one", () => {
    const { container } = render(<Status size="sm">Archived</Status>);
    expect(container.firstElementChild).toHaveClass("text-small");
    expect(container.querySelector("svg")).toBeNull();
  });

  it("is heavier only where something needs a look, so a good state never outweighs the name beside it", () => {
    const { container } = render(
      <>
        <Status>Connected</Status>
        <Status tone="info">Updating</Status>
        <Status tone="success">Up</Status>
        <Status tone="warning">Signed out</Status>
        <Status tone="danger">Down</Status>
      </>,
    );
    expect([...container.children].filter((el) => el.classList.contains("font-medium")).map((el) => el.textContent)).toEqual(["Signed out", "Down"]);
  });

  it("keeps its word whole in a short row, where the name beside it gives way", () => {
    const { container } = render(<Status>Connected</Status>);
    expect(container.firstElementChild).toHaveClass("shrink-0", "max-w-full");
  });

  it("shows a word too long for its place whole by keyboard", async () => {
    cutOff();
    render(<Status>Connected as ada@example.com</Status>);
    await userEvent.tab();
    expect(await screen.findByRole("tooltip")).toHaveTextContent("Connected as ada@example.com");
  });
});

describe("Status that wraps", () => {
  it("shows a long word in several lines, with no tooltip to open", async () => {
    cutOff();
    render(<Status wrap>Connected as ada@example.com</Status>);
    expect(screen.getByText("Connected as ada@example.com")).not.toHaveClass("truncate");
    await userEvent.tab();
    expect(screen.queryByRole("tooltip")).not.toBeInTheDocument();
  });
});

describe("Status with a hint", () => {
  it("is a stop for the keyboard that says why, and screen readers hear it after the word", async () => {
    render(
      <Status tone="danger" hint="The server refused the connection.">
        Unreachable
      </Status>,
    );
    const word = screen.getByText("Unreachable");
    expect(word).toHaveAccessibleDescription("The server refused the connection.");
    await userEvent.tab();
    expect(word).toHaveFocus();
    expect(await screen.findByRole("tooltip")).toHaveTextContent("The server refused the connection.");
  });

  it("says its whole word before the reason where it is cut off, in one tooltip", async () => {
    cutOff();
    render(<Status hint="HTTP 500">Answered with an error</Status>);
    await userEvent.tab();
    expect(await screen.findByRole("tooltip")).toHaveTextContent("Answered with an error · HTTP 500");
    expect(screen.getAllByRole("tooltip")).toHaveLength(1);
  });

  it("is no stop without one", async () => {
    render(<Status>Connected</Status>);
    await userEvent.tab();
    expect(screen.getByText("Connected")).not.toHaveFocus();
  });
});
