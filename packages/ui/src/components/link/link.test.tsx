import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { Link } from "./link.js";

describe("Link", () => {
  it("opens an external address in a new tab and says so", () => {
    render(<Link href="https://github.com/logicplanes/kaeso">Read the gateway setup guide</Link>);
    const link = screen.getByRole("link", { name: "Read the gateway setup guide (opens in a new tab)" });
    expect(link).toHaveAttribute("target", "_blank");
    expect(link).toHaveAttribute("rel", "noopener noreferrer");
  });

  it("hands an app link, such as an authenticator's, to its app in the same tab", () => {
    render(<Link href="otpauth://totp/Kaeso:owner%40example.com?secret=JBSWY3DPEHPK3PXP">Open in an authenticator app on this device</Link>);
    const link = screen.getByRole("link", { name: "Open in an authenticator app on this device" });
    expect(link).not.toHaveAttribute("target");
    expect(link.querySelector("svg")).toBeNull();
  });

  it("hands a mail address to the mail app, without a tab that stays behind empty", () => {
    render(<Link href="mailto:owner@example.com">owner@example.com</Link>);
    const link = screen.getByRole("link", { name: "owner@example.com" });
    expect(link).not.toHaveAttribute("target");
    expect(link.querySelector("svg")).toBeNull();
  });

  it("leaves its mark out in a text whose links all lead outside, and still says that a tab opens", () => {
    render(
      <Link href="https://github.com/logicplanes/kaeso/pull/2317" mark={false}>
        #2317
      </Link>,
    );
    const link = screen.getByRole("link", { name: "#2317 (opens in a new tab)" });
    expect(link).toHaveAttribute("target", "_blank");
    expect(link.querySelector("svg")).toBeNull();
  });

  it("gives whoever copies it its words alone, without the mark, the sign or the note for screen readers", () => {
    render(
      <>
        <Link href="https://docs.kaeso.example.com/keys">Provider keys</Link>
        <Link href="#create-a-key" variant="heading">
          Create a key
        </Link>
      </>,
    );
    for (const link of screen.getAllByRole("link")) for (const part of link.children) expect(part).toHaveClass("select-none");
  });

  it("is as wide as its words in a column, so that nothing beside them leads away", () => {
    render(<Link href="/docs/backups">How to back up</Link>);
    expect(screen.getByRole("link", { name: "How to back up" })).toHaveClass("w-fit", "max-w-full");
  });

  it("keeps the external mark on the line of the last word when the text wraps", () => {
    render(<Link href="https://github.com/logicplanes/kaeso">Read the gateway setup guide</Link>);
    const mark = screen.getByRole("link").querySelector("svg")!.parentElement!;
    expect(mark.textContent).toBe("⁠");
    expect(mark).toHaveClass("whitespace-nowrap");
  });

  it("links a heading to itself without adding the mark to its name", () => {
    render(
      <h2 id="create-a-key">
        <Link href="#create-a-key" variant="heading">
          Create a key
        </Link>
      </h2>,
    );
    const link = screen.getByRole("link", { name: "Create a key" });
    expect(link).toHaveAttribute("href", "#create-a-key");
    expect(link.lastElementChild).toHaveClass("coarse:hidden");
    expect(link.lastElementChild).not.toHaveClass("inline-block");
    expect(link).toHaveTextContent("Create a key#");
    expect(link.lastElementChild).toHaveAttribute("aria-hidden", "true");
    expect(link).toHaveClass("text-inherit", "no-underline");
  });

  it("draws a page to read next as a cut plate with its name and sentence, darker on hover", () => {
    render(
      <Link href="/console/api-keys" variant="card">
        <span>API keys</span>
        <span>Limit a key to the models an app needs.</span>
      </Link>,
    );
    const card = screen.getByRole("link", { name: "API keys Limit a key to the models an app needs." });
    expect(card).toHaveClass("bg-fill-1", "rounded-group", "flex-col", "p-16", "font-medium", "hover:bg-fill-2");
    expect(card).toHaveClass("second-line-regular");
    expect(card).not.toHaveClass("px-2");
    expect(card).not.toHaveTextContent("#");
  });

  it("measures its width without its padding, so a link in a row of actions keeps its words on one line", () => {
    // Its padding sits inside its negative margins: a width limit such as max-w-full has to leave room for both.
    for (const variant of ["inline", "action", "quiet", "standalone", "heading"] as const) {
      render(
        <Link href="https://example.com" variant={variant}>
          {variant} link
        </Link>,
      );
      expect(screen.getByRole("link", { name: new RegExp(`^${variant} link`) })).toHaveClass("box-content", "-mx-2", "px-2");
    }
    render(
      <Link href="/next" variant="card">
        Next page
      </Link>,
    );
    expect(screen.getByRole("link", { name: "Next page" })).not.toHaveClass("box-content");
  });

  it("stays in the page for an address of the app", () => {
    render(<Link href="/keys">API keys</Link>);
    const link = screen.getByRole("link", { name: "API keys" });
    expect(link).not.toHaveAttribute("target");
    expect(link.querySelector("svg")).toBeNull();
  });
});

