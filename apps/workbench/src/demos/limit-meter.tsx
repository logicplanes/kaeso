import { LimitMeter } from "@logicplanes/kaeso-ui";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "LimitMeter",
  description: "Shows how much of a limit is used, over which window, what happens at its end and when it starts anew.",
  group: "Charts and numbers",
  entry: "kaeso",
  import: "LimitMeter",
  variants: "USAGE",
  a11y: [
    "role=meter with the value as text (“$54.85 of $90.00”), then “near the limit” or “limit reached”.",
    "The color never stands alone: the figure is always beside the bar, and a limit that is reached says so.",
    "Where the alerts are is a description for screen readers and a tooltip for a pointer.",
  ],
  instead: [
    { when: "A quota that isn't one of Kaeso's limits", use: "meter" },
    { when: "The parts of a whole, such as the kinds of tokens", use: "share-bar" },
    { when: "Who or what used the most", use: "rank-list" },
  ],
};
export const examples = [{ id: "limits", title: "A project's limits", fn: "Limits" }];
export function Limits() {
  return (
    <div className="flex w-480 max-w-full flex-col gap-24">
      <LimitMeter
        kind="spend"
        scope="Spend budget"
        window="Per month"
        used={54.85}
        limit={90}
        valueLabel="$54.85 of $90.00"
        alerts={[0.5, 0.8, 1]}
        resets="Resets in 5 days"
      />
      <LimitMeter
        kind="tokens"
        scope="Token budget"
        window="Per day"
        used={17_240_000}
        limit={20_000_000}
        valueLabel="17.2M of 20M"
        alerts={[0.5, 0.8, 1]}
        hard={false}
        resets="Resets in 20 h"
      />
      <LimitMeter
        kind="requests"
        scope="Request rate"
        window="Per minute"
        used={12}
        limit={60}
        valueLabel="12 of 60"
        alerts={[]}
        resets="Over the last minute"
      />
    </div>
  );
}

export const conditions = [
  { name: "Reached, requests refused", fn: "Refused" },
  { name: "Reached, alerts only", fn: "AlertsOnly" },
  { name: "Too long", fn: "TooLong" },
];
export function Refused() {
  return (
    <LimitMeter
      className="w-full max-w-320"
      kind="spend"
      scope="Spend budget"
      window="Per day"
      used={6.42}
      limit={5}
      valueLabel="$6.42 of $5.00"
      resets="Resets in 20 h"
    />
  );
}
export function AlertsOnly() {
  return (
    <LimitMeter
      className="w-full max-w-320"
      kind="tokens"
      scope="Token budget"
      window="In total"
      used={1_050_000}
      limit={1_000_000}
      valueLabel="1.05M of 1M"
      hard={false}
      resets="Never resets"
    />
  );
}
export function TooLong() {
  return (
    <LimitMeter
      className="w-full max-w-320"
      kind="spend"
      scope="Checkout assistant production worker in eu-west"
      window="Per month"
      used={1200}
      limit={5000}
      valueLabel="$1,200.00 of $5,000.00"
      resets="Resets in 19 days"
    />
  );
}
export function States() {
  return (
    <StateSection title="Kinds of limits, reached, alerts only, and too long">
      <div className="flex flex-col gap-32">
        <Limits />
        <Refused />
        <AlertsOnly />
        <TooLong />
      </div>
    </StateSection>
  );
}
