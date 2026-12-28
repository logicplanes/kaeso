import { useId, useRef, useState, type KeyboardEvent } from "react";
import type { DateRange } from "react-day-picker";
import { Calendar, type CalendarProps } from "../calendar/calendar.js";
import { useMediaQuery, usePhoneSheet } from "../../hooks/use-phone.js";
import { cn } from "../../utils/cn.js";
import { Popover } from "../popover/popover.js";
import { Button } from "../button/button.js";
import { Icon } from "../icon/icon.js";
import { icons } from "../../icons/vocabulary.js";
import { ISO_PROBLEM, IsoField, isoProblemText, type IsoProblem } from "./iso-field.js";
import type { DateRangePreset } from "./date-picker.js";
import { useUiText } from "../../i18n/context.js";

function moveAmongOptions(e: KeyboardEvent<HTMLDivElement>, columns: number) {
  const options = [...e.currentTarget.querySelectorAll<HTMLElement>("[role=option]")];
  const at = options.indexOf(document.activeElement as HTMLElement);
  if (at < 0) return;
  const step: Record<string, number> = { ArrowDown: columns, ArrowUp: -columns, ...(columns > 1 ? { ArrowRight: 1, ArrowLeft: -1 } : {}) };
  const to = e.key === "Home" ? 0 : e.key === "End" ? options.length - 1 : step[e.key] !== undefined ? at + step[e.key]! : null;
  if (to === null) return;
  e.preventDefault();
  options[Math.max(0, Math.min(options.length - 1, to))]?.focus();
}

export interface RangePopupProps {
  range: DateRange | null;
  preset: string | null;
  presets: DateRangePreset[];
  onPick: (range: DateRange, preset: string | null) => void;
  onClose: () => void;
  weekStartsOn: CalendarProps["weekStartsOn"];
  disabledDays: ((date: Date) => boolean) | undefined;
}

type Problems = Record<"from" | "to", IsoProblem>;
const NO_PROBLEMS: Problems = { from: null, to: null };

const useWide = () => !useMediaQuery("(max-width: 767px)");

/** What was typed stands there and isn't the day it means; without a start date there is just nothing yet. */
const unread = (problem: IsoProblem) => problem === "format" || problem === "unavailable";

const monthOf = (d: Date) => new Date(d.getFullYear(), d.getMonth(), 1);
const addMonths = (d: Date, n: number) => new Date(d.getFullYear(), d.getMonth() + n, 1);
const sameDay = (a: Date | undefined, b: Date | undefined) => a?.toDateString() === b?.toDateString();

