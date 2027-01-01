import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { ScrollArea } from "./scroll-area/scroll-area.js";

const styleElements = () => document.querySelectorAll("style").length;

describe("components under a strict Content-Security-Policy", () => {
  it("a scroll area hides its native scrollbar with the stylesheet, not an inline <style>", () => {
    render(
      <ScrollArea aria-label="Logs">
        <p>Lines</p>
      </ScrollArea>,
    );
    expect(screen.getByRole("region", { name: "Logs" })).toHaveClass("base-ui-disable-scrollbar");
    expect(styleElements()).toBe(0);
  });
});