describe("Link with an external icon", () => {
  it("keeps a card's height: the icon sits in the corner, not on a row of its own", () => {
    render(
      <Link href="https://docs.kaeso.example.com/sdk" variant="card">
        <span>SDK reference</span>
        <span>Every request and response field.</span>
      </Link>,
    );
    const link = screen.getByRole("link", { name: /SDK reference/ });
    expect(link.querySelector("svg")?.parentElement).toHaveClass("absolute", "end-16", "top-16", "h-20");
    expect(link).toHaveClass("pe-36");
  });

  it("puts a heading's # after the external icon, so the icon stays beside the words", () => {
    render(
      <Link href="https://docs.kaeso.example.com/keys" variant="heading">
        Provider keys
      </Link>,
    );
    const link = screen.getByRole("link", { name: /Provider keys/ });
    const icon = link.querySelector("svg");
    const hash = [...link.querySelectorAll("span")].find((s) => s.textContent === "#");
    expect(icon && hash && icon.compareDocumentPosition(hash) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  it("keeps a link in running text to its own line's height, and widens a standalone one to a full hit area", () => {
    render(
      <>
        <Link href="/docs/limits">limits</Link>
        <Link href="/changelog" variant="quiet">
          Changelog
        </Link>
      </>,
    );
    expect(screen.getByRole("link", { name: "limits" })).not.toHaveClass("tap-target");
    expect(screen.getByRole("link", { name: "Changelog" })).toHaveClass("tap-target");
  });

  it("shows no line at rest where it is a name in a list or a note in a foot, and the same line as in text on hover", () => {
    render(
      <>
        <Link href="/projects/checkout" variant="standalone">
          Checkout assistant
        </Link>
        <Link href="/changelog" variant="quiet">
          Changelog
        </Link>
      </>,
    );
    for (const link of screen.getAllByRole("link")) expect(link).toHaveClass("underline", "decoration-transparent", "hover:decoration-current");
  });

  it("underlines a link on a line of its own under a form like one in text, with a hit area a finger can reach", () => {
    render(
      <>
        <Link href="/docs/limits">limits</Link>
        <Link href="/auth/password-reset" variant="action">
          Forgot your password?
        </Link>
      </>,
    );
    const action = screen.getByRole("link", { name: "Forgot your password?" });
    const inline = screen.getByRole("link", { name: "limits" });
    for (const look of ["underline", "decoration-fg-tertiary", "underline-offset-3", "text-inherit"]) {
      expect(inline).toHaveClass(look);
      expect(action).toHaveClass(look);
    }
    expect(action).toHaveClass("relative", "tap-target");
    for (const link of [action, inline]) expect(link).toHaveClass("hover:decoration-current", "active:opacity-60");
  });
});
