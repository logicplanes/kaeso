import { afterEach, beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { setFormatTimeZone } from "../../format/index.js";
import { DatePicker, DateRangePicker, type DateRange } from "./date-picker.js";
import { describeInTimeZone, TIME_ZONES } from "../../../test/time-zone.js";
import { lazyModulesSettled } from "../../utils/lazy-module.js";
import { phone, screenOf } from "../../../test/phone.js";

await Promise.all([import("./date-popup.js"), import("./range-popup.js")]);

// A range names its year where it isn't this one.
beforeEach(() => void vi.useFakeTimers({ toFake: ["Date"], now: new Date(2026, 9, 14, 12) }));
afterEach(() => void vi.useRealTimers());

const popoverLoaded = () => act(() => lazyModulesSettled());

describe("DateRangePicker", () => {
  it("opens on a click and takes a preset", async () => {
    const onChange = vi.fn();
    render(<DateRangePicker aria-label="Period" onValueChange={onChange} />);
    await userEvent.click(screen.getByRole("button", { description: "Period" }));
    await popoverLoaded();
    await userEvent.click(screen.getByRole("option", { name: "Last 7 days" }));
    expect(onChange).toHaveBeenCalledTimes(1);
    expect(screen.getByRole("button", { description: "Period" })).toHaveAccessibleName("Last 7 days");
  });

  it("gives its 32px trigger the touch target every selector has", () => {
    render(<DateRangePicker aria-label="Period" size="sm" onValueChange={() => {}} />);
    expect(screen.getByRole("button", { description: "Period" })).toHaveClass("relative", "tap-target");
  });

  it("shows a value changed from outside by its dates, not the last preset's name", async () => {
    const presets = [
      {
        label: "Fixed week",
        range: () => ({
          from: new Date(2026, 9, 6),
          to: new Date(2026, 9, 12),
        }),
      },
    ];
    function Controlled({ value }: { value: DateRange }) {
      return <DateRangePicker aria-label="Period" value={value} presets={presets} />;
    }
    const { rerender } = render(<Controlled value={{ from: new Date(2026, 8, 13), to: new Date(2026, 9, 12) }} />);
    await userEvent.click(screen.getByRole("button", { description: "Period" }));
    await popoverLoaded();
    await userEvent.click(screen.getByRole("option", { name: "Fixed week" }));
    rerender(<Controlled value={{ from: new Date(2026, 9, 6), to: new Date(2026, 9, 12) }} />);
    expect(screen.getByRole("button", { description: "Period" })).toHaveAccessibleName("Fixed week");
    rerender(<Controlled value={{ from: new Date(2026, 8, 13), to: new Date(2026, 9, 12) }} />);
    expect(screen.getByRole("button", { description: "Period" })).toHaveAccessibleName("13 Sep – 12 Oct");
  });

  it("opens complete once loaded: presets, both months and the typed fields together", async () => {
    render(<DateRangePicker aria-label="Period" />);
    const trigger = screen.getByRole("button", { description: "Period" });
    await userEvent.hover(trigger);
    await userEvent.click(trigger);
    await popoverLoaded();
    screen.getByRole("listbox", { name: "Presets" });
    expect(trigger).toHaveAttribute("aria-expanded", "true");
    expect(screen.getAllByRole("grid")).toHaveLength(2);
    expect(screen.getByRole("textbox", { name: "Start date" })).toBeInTheDocument();
    expect(screen.queryByText("", { selector: "[aria-busy]" })).not.toBeInTheDocument();
  });
});

describe("DateRangePicker's popover", () => {
  const months = () => screen.getAllByRole("grid").map((g) => g.getAttribute("aria-label"));
  const open = async () => {
    await userEvent.click(screen.getByRole("button", { description: "Period" }));
    await popoverLoaded();
    screen.getByRole("listbox", { name: "Presets" });
  };

  it("makes the presets one tab stop that the arrow keys, Home and End move through", async () => {
    render(<DateRangePicker aria-label="Period" />);
    await open();
    const options = within(screen.getByRole("listbox", { name: "Presets" })).getAllByRole("option");
    expect(options.filter((o) => o.tabIndex === 0)).toHaveLength(1);
    const start = options.find((o) => o.tabIndex === 0)!;
    start.focus();
    await userEvent.keyboard("{Home}");
    expect(options[0]).toHaveFocus();
    await userEvent.keyboard("{End}");
    expect(options.at(-1)).toHaveFocus();
    await userEvent.keyboard("{Home}{ArrowDown}");
    expect(options.indexOf(document.activeElement as HTMLElement)).toBeGreaterThan(0);
    await userEvent.keyboard("{ArrowUp}");
    expect(options[0]).toHaveFocus();
  });
  it("opens on the range's months, its last on the right", async () => {
    render(
      <DateRangePicker
        aria-label="Period"
        defaultValue={{
          from: new Date(2026, 6, 16),
          to: new Date(2026, 9, 13),
        }}
      />,
    );
    await open();
    expect(months()).toEqual(["September 2026", "October 2026"]);
  });

  it("opens on the range's months again after paging away", async () => {
    render(
      <DateRangePicker
        aria-label="Period"
        defaultValue={{
          from: new Date(2026, 6, 16),
          to: new Date(2026, 9, 13),
        }}
      />,
    );
    await open();
    for (let i = 0; i < 4; i++) await userEvent.click(screen.getByRole("button", { name: /previous month/i }));
    expect(months()).toEqual(["May 2026", "June 2026"]);
    await userEvent.keyboard("{Escape}");
    await open();
    expect(months()).toEqual(["September 2026", "October 2026"]);
  });

  it("names a controlled preset, and marks it in the list", async () => {
    const presets = [
      {
        label: "All time",
        range: () => ({
          from: new Date(2024, 0, 1),
          to: new Date(2026, 9, 13),
        }),
      },
    ];
    render(<DateRangePicker aria-label="Period" value={presets[0]!.range()} presets={presets} preset="All time" />);
    expect(screen.getByRole("button", { description: "Period" })).toHaveAccessibleName("All time");
    await open();
    expect(screen.getByRole("option", { name: "All time" })).toHaveAttribute("aria-selected", "true");
    expect(months()).toEqual(["September 2026", "October 2026"]);
  });

  it("applies typed days with Apply, not before, and says they are no preset", async () => {
    const onChange = vi.fn();
    render(<DateRangePicker aria-label="Period" defaultValue={{ from: new Date(2026, 9, 1), to: new Date(2026, 9, 12) }} onValueChange={onChange} />);
    await open();
    const start = screen.getByRole("textbox", { name: "Start date" });
    await userEvent.clear(start);
    await userEvent.type(start, "2026-03-02{Enter}");
    const end = screen.getByRole("textbox", { name: "End date" });
    await userEvent.clear(end);
    await userEvent.type(end, "2026-04-05");
    await userEvent.tab();
    expect(onChange).not.toHaveBeenCalled();
    expect(months()).toEqual(["March 2026", "April 2026"]);
    expect(screen.getByRole("option", { name: "Custom" })).toHaveAttribute("aria-selected", "true");
    await userEvent.click(screen.getByRole("button", { name: "Apply" }));
    expect(onChange).toHaveBeenCalledTimes(1);
    const [range, details] = onChange.mock.calls[0]!;
    expect([range.from.toDateString(), range.to.toDateString()]).toEqual([new Date(2026, 2, 2).toDateString(), new Date(2026, 3, 5).toDateString()]);
    expect(details).toEqual({ preset: null });
    expect(screen.getByRole("button", { description: "Period" })).toHaveAccessibleName("2 Mar – 5 Apr");
  });

  it("on a phone, keeps the days back until Custom is chosen, so the presets stay a tap away", async () => {
    phone();
    const presets = [{ label: "Last 7 days", range: () => ({ from: new Date(2026, 9, 9), to: new Date(2026, 9, 15) }) }];
    render(<DateRangePicker aria-label="Period" value={presets[0]!.range()} presets={presets} preset="Last 7 days" />);
    await open();
    const days = () => screen.getByRole("textbox", { name: "Start date", hidden: true }).closest(".flex-col.p-12");
    expect(days()).toHaveClass("hidden");
    await userEvent.click(screen.getByRole("option", { name: "Custom" }));
    expect(days()).not.toHaveClass("hidden");
    vi.restoreAllMocks();
  });

  it.each([
    ["from 640px with a finger", { width: 640, touch: true }],
    ["in any window with a mouse", { width: 480 }],
  ])("shows the days at once %s, also where one month is all that fits", async (_where, size) => {
    screenOf(size);
    const presets = [{ label: "Last 7 days", range: () => ({ from: new Date(2026, 9, 9), to: new Date(2026, 9, 15) }) }];
    render(<DateRangePicker aria-label="Period" value={presets[0]!.range()} presets={presets} preset="Last 7 days" />);
    await open();
    expect(screen.getByRole("textbox", { name: "Start date" }).closest(".flex-col.p-12")).not.toHaveClass("hidden");
    vi.restoreAllMocks();
  });

  it("refuses a typed day that is disabled, keeps the text and says why", async () => {
    render(
      <DateRangePicker
        aria-label="Period"
        defaultValue={{ from: new Date(2026, 9, 1), to: new Date(2026, 9, 12) }}
        disabledDays={(d) => d > new Date(2026, 9, 13)}
      />,
    );
    await open();
    const end = screen.getByRole("textbox", { name: "End date" });
    await userEvent.clear(end);
    await userEvent.type(end, "2027-01-01{Enter}");
    expect(end).toHaveValue("2027-01-01");
    expect(end).toHaveAttribute("aria-invalid", "true");
    expect(end).toHaveAccessibleDescription("This date can't be chosen. Choose another date.");
    expect(screen.getByRole("alert")).toHaveTextContent("This date can't be chosen. Choose another date.");
    expect(screen.getByRole("textbox", { name: "Start date" })).not.toHaveAttribute("aria-invalid");
    await userEvent.clear(end);
    await userEvent.type(end, "2026-10-10");
    await userEvent.click(screen.getByRole("dialog"));
    expect(end).not.toHaveAttribute("aria-invalid");
    expect(screen.getByRole("alert")).toBeEmptyDOMElement();
  });

  it.each([
    ["Start date", "2026-13-45", "Enter the date as YYYY-MM-DD."],
    ["End date", "soon", "Enter the date as YYYY-MM-DD."],
    ["End date", "2027-01-01", "This date can't be chosen. Choose another date."],
  ])("stays open at Apply while the %s says %s, and applies once it is right", async (name, typed, says) => {
    const onChange = vi.fn();
    render(
      <DateRangePicker
        aria-label="Period"
        defaultValue={{ from: new Date(2026, 9, 1), to: new Date(2026, 9, 12) }}
        disabledDays={(d) => d > new Date(2026, 11, 31)}
        onValueChange={onChange}
      />,
    );
    await open();
    const field = screen.getByRole("textbox", { name });
    await userEvent.clear(field);
    await userEvent.type(field, typed);
    await userEvent.click(screen.getByRole("button", { name: "Apply" }));
    expect(onChange).not.toHaveBeenCalled();
    expect(field).toHaveValue(typed);
    expect(field).toHaveFocus();
    expect(field).toHaveAccessibleDescription(says);
    await userEvent.clear(field);
    await userEvent.type(field, "2026-10-05");
    await userEvent.click(screen.getByRole("button", { name: "Apply" }));
    expect(onChange).toHaveBeenCalledTimes(1);
  });

  it("names both fields that can't be read, one after the other", async () => {
    const onChange = vi.fn();
    render(<DateRangePicker aria-label="Period" defaultValue={{ from: new Date(2026, 9, 1), to: new Date(2026, 9, 12) }} onValueChange={onChange} />);
    await open();
    const [start, end] = [screen.getByRole("textbox", { name: "Start date" }), screen.getByRole("textbox", { name: "End date" })];
    for (const field of [start, end]) {
      await userEvent.clear(field);
      await userEvent.type(field, "x");
    }
    await userEvent.click(screen.getByRole("button", { name: "Apply" }));
    expect(start).toHaveFocus();
    await userEvent.clear(start);
    await userEvent.type(start, "2026-10-05");
    await userEvent.click(screen.getByRole("button", { name: "Apply" }));
    expect(end).toHaveFocus();
    expect(end).toHaveAttribute("aria-invalid", "true");
    expect(start).not.toHaveAttribute("aria-invalid");
    expect(onChange).not.toHaveBeenCalled();
  });

  it("takes days from the calendar in place of what couldn't be read", async () => {
    const onChange = vi.fn();
    render(<DateRangePicker aria-label="Period" defaultValue={{ from: new Date(2026, 9, 1), to: new Date(2026, 9, 12) }} onValueChange={onChange} />);
    await open();
    await userEvent.clear(screen.getByRole("textbox", { name: "End date" }));
    await userEvent.type(screen.getByRole("textbox", { name: "End date" }), "soon");
    await userEvent.click(screen.getByRole("button", { name: /October 14, 2026/ }));
    expect(screen.getByRole("alert")).toBeEmptyDOMElement();
    expect(screen.getByRole("textbox", { name: "End date" })).not.toHaveValue("soon");
    await userEvent.click(screen.getByRole("button", { name: "Apply" }));
    expect(onChange).toHaveBeenCalledTimes(1);
  });

  it("asks for a start date instead of applying an empty range", async () => {
    const onChange = vi.fn();
    render(<DateRangePicker aria-label="Period" onValueChange={onChange} />);
    await open();
    await userEvent.click(screen.getByRole("button", { name: "Apply" }));
    expect(onChange).not.toHaveBeenCalled();
    expect(screen.getByRole("alert")).toHaveTextContent("Choose a start date first.");
    expect(screen.getByRole("textbox", { name: "Start date" })).toHaveFocus();
    await userEvent.type(screen.getByRole("textbox", { name: "Start date" }), "2026-10-05{Enter}");
    expect(screen.getByRole("alert")).toBeEmptyDOMElement();
  });

  it("leaves the range as it was when closed without Apply", async () => {
    const onChange = vi.fn();
    render(<DateRangePicker aria-label="Period" defaultValue={{ from: new Date(2026, 9, 1), to: new Date(2026, 9, 12) }} onValueChange={onChange} />);
    await open();
    const start = screen.getByRole("textbox", { name: "Start date" });
    await userEvent.clear(start);
    await userEvent.type(start, "2026-10-05{Enter}");
    await userEvent.keyboard("{Escape}");
    expect(onChange).not.toHaveBeenCalled();
    expect(screen.getByRole("button", { description: "Period" })).toHaveAccessibleName("1 Oct – 12 Oct");
  });

  it("hands over the preset with its range", async () => {
    const onChange = vi.fn();
    const presets = [
      {
        label: "Last 6 months",
        range: () => ({
          from: new Date(2026, 3, 14),
          to: new Date(2026, 9, 13),
        }),
      },
    ];
    render(<DateRangePicker aria-label="Period" presets={presets} onValueChange={onChange} />);
    await open();
    await userEvent.click(screen.getByRole("option", { name: "Last 6 months" }));
    expect(onChange.mock.calls[0]![1]).toEqual({ preset: "Last 6 months" });
  });
});

describe("DatePicker", () => {
  it("draws its button like a text input, the same as a select beside it", () => {
    render(<DatePicker aria-label="Expires" />);
    const trigger = screen.getByRole("button", { description: "Expires" });
    expect(trigger).toHaveClass("material-selector");
    expect(trigger).not.toHaveClass("material-secondary", "focus-ring");
  });

  it("opens on a click", async () => {
    render(<DatePicker aria-label="Expires" />);
    const trigger = screen.getByRole("button", { description: "Expires" });
    await userEvent.click(trigger);
    expect(trigger).toHaveAttribute("aria-expanded", "true");
    await popoverLoaded();
    expect(screen.getByRole("dialog", { name: "Choose a date" })).toBeInTheDocument();
    expect(trigger).toHaveAttribute("aria-expanded", "true");
  });

  it("refuses a typed day that is disabled", async () => {
    const onChange = vi.fn();
    render(<DatePicker aria-label="Expires" defaultValue={new Date(2026, 9, 1)} disabledDays={(d) => d > new Date(2026, 9, 13)} onValueChange={onChange} />);
    await userEvent.click(screen.getByRole("button", { description: "Expires" }));
    await popoverLoaded();
    const field = screen.getByRole("textbox", { name: "Date" });
    await userEvent.clear(field);
    await userEvent.type(field, "2027-01-01{Enter}");
    expect(onChange).not.toHaveBeenCalled();
    expect(field).toHaveValue("2027-01-01");
    expect(field).toHaveAttribute("aria-invalid", "true");
    expect(screen.getByRole("alert")).toHaveTextContent("This date can't be chosen. Choose another date.");
    expect(screen.getByRole("button", { description: "Expires" })).toHaveAccessibleName("1 Oct 2026");
  });

  it("reports a typed date once when Enter is followed by Tab", async () => {
    const onChange = vi.fn();
    render(<DatePicker aria-label="Expires" defaultValue={new Date(2026, 9, 1)} onValueChange={onChange} />);
    await userEvent.click(screen.getByRole("button", { description: "Expires" }));
    await popoverLoaded();
    const field = screen.getByRole("textbox", { name: "Date" });
    await userEvent.clear(field);
    await userEvent.type(field, "2026-10-15{Enter}");
    expect(screen.getByRole("button", { description: "Expires" })).toHaveFocus();
    await userEvent.tab();
    expect(onChange).toHaveBeenCalledTimes(1);
    expect(screen.getByRole("button", { description: "Expires" })).toHaveAccessibleName("15 Oct 2026");
  });
});

describe("the trigger's name", () => {
  it.each([
    ["DatePicker", <DatePicker key="d" aria-label="Expires" />, "Expires", "Choose a date"],
    ["DatePicker with a date", <DatePicker key="d" aria-label="Expires" defaultValue={new Date(2027, 0, 1)} />, "Expires", "1 Jan 2027"],
    ["DateRangePicker", <DateRangePicker key="r" aria-label="Period" />, "Period", "Choose a date range"],
    [
      "DateRangePicker with a range",
      <DateRangePicker key="r" aria-label="Period" defaultValue={{ from: new Date(2026, 9, 1), to: new Date(2026, 9, 12) }} />,
      "Period",
      "1 Oct – 12 Oct",
    ],
  ])("%s is what it shows, described by its aria-label", (_, element, purpose, shown) => {
    render(element);
    const trigger = screen.getByRole("button", { name: shown });
    expect(trigger).toHaveAccessibleDescription(purpose);
    expect(trigger).toHaveTextContent(shown);
    expect(trigger).not.toHaveAttribute("aria-label");
  });
  it("comes from aria-labelledby, followed by what it shows", () => {
    render(
      <>
        <span id="period-heading">Usage period</span>
        <DateRangePicker aria-labelledby="period-heading" />
      </>,
    );
    expect(screen.getByRole("button", { name: "Usage period Choose a date range" })).not.toHaveAttribute("aria-describedby");
  });
  it("comes from a field's label, with the help after the value", () => {
    render(
      <>
        <DatePicker label="Expiry date" description="The key stops working at the start of this day." defaultValue={new Date(2027, 0, 1)} />
        <DateRangePicker label="Period" />
      </>,
    );
    expect(screen.getByRole("button", { name: "Expiry date" })).toHaveAccessibleDescription("1 Jan 2027 The key stops working at the start of this day.");
    expect(screen.getByRole("button", { name: "Period" })).toHaveAccessibleDescription("Choose a date range");
  });
  it("is what it shows when nothing else names it", () => {
    render(<DateRangePicker />);
    const trigger = screen.getByRole("button", { name: "Choose a date range" });
    expect(trigger).not.toHaveAttribute("aria-describedby");
  });
});

describe("the typed ISO field and the calendar agree", () => {
  const ymd = (d: Date | null | undefined) => (d ? [d.getFullYear(), d.getMonth() + 1, d.getDate(), d.getHours()] : null);
  for (const tz of TIME_ZONES) {
    describeInTimeZone(tz, () => {
      it("names a picked day as that day when dates are formatted in a zone behind the viewer's", async () => {
        setFormatTimeZone("Pacific/Pago_Pago");
        onTestFinished(() => setFormatTimeZone(undefined));
        const { unmount } = render(<DatePicker aria-label="Expires" defaultValue={new Date(2026, 11, 20)} />);
        expect(screen.getByRole("button", { description: "Expires" })).toHaveAccessibleName("20 Dec 2026");
        await userEvent.click(screen.getByRole("button", { description: "Expires" }));
        await popoverLoaded();
        await userEvent.click(screen.getByRole("button", { name: /December 22, 2026/ }));
        expect(screen.getByRole("button", { description: "Expires" })).toHaveAccessibleName("22 Dec 2026");
        unmount();
        render(<DateRangePicker aria-label="Period" defaultValue={{ from: new Date(2026, 11, 20), to: undefined }} />);
        expect(screen.getByRole("button", { description: "Period" })).toHaveAccessibleName("20 Dec 2026");
      });

      it("shows a picked day as that day", async () => {
        const onChange = vi.fn();
        render(<DatePicker aria-label="Expires" defaultValue={new Date(2026, 11, 20)} onValueChange={onChange} />);
        expect(screen.getByRole("button", { description: "Expires" })).toHaveAccessibleName("20 Dec 2026");
        await userEvent.click(screen.getByRole("button", { description: "Expires" }));
        await popoverLoaded();
        const field = screen.getByRole("textbox", { name: "Date" });
        expect(field).toHaveValue("2026-12-20");
        await userEvent.click(screen.getByRole("button", { name: /next month/i }));
        await userEvent.click(screen.getByRole("button", { name: /January 1, 2027/ }));
        expect(ymd(onChange.mock.lastCall?.[0])).toEqual([2027, 1, 1, 0]);
        const trigger = screen.getByRole("button", { description: "Expires" });
        expect(trigger).toHaveAccessibleName("1 Jan 2027");
        await userEvent.click(trigger);
        await popoverLoaded();
        expect(screen.getByRole("textbox", { name: "Date" })).toHaveValue("2027-01-01");
      });

      it("takes a typed day as that day", async () => {
        const onChange = vi.fn();
        render(<DatePicker aria-label="Expires" defaultValue={new Date(2027, 0, 1)} onValueChange={onChange} />);
        await userEvent.click(screen.getByRole("button", { description: "Expires" }));
        await popoverLoaded();
        const field = screen.getByRole("textbox", { name: "Date" });
        expect(field).toHaveValue("2027-01-01");
        await userEvent.clear(field);
        await userEvent.type(field, "2027-01-15");
        await userEvent.click(screen.getByRole("dialog"));
        expect(ymd(onChange.mock.lastCall?.[0])).toEqual([2027, 1, 15, 0]);
        expect(field).toHaveValue("2027-01-15");
        expect(screen.getByRole("button", { description: "Expires" })).toHaveAccessibleName("15 Jan 2027");
        expect(screen.getByRole("gridcell", { selected: true })).toHaveTextContent(/^15$/);
        await userEvent.clear(field);
        await userEvent.type(field, "2027-03-28");
        await userEvent.click(screen.getByRole("dialog"));
        expect(ymd(onChange.mock.lastCall?.[0])).toEqual([2027, 3, 28, 0]);
        expect(field).toHaveValue("2027-03-28");
        expect(screen.getByRole("button", { description: "Expires" })).toHaveAccessibleName("28 Mar 2027");
      });

      it("keeps text that isn't a date and asks for the format", async () => {
        const onChange = vi.fn();
        render(<DatePicker aria-label="Expires" defaultValue={new Date(2027, 0, 1)} onValueChange={onChange} />);
        await userEvent.click(screen.getByRole("button", { description: "Expires" }));
        await popoverLoaded();
        const field = screen.getByRole("textbox", { name: "Date" });
        await userEvent.clear(field);
        await userEvent.type(field, "2027-02-30{Enter}");
        expect(onChange).not.toHaveBeenCalled();
        expect(field).toHaveValue("2027-02-30");
        expect(field).toHaveAccessibleDescription("Enter the date as YYYY-MM-DD.");
        await userEvent.clear(field);
        await userEvent.tab();
        expect(field).toHaveValue("2027-01-01");
        expect(field).not.toHaveAttribute("aria-invalid");
      });

      it("shows and takes a range's days as those days", async () => {
        const onChange = vi.fn<(r: DateRange | null) => void>();
        render(
          <DateRangePicker
            aria-label="Period"
            defaultValue={{
              from: new Date(2026, 11, 31),
              to: new Date(2027, 0, 1),
            }}
            onValueChange={onChange}
          />,
        );
        expect(screen.getByRole("button", { description: "Period" })).toHaveAccessibleName("31 Dec 2026 – 1 Jan 2027");
        await userEvent.click(screen.getByRole("button", { description: "Period" }));
        await popoverLoaded();
        const start = screen.getByRole("textbox", { name: "Start date" });
        const end = screen.getByRole("textbox", { name: "End date" });
        expect(start).toHaveValue("2026-12-31");
        expect(end).toHaveValue("2027-01-01");
        await userEvent.clear(end);
        await userEvent.type(end, "2027-01-07");
        await userEvent.click(screen.getByRole("dialog"));
        expect(end).toHaveValue("2027-01-07");
        await userEvent.click(screen.getByRole("button", { name: "Apply" }));
        const range = onChange.mock.lastCall?.[0];
        expect(ymd(range?.from)).toEqual([2026, 12, 31, 0]);
        expect(ymd(range?.to)).toEqual([2027, 1, 7, 0]);
        expect(screen.getByRole("button", { description: "Period" })).toHaveAccessibleName("31 Dec 2026 – 7 Jan 2027");
      });
    });
  }
});

describe("DatePicker, opened again", () => {
  it("shows the chosen day's month, not the one somebody last looked at", async () => {
    render(<DatePicker aria-label="Expires" defaultValue={new Date(2026, 9, 20)} />);
    const field = screen.getByRole("button", { description: "Expires" });
    await userEvent.click(field);
    await popoverLoaded();
    await userEvent.click(screen.getByRole("button", { name: /next month/i }));
    expect(screen.getByRole("grid", { name: /November 2026/ })).toBeInTheDocument();
    await userEvent.keyboard("{Escape}");
    await userEvent.click(field);
    expect(await screen.findByRole("grid", { name: /October 2026/ })).toBeInTheDocument();
  });
});
