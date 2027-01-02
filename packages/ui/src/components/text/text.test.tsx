import { afterEach, describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import { SwapText } from "../swap-text/swap-text.js";

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe("SwapText", () => {
  it("keeps every reserved label on one line, so a longer translation never doubles the row's height", () => {
    render(<SwapText reserve={["Wird gestreamt", "Fertig"]}>Fertig</SwapText>);
    expect(screen.getAllByText("Fertig")[0]!.parentElement).toHaveClass("inline-grid", "whitespace-nowrap");
  });
});
