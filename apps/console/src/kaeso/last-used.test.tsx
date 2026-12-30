import { screen } from "@testing-library/react";
import { formatDate } from "@logicplanes/kaeso-ui/format";
import { describe, expect, it } from "vitest";
import { renderUi } from "~/test/render";
import { LastUsed } from "./last-used";

describe("LastUsed", () => {
  it("says what the time is, and gives the exact time to whoever walks to it", async () => {
    const at = new Date(Date.now() - 4 * 60 * 60 * 1000).toISOString();
    const { user } = await renderUi(<LastUsed at={at} />);
    const used = screen.getByText(/^Used .+ ago$/);
    await user.tab();
    expect(used).toHaveFocus();
    expect(await screen.findByText(formatDate(at, { time: true }), {}, { timeout: 3000 })).toBeInTheDocument();
  });
  it("says a key was never used", async () => {
    await renderUi(<LastUsed at={null} />);
    expect(screen.getByText("Never used")).toBeInTheDocument();
  });
});
