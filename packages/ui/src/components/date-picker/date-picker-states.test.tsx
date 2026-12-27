import { describe, expect, it, onTestFinished, vi } from "vitest";
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { lazyModulesSettled } from "../../utils/lazy-module.js";
import { formatISODate, setFormatLocale } from "../../format/index.js";
import { LocaleProvider } from "../../i18n/index.js";
import { DatePicker, DateRangePicker, type DateRange } from "./date-picker.js";

await Promise.all([import("./date-popup.js"), import("./range-popup.js")]);

const open = async (purpose: string) => {
  await userEvent.click(screen.getByRole("button", { description: purpose }));
  await act(() => lazyModulesSettled());
};
const day = (name: RegExp) => screen.getAllByRole("button", { name }).find((b) => !b.closest(".invisible"))!;
const october = { from: new Date(2026, 9, 1), to: new Date(2026, 9, 28) };
const iso = (r: DateRange | null | undefined) => [r?.from && formatISODate(r.from), r?.to && formatISODate(r.to)];
const fields = () => screen.getAllByRole("textbox").map((f) => (f as HTMLInputElement).value);

describe("choosing a range by its days", () => {
  it("begins a new one with the first press and ends it with the second, whatever was chosen before", async () => {
    const onChange = vi.fn();
    render(<DateRangePicker aria-label="Period" defaultValue={october} onValueChange={onChange} />);
    await open("Period");
    await userEvent.click(day(/October 5, 2026/));
    expect(fields()).toEqual(["2026-10-05", ""]);
    await userEvent.click(day(/October 8, 2026/));
    expect(fields()).toEqual(["2026-10-05", "2026-10-08"]);
    await userEvent.click(screen.getByRole("button", { name: "Apply" }));
    expect(iso(onChange.mock.lastCall![0])).toEqual(["2026-10-05", "2026-10-08"]);
  });

  it("takes the two days in either order, and one day pressed twice", async () => {
    render(<DateRangePicker aria-label="Period" defaultValue={october} />);
    await open("Period");
    await userEvent.click(day(/October 20, 2026/));
    await userEvent.click(day(/October 14, 2026/));
    expect(fields()).toEqual(["2026-10-14", "2026-10-20"]);
    await userEvent.dblClick(day(/October 9, 2026/));
    expect(fields()).toEqual(["2026-10-09", "2026-10-09"]);
  });

  it("shows the days the second press would take, under the pointer and by keyboard, without choosing them", async () => {
    render(<DateRangePicker aria-label="Period" defaultValue={october} />);
    await open("Period");
    const between = () => [...document.querySelectorAll(".k-range-middle:not(.invisible)")].map((td) => td.textContent);
    await userEvent.click(day(/October 5, 2026/));
    expect(between()).toEqual([]);
    await userEvent.hover(day(/October 8, 2026/));
    expect(between()).toEqual(["6", "7"]);
    expect(document.querySelectorAll("[aria-selected=true]:not(.invisible, [role=option])")).toHaveLength(1);
    await userEvent.hover(day(/October 2, 2026/));
    expect(between()).toEqual(["3", "4"]);
    await userEvent.unhover(day(/October 2, 2026/));
    expect(between()).toEqual([]);
    await userEvent.keyboard("{ArrowRight}{ArrowRight}");
    expect(between()).toEqual(["6"]);
    await userEvent.keyboard("{Enter}");
    expect(fields()).toEqual(["2026-10-05", "2026-10-07"]);
  });

  it("is typed and applied by Enter alone: from the start to the end, and done", async () => {
    const onChange = vi.fn();
    render(<DateRangePicker aria-label="Period" defaultValue={october} onValueChange={onChange} />);
    await open("Period");
    const [start, end] = [screen.getByRole("textbox", { name: "Start date" }), screen.getByRole("textbox", { name: "End date" })];
    await userEvent.clear(start);
    await userEvent.type(start, "3.10.2026{Enter}");
    expect(start).toHaveValue("2026-10-03");
    expect(end).toHaveFocus();
    expect(onChange).not.toHaveBeenCalled();
    await userEvent.keyboard("9 Oct 2026{Enter}");
    expect(iso(onChange.mock.lastCall![0])).toEqual(["2026-10-03", "2026-10-09"]);
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("marks nothing in the list while nothing is chosen", async () => {
    render(<DateRangePicker aria-label="Period" />);
    await open("Period");
    const options = within(screen.getByRole("listbox")).getAllByRole("option");
    expect(options.map((o) => o.getAttribute("aria-selected"))).not.toContain("true");
    expect(options.map((o) => o.tabIndex)).toEqual([0, ...options.slice(1).map(() => -1)]);
  });

  it("names the year where it isn't this one", () => {
    onTestFinished(() => setFormatLocale("en"));
    const now = new Date().getFullYear();
    const of = (year: number) => <DateRangePicker value={{ from: new Date(year, 9, 1), to: new Date(year, 9, 12) }} />;
    const { rerender } = render(of(now));
    expect(screen.getByRole("button")).toHaveTextContent("1 Oct – 12 Oct");
    rerender(of(now - 1));
    expect(screen.getByRole("button")).toHaveTextContent(`1 Oct – 12 Oct ${now - 1}`);
    rerender(<LocaleProvider locale="zh-CN">{of(now - 1)}</LocaleProvider>);
    expect(screen.getByRole("button")).toHaveTextContent(`${now - 1}年10月1日 – 10月12日`);
  });
});

describe("choosing one day", () => {
  it("keeps the chosen day when it is pressed again, and closes", async () => {
    const onChange = vi.fn();
    render(<DatePicker aria-label="Expires" defaultValue={new Date(2027, 0, 14)} onValueChange={onChange} />);
    await open("Expires");
    await userEvent.click(day(/January 14, 2027, selected/));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(onChange).not.toHaveBeenCalled();
    expect(screen.getByRole("button", { name: "14 Jan 2027" })).toBeInTheDocument();
  });

  it("turns the calendar to a typed day, and is done with Enter", async () => {
    render(<DatePicker aria-label="Expires" defaultValue={new Date(2027, 0, 14)} />);
    await open("Expires");
    const field = screen.getByRole("textbox", { name: "Date" });
    await userEvent.clear(field);
    await userEvent.type(field, "20270615");
    expect(field).toHaveValue("2027-06-15");
    await userEvent.click(screen.getByRole("dialog"));
    expect(screen.getByRole("grid", { name: "June 2027" })).toBeInTheDocument();
    await userEvent.type(field, "{Enter}");
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "15 Jun 2027" })).toHaveFocus();
  });
});

