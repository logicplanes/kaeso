import { afterEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { CopyButton } from "@logicplanes/taso/copy-button";
import { DataTable } from "../data-table/data-table.js";
import { col } from "../data-table/columns.js";
import { lazyModulesSettled } from "@logicplanes/taso/parts";

describe("an inline CopyButton", () => {
  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
  });
  const icon = (name: RegExp) => screen.getByRole("button", { name }).querySelector("svg");

  it("takes the pointer on its icon past the text: the tooltip stays, a click copies and the row behind it doesn't open", async () => {
    const user = userEvent.setup();
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
    const open = vi.fn();
    render(
      <DataTable
        aria-label="Requests"
        data={[{ id: "req_01m5mbcwbfe7" }]}
        getRowId={(r) => r.id}
        onRowClick={open}
        columns={[
          col.custom<{ id: string }, string>(
            { id: "request", header: "Request", size: 248 },
            (r) => r.id,
            (v) => <CopyButton display="inline" value={v} label="Copy request id" />,
          ),
        ]}
      />,
    );
    await act(() => lazyModulesSettled());
    const copyIcon = icon(/req_01m5/)!;
    expect(copyIcon).toHaveClass("absolute", "start-full", "group-hover/copy:pointer-events-auto");
    await user.hover(screen.getByText("req_01m5mbcwbfe7"));
    expect(await screen.findByText("Copy request id")).toBeInTheDocument();
    await user.hover(copyIcon);
    expect(screen.getByText("Copy request id")).toBeInTheDocument();
    await user.click(copyIcon);
    await waitFor(() => expect(writeText).toHaveBeenCalledWith("req_01m5mbcwbfe7"));
    expect(open).not.toHaveBeenCalled();
  });
});
