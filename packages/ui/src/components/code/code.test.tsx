import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { Code, CodeText } from "./code.js";

const code = (container: HTMLElement) => container.querySelector("code")!;
/** The words a line's end never parts, and how often the text may break inside a longer one. */
const whole = (el: HTMLElement) => [...el.querySelectorAll(".whitespace-nowrap")].map((w) => w.textContent);
const breaks = (el: HTMLElement) => {
  const copy = el.cloneNode(true) as HTMLElement;
  for (const at of copy.querySelectorAll("wbr")) at.replaceWith("\n");
  return copy.textContent.split("\n");
};

describe("Code", () => {
  it("keeps a name whole and in the line, so it never parts at a hyphen nor from the comma after it", () => {
    const { container } = render(
      <p>
        Use <Code>claude-haiku-4-5</Code>, or not.
      </p>,
    );
    expect(code(container).tagName).toBe("CODE");
    expect(code(container)).toHaveClass("whitespace-nowrap", "rounded-code");
    expect(code(container)).not.toHaveClass("inline-block");
    expect(code(container).nextSibling?.textContent).toBe(", or not.");
  });

  it("breaks a command between its words only, and copies as it was typed", () => {
    const command = "kaeso setup --instance https://ai.example.com --project checkout";
    const { container } = render(<Code>{command}</Code>);
    expect(code(container)).toHaveTextContent(command);
    expect(whole(code(container))).toEqual(["--instance", "https://ai.example.com", "--project"]);
    expect(code(container)).toHaveClass("box-decoration-clone");
  });

  it("lets a name longer than a line break at its separators", () => {
    const { container } = render(<Code>_kaeso-verify.harbor-studio.example.com</Code>);
    expect(code(container)).toHaveClass("wrap-anywhere");
    expect(code(container)).not.toHaveClass("whitespace-nowrap");
    expect(breaks(code(container))).toEqual(["_kaeso-", "verify.", "harbor-", "studio.", "example.", "com"]);
  });

  it("keeps only a short name whole in a table's column, and ends square there, so no padding hangs past the cell", () => {
    render(
      <>
        <Code flow="cell">gpt-5-mini</Code>
        <Code flow="cell">claude-haiku-4-5-latest</Code>
      </>,
    );
    expect(screen.getByText("gpt-5-mini")).toHaveClass("whitespace-nowrap");
    const long = screen.getByText(/latest$/);
    expect(long).toHaveClass("wrap-anywhere");
    expect(long).not.toHaveClass("box-decoration-clone");
  });

  it("keeps any name whole on request", () => {
    const { container } = render(
      <Code flow="cell" whole>
        KAESO_MASTER_KEY_PREVIOUS
      </Code>,
    );
    expect(code(container)).toHaveClass("whitespace-nowrap");
    expect(container.querySelector("wbr")).toBeNull();
  });

  it("reads parts as one text, and leaves elements as they are", () => {
    const { container, rerender } = render(<Code>…{"k3y9"}</Code>);
    expect(code(container)).toHaveClass("whitespace-nowrap");
    rerender(
      <Code>
        <b>POST</b> /v1/responses
      </Code>,
    );
    expect(code(container)).toHaveClass("wrap-anywhere");
    expect(container.querySelector("b")).toHaveTextContent("POST");
  });

  it("still takes what is deprecated", () => {
    render(
      <>
        <Code shape="pill">o3</Code>
        <Code flow="box">gpt-5-mini</Code>
      </>,
    );
    expect(screen.getByText("o3")).toHaveClass("rounded-pill");
    expect(screen.getByText("gpt-5-mini")).toHaveClass("whitespace-nowrap", "rounded-code");
  });
});

describe("CodeText", () => {
  it("sets the parts between backticks as code and leaves a lone backtick as it is", () => {
    const { container, rerender } = render(<CodeText text="Send `model` or `prompt`, not both." />);
    expect([...container.querySelectorAll("code")].map((c) => c.textContent)).toEqual(["model", "prompt"]);
    expect(container).toHaveTextContent("Send model or prompt, not both.");
    rerender(<CodeText text="Plain words with one ` mark." />);
    expect(container.querySelector("code")).toBeNull();
    expect(container).toHaveTextContent("Plain words with one ` mark.");
  });
});
