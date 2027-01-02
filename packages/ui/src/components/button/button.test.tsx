import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { SwapText } from "../swap-text/swap-text.js";

describe("SwapText", () => {
  it("renders the visible label once for assistive technology and reserves the others hidden", () => {
    render(<SwapText reserve={["Copied"]}>Copy</SwapText>);
    expect(screen.getByText("Copy")).toBeVisible();
    expect(screen.getByText("Copied")).toHaveAttribute("aria-hidden", "true");
  });
});
