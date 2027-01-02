import { createRef } from "react";
import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { CommandPalettePending } from "../command-palette-pending/command-palette-pending.js";

describe("CommandPalettePending", () => {
  it("stands where the palette will, says that it loads and shows what is typed meanwhile", () => {
    const ref = createRef<HTMLDivElement>();
    render(<CommandPalettePending ref={ref} query="log" />);
    const pending = screen.getByRole("dialog", { name: "Command palette" });
    expect(ref.current).toBe(pending);
    expect(pending).toHaveAttribute("aria-busy", "true");
    expect(pending).toHaveClass("palette-room", "w-640");
    expect(pending).toHaveTextContent("log");
  });
});