describe("what is chosen can be taken back", () => {
  it("with the cross, which leaves the focus on the field", async () => {
    const onDay = vi.fn();
    const onRange = vi.fn();
    render(
      <>
        <DatePicker label="Expires" optional defaultValue={new Date(2027, 0, 14)} onValueChange={onDay} />
        <DateRangePicker aria-label="Days" placeholder="Any day" clearable defaultValue={october} onValueChange={onRange} />
      </>,
    );
    const [first, second] = screen.getAllByRole("button", { name: "Clear" });
    await userEvent.click(second!);
    expect(onRange).toHaveBeenCalledExactlyOnceWith(null, { preset: null });
    expect(screen.getByRole("button", { name: "Any day" })).toHaveFocus();
    await userEvent.click(first!);
    expect(onDay).toHaveBeenCalledExactlyOnceWith(null);
    expect(screen.queryByRole("button", { name: "Clear" })).not.toBeInTheDocument();
  });

  it("by emptying the typed date; without clearable the date comes back", async () => {
    const onChange = vi.fn();
    const { rerender } = render(<DatePicker aria-label="Expires" clearable defaultValue={new Date(2027, 0, 14)} onValueChange={onChange} />);
    await open("Expires");
    await userEvent.clear(screen.getByRole("textbox"));
    await userEvent.keyboard("{Enter}");
    expect(onChange).toHaveBeenCalledExactlyOnceWith(null);
    rerender(<DatePicker aria-label="Expires" value={new Date(2027, 0, 14)} onValueChange={onChange} />);
    expect(screen.queryByRole("button", { name: "Clear" })).not.toBeInTheDocument();
    await open("Expires");
    await userEvent.clear(screen.getByRole("textbox"));
    await userEvent.tab();
    expect(onChange).toHaveBeenCalledOnce();
  });
});

describe("a date that can't be changed", () => {
  it("is a field one can read and copy when it is read only", () => {
    render(<DatePicker label="Expires" readOnly clearable defaultValue={new Date(2027, 0, 14)} />);
    expect(screen.getByRole("textbox", { name: "Expires" })).toHaveValue("14 Jan 2027");
    expect(screen.getByRole("textbox")).toHaveAttribute("readonly");
    expect(screen.queryByRole("button")).not.toBeInTheDocument();
  });

  it("says why it is off, stays in the tab order and doesn't open", async () => {
    render(<DatePicker label="Expires" disabled disabledReason="Set for the whole organization." defaultValue={new Date(2027, 0, 14)} />);
    await userEvent.tab();
    const trigger = screen.getByRole("button", { name: "Expires" });
    expect(trigger).toHaveFocus();
    expect(trigger).toHaveAccessibleDescription("14 Jan 2027 Set for the whole organization.");
    await userEvent.click(trigger);
    await userEvent.keyboard("{Enter}");
    await act(() => lazyModulesSettled());
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });
});