export function RangePopup({ range, preset, presets, onPick, onClose, weekStartsOn, disabledDays }: RangePopupProps) {
  const wide = useWide();
  const phone = usePhoneSheet();
  const t = useUiText();
  const months = wide ? 2 : 1;
  const [draft, setDraft] = useState<DateRange | undefined>(range ?? undefined);
  // What is typed is taken and applied by one press of Enter, before the next render.
  const latest = useRef(draft);
  const [custom, setCustom] = useState(preset === null && !!range);
  const [last, setLast] = useState(() => monthOf(range?.to ?? range?.from ?? new Date()));
  const errorId = useId();
  const [problems, setProblems] = useState(NO_PROBLEMS);
  // Leaving a field by pressing Apply says what is wrong with it just before Apply asks.
  const wrong = useRef(problems);
  const report = (field: "from" | "to", problem: IsoProblem) => {
    wrong.current = { ...wrong.current, [field]: problem };
    setProblems(wrong.current);
  };
  // Days chosen in the calendar take the place of what stands in the fields, also of what can't be read.
  const [chosen, setChosen] = useState(0);
  const fields = useRef<HTMLDivElement | null>(null);
  const first = addMonths(last, 1 - months);
  const shows = (d: Date) => d >= first && monthOf(d) <= last;
  const selected = custom ? null : preset;
  // One option is the list's tab stop: the one that is marked, else the first.
  const stop = custom || presets.some((p) => (p.id ?? p.label) === selected) ? selected : (presets[0]?.id ?? presets[0]?.label ?? null);
  const edit = (next: DateRange | undefined) => {
    latest.current = next;
    setDraft(next);
    if (next?.from && wrong.current.from === "missing") report("from", null);
    setCustom(true);
  };
  const typed = (which: "from" | "to", d: Date) => {
    if (disabledDays?.(d)) return false;
    const other = which === "from" ? latest.current?.to : latest.current?.from;
    const next = which === "from" ? { from: d, to: other && other < d ? d : other } : { from: other && other > d ? d : other, to: d };
    // The other field follows a day beyond it, and shows that one then.
    if (which === "from" ? next.to !== other : next.from !== other) report(which === "from" ? "to" : "from", null);
    edit(next);
    if (!shows(d)) setLast(which === "to" || months === 1 ? monthOf(d) : addMonths(monthOf(d), months - 1));
    return true;
  };
  const goTo = (field: 0 | 1) => {
    const input = fields.current?.querySelectorAll("input")[field];
    input?.focus();
    input?.select();
  };
  const apply = () => {
    const { from, to = from } = latest.current ?? {};
    if (unread(wrong.current.from)) return goTo(0);
    if (unread(wrong.current.to)) return goTo(1);
    if (!from) {
      report("from", "missing");
      goTo(0);
    } else if (!custom && sameDay(from, range?.from) && sameDay(to, range?.to)) onClose();
    else onPick({ from, to }, null);
  };
  const item = cn(
    "flex min-h-32 w-full cursor-pointer items-center justify-between gap-10 rounded-item px-10 text-start text-body text-fg transition-control select-none coarse:min-h-44",
    "hover:bg-item-hover active:bg-item-pressed focus-ring-inset",
  );
  const check = (on: boolean) => <Icon icon={icons.check} size="sm" className={cn("shrink-0 text-fg", !on && "invisible")} />;
  const problem = problems.from ?? problems.to;

  return (
    <Popover.Content
      padding="none"
      aria-label={t("datePicker.chooseRange", "Choose a date range")}
      className={cn(!wide && "w-360 max-w-(--available-width) foot:w-full")}
    >
      <div className={cn("flex", !wide && "flex-col")}>
        <div
          className={cn("shrink-0 p-6 foot:px-10", wide ? "flex min-w-160 flex-col hairline-r" : cn("grid grid-cols-2", (!phone || custom) && "hairline-b"))}
          role="listbox"
          aria-label={t("datePicker.presets", "Presets")}
          aria-orientation={wide ? "vertical" : undefined}
          onKeyDown={(e) => moveAmongOptions(e, wide ? 1 : 2)}
        >
          {presets.map((p) => {
            const id = p.id ?? p.label;
            return (
              <button
                key={id}
                type="button"
                role="option"
                aria-selected={selected === id}
                tabIndex={stop === id ? 0 : -1}
                className={item}
                onClick={() => onPick(p.range(), id)}
              >
                <span className="min-w-0">{p.label}</span>
                {check(selected === id)}
              </button>
            );
          })}
          <button type="button" role="option" aria-selected={custom} tabIndex={stop === null ? 0 : -1} className={item} onClick={() => setCustom(true)}>
            <span className="min-w-0">{t("datePicker.custom", "Custom")}</span>
            {check(custom)}
          </button>
        </div>
        {/* On a phone the days wait for Custom: a preset is one tap, and the list stays within the thumb's reach. */}
        <div className={cn("flex-col p-12 foot:px-20 foot:pb-20", !phone || custom ? "flex" : "hidden", wide ? "-mt-5" : "items-center")}>
          <Calendar
            mode="range"
            numberOfMonths={months}
            selected={draft}
            month={first}
            onMonthChange={(m) => setLast(addMonths(m, months - 1))}
            onSelect={(r) => {
              wrong.current = NO_PROBLEMS;
              setProblems(NO_PROBLEMS);
              setChosen((n) => n + 1);
              edit(r as DateRange | undefined);
            }}
            weekStartsOn={weekStartsOn}
            disabled={disabledDays}
          />
          {/* Inputs write 16px on a touch screen, so in the narrow popup the two dates take a row of their own and Apply goes under them. */}
          <div ref={fields} className={cn("mt-12 flex items-center gap-8 self-stretch", !wide && "flex-wrap")}>
            <div className={cn("flex min-w-0 flex-1 items-center gap-8", !wide && "basis-full")}>
              <IsoField
                key={`from ${chosen}`}
                label={t("datePicker.startDate", "Start date")}
                value={draft?.from}
                invalid={problems.from !== null}
                errorId={errorId}
                onProblem={(p) => report("from", p)}
                onCommit={(d) => typed("from", d)}
                onEnter={() => goTo(1)}
              />
              <span className="text-fg-tertiary" aria-hidden>
                –
              </span>
              <IsoField
                key={`to ${chosen}`}
                label={t("datePicker.endDate", "End date")}
                value={draft?.to}
                invalid={problems.to !== null}
                errorId={errorId}
                onProblem={(p) => report("to", p)}
                onCommit={(d) => typed("to", d)}
                onEnter={apply}
              />
            </div>
            {/* As far under the fields as a dialog's buttons. */}
            <div className={cn("dialog-actions", !wide && "basis-full pt-12")}>
              <Button size="sm" variant="primary" fullWidth={!wide} onClick={apply}>
                {t("datePicker.apply", "Apply")}
              </Button>
            </div>
          </div>
          <p id={errorId} role="alert" className={cn(ISO_PROBLEM, "w-0 min-w-full")}>
            {isoProblemText(t, problem)}
          </p>
        </div>
      </div>
    </Popover.Content>
  );
}
