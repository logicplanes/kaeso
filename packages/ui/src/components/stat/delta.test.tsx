import { describe, expect, it } from "vitest";
import { render } from "@testing-library/react";
import { Delta, deltaLabel, pointsLabel } from "./delta.js";
import { englishText } from "@logicplanes/taso/i18n";

describe("Delta", () => {
  it("says 100% less only where nothing is left", () => {
    expect([-1, -0.996, -0.994, 0.996].map((v) => deltaLabel(v, englishText, "en"))).toEqual(["↓100%", "↓>99%", "↓99%", "↑100%"]);
  });

  it("writes a share's change in points, in the reader's language", () => {
    const { container, rerender } = render(<Delta unit="points" better="down" value={-0.0003} />);
    expect(container).toHaveTextContent("↓0.03 pt better");
    rerender(<Delta unit="points" better="down" value={0.0214} />);
    expect(container).toHaveTextContent("↑2.1 pt worse");
    expect(pointsLabel(-0.0003, englishText, "de")).toBe("↓0,03 pt");
  });
});
