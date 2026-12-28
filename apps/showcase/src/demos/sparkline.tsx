import { Sparkline } from "@logicplanes/kaeso-ui";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "Sparkline",
  description: "One series inline: 80×24, the last point as a dot.",
  group: "Charts and numbers",
  entry: "charts",
  import: "Sparkline",
};
export const examples = [
  { id: "inline", title: "Inline", fn: "InlineDemo" },
  {
    id: "fluid",
    title: "Fluid",
    fn: "Fluid",
    description: "fluid fills its container's width, as under a figure of a Dashboard; the line keeps its weight at any width.",
  },
];
export function Fluid() {
  return (
    <div className="flex w-full max-w-480 flex-col gap-16">
      <Sparkline fluid aria-label="Requests over 14 days, rising" values={[12, 18, 15, 22, 28, 26, 34, 31, 36, 40, 38, 44, 47, 52]} />
      <div className="w-200">
        <Sparkline fluid aria-label="Errors over 14 days, falling" color="var(--k-viz-4)" values={[9, 8, 8, 7, 6, 7, 5, 5, 4, 4, 3, 3, 2, 2]} />
      </div>
    </div>
  );
}
export function InlineDemo() {
  return (
    <div className="flex items-center gap-12 text-body text-fg">
      <span className="mono text-small">gpt-6.2-sol</span>
      <Sparkline aria-label="Requests over 7 days, rising" values={[12, 18, 15, 22, 28, 26, 34]} />
      <span className="tabular">34</span>
    </div>
  );
}
export function States() {
  return (
    <StateSection title="Colors, flat, one value, none">
      <div className="flex flex-col gap-12">
        <Sparkline aria-label="Blue" values={[3, 5, 4, 8, 7, 9, 12]} />
        <Sparkline aria-label="Emerald" color="var(--k-viz-3)" values={[9, 7, 8, 6, 7, 5, 4]} />
        <Sparkline aria-label="Amber" color="var(--k-viz-2)" values={[2, 4, 3, 6, 5, 7, 8]} />
        <Sparkline aria-label="Flat" values={[5, 5, 5, 5, 5]} />
        <Sparkline aria-label="Negative and positive" values={[-2, 1, -1, 3, 2, -3, 4]} />
        <Sparkline aria-label="One value" values={[5]} />
        <Sparkline aria-label="No values" values={[]} />
        <div className="w-320">
          <Sparkline fluid aria-label="Fluid" values={[3, 5, 4, 8, 7, 9, 12]} />
        </div>
        <div className="w-320">
          <Sparkline fluid aria-label="Fluid, one value" values={[5]} />
        </div>
      </div>
    </StateSection>
  );
}
