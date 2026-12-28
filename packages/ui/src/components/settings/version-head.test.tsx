import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { VersionHead } from "./version-head.js";

describe("VersionHead", () => {
  it("sets the version in figures of one width, with the line and what can be done", () => {
    const { container } = render(
      <VersionHead version="3.1.0" place="page" actions={<button type="button">Release notes</button>}>
        Up to date
      </VersionHead>,
    );
    expect(screen.getByText("3.1.0").parentElement).toHaveClass("text-title-lg", "sm:text-display", "tabular");
    expect(container).toHaveTextContent(/^3\.1\.0Up to dateRelease notes$/);
  });

  it("says a step from one version to the next as one sentence to a screen reader", () => {
    render(<VersionHead version="3.1.0" from="3.0.4" label="3.0.4 to 3.1.0" />);
    expect(screen.getByText("3.0.4 to 3.1.0")).toHaveClass("sr-only");
    expect(screen.getByText("3.0.4")).toHaveAttribute("aria-hidden", "true");
    expect(screen.getByText("3.1.0")).toHaveAttribute("aria-hidden", "true");
  });

  it("gives a pre-release's hyphen its own width", () => {
    render(<VersionHead version="3.2.0-rc.1" />);
    expect(screen.getByText("3.2.0-rc.1").parentElement).not.toHaveClass("tabular");
  });
});
