import { Heatmap } from "@logicplanes/kaeso-ui";
import { rng } from "~/fixtures/kaeso";
import { StateSection } from "~/lib/states";

const r = rng(3);
const hours = Array.from({ length: 24 }, (_, h) => String(h).padStart(2, "0"));
const days = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const values = days.map((_, d) =>
  hours.map((_, h) => Math.round((d < 5 ? 1 : 0.3) * Math.max(0, Math.sin(((h - 6) / 24) * Math.PI)) * 400 * (0.6 + r() * 0.5))),
);

export const meta = {
  title: "Heatmap",
  description: "Shows when something happens: at which hours, and on which days of the week, the requests come.",
  group: "Charts and numbers",
  entry: "charts",
  import: "Heatmap",
  keyboard: [
    ["Tab", "Moves to the grid and shows the first cell"],
    ["← → ↑ ↓", "Moves from cell to cell and shows each value"],
    ["Home End", "Jumps to the first or last cell of the row"],
    ["Escape", "Hides the value"],
  ],
  a11y: [
    "A hidden data table carries every value; “View as table” shows it.",
    "The grid is one tab stop, and the value of the cell the arrow keys reach is announced politely.",
    "One color from light to strong, so the pattern reads without telling hues apart.",
  ],
  instead: [
    { when: "How much each hour or day had, to compare exactly", use: "bar-chart" },
    { when: "How it went over the period", use: "timeseries-chart" },
  ],
};
export const examples = [{ id: "week", title: "Requests by hour", fn: "Week" }];
export function Week() {
  return <Heatmap aria-label="Requests by hour and weekday" rows={days} columns={hours} values={values} />;
}

export const kinds = [
  { name: "Hours and weekdays", says: "for when people work with it", fn: "Week", wide: true },
  { name: "Weekdays and weeks", says: "for busy and quiet days over half a year", fn: "HalfYear", wide: true },
];
export const conditions = [
  { name: "Nothing at any hour", fn: "Zero" },
  { name: "No data", fn: "Nothing" },
  { name: "Little room", fn: "LittleRoom" },
];
const weeks = Array.from({ length: 26 }, (_, w) => `W${w + 15}`);
const daily = days.map((_, d) => weeks.map((_, w) => Math.round((d < 5 ? 1 : 0.15) * (900 + w * 60) * (0.5 + r() * 0.6))));
export function HalfYear() {
  return <Heatmap aria-label="Requests by weekday and week" rows={days} columns={weeks} values={daily} columnLabelEvery={4} />;
}
export function Zero() {
  return <Heatmap aria-label="Errors by hour and weekday" rows={days} columns={hours} values={days.map(() => hours.map(() => 0))} />;
}
export function Nothing() {
  return <Heatmap aria-label="Requests by hour and weekday" rows={[]} columns={[]} values={[]} />;
}
export function LittleRoom() {
  return (
    <div className="w-full max-w-240">
      <Heatmap aria-label="Requests by hour and weekday" rows={days} columns={hours} values={values} />
    </div>
  );
}

const longDays = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];

export function States() {
  return (
    <>
      <StateSection title="Ramp">
        <div className="w-640">
          <Week />
        </div>
      </StateSection>
      <StateSection title="Narrow: the hours scroll sideways with a fade; long row names">
        <div className="w-280">
          <Heatmap aria-label="Requests by hour and weekday, narrow" rows={longDays} columns={hours} values={values} />
        </div>
      </StateSection>
      <StateSection title="Every hour zero, and no data">
        <div className="flex w-640 flex-col gap-40">
          <Heatmap aria-label="Errors by hour and weekday, none" rows={days} columns={hours} values={days.map(() => hours.map(() => 0))} />
          <Heatmap aria-label="Requests by hour, no data" rows={[]} columns={[]} values={[]} />
        </div>
      </StateSection>
    </>
  );
}
