import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen } from "@testing-library/react";
import { DiffView } from "./diff-view.js";
import { highlight } from "@logicplanes/taso/code-block";

// Every look at the clock finds the time up, as on a machine where each pattern takes longer than a task may.
let clock = 0;
beforeEach(() => {
  vi.spyOn(performance, "now").mockImplementation(() => (clock += 1_000));
});
afterEach(() => vi.restoreAllMocks());

describe("highlighting on a slow machine", { timeout: 20_000 }, () => {
  it("does the same for the two sides of a diff", async () => {
    await highlight("[a]", "toml");
    render(<DiffView before={"[a]\nb = 1"} after={"[a]\nb = 2"} lang="toml" />);
    const group = screen.getByRole("group", { name: "Changes" });
    expect(group.querySelector(".text-code-type")).toHaveTextContent("a");
    expect(group.querySelector(".text-code-property")).toBeNull();
    await act(() => highlight("[a]\nb = 2", "toml"));
    await vi.waitFor(() => expect(group.querySelectorAll(".text-code-property")).toHaveLength(2));
  });
});
