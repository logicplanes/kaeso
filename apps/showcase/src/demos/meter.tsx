import { Badge, LimitMeter, List, Meter, Progress, icons, Icon } from "@logicplanes/kaeso-ui";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "Meter",
  description: "Shows how much of a budget or limit is used, and warns by its color before it runs out.",
  group: "Charts and numbers",
  entry: "meter",
  import: "Meter, LimitMeter, Progress",
  a11y: [
    "role=meter with the value as text (“$32.10 of $50.00”), then “near the limit” or “limit reached”.",
    "The color never stands alone: the figure is always beside the bar, and a limit that is reached says so.",
    "Where the alerts are is a description for screen readers and a tooltip for a pointer.",
  ],
  instead: [
    { when: "The parts of a whole, such as the kinds of tokens", use: "share-bar" },
    { when: "Who or what used the most", use: "rank-list" },
    { when: "How the use went, day by day", use: "timeseries-chart" },
    { when: "A short wait for something small", use: "loader" },
  ],
};
export const examples = [
  { id: "limits", title: "A project's limits", fn: "Limits" },
  { id: "list", title: "In a list", fn: "InAList" },
];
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
export function InAList() {
  const rows = [
    { id: "spend", name: "Spend budget", icon: icons.budget, figure: "$54.85 of $90.00", value: 0.61, resets: "Resets in 5 days" },
    { id: "tokens", name: "Token budget", icon: icons.stack, figure: "17.2M of 20M", value: 0.86, resets: "Resets in 20 h" },
    { id: "rate", name: "Request rate", icon: icons.requestLog, figure: "12 of 60", value: 0.2, resets: "Last minute" },
  ];
  return (
    <div className="w-full">
      <List
        aria-label="Limits"
        items={rows.map(({ id, name, icon, figure, value, resets }) => ({
          id,
          glyph: <Icon icon={icon} size="sm" />,
          title: name,
          meta: (
            <span className="flex items-center gap-12 text-small text-fg-secondary tabular">
              {figure}
              <Meter className="w-120 max-sm:hidden" value={value} aria-label={name} />
            </span>
          ),
          date: <span className="text-small text-fg-secondary">{resets}</span>,
        }))}
      />
    </div>
  );
}

export const kinds = [
  { name: "A label and its value", says: "for any quota", fn: "Budget" },
  { name: "A limit", says: "with its window, what happens at its end and when it starts anew", fn: "Limit" },
  { name: "A plain share", says: "for what can't run out", fn: "Share" },
  { name: "Progress", says: "for work that is under way", fn: "Work" },
];
export const conditions = [
  { name: "Nothing used", fn: "Nothing" },
  { name: "From 80%", fn: "Near" },
  { name: "Reached, requests refused", fn: "Refused" },
  { name: "Reached, alerts only", fn: "AlertsOnly" },
  { name: "Progress of unknown length", fn: "Unknown" },
  { name: "Too long", fn: "TooLong" },
];
export function Budget() {
  return (
    <Meter className="w-full max-w-320" label="Monthly budget" value={0.642} valueLabel="$32.10 of $50.00" thresholds={[0.8]} caption="Resets in 12 days" />
  );
}
export function Limit() {
  return (
    <LimitMeter
      className="w-full max-w-320"
      kind="spend"
      scope="Spend budget"
      window="Per month"
      used={12.4}
      limit={90}
      valueLabel="$12.40 of $90.00"
      alerts={[0.5, 0.8]}
      resets="Resets in 5 days"
    />
  );
}
export function Share() {
  return <Meter className="w-full max-w-320" tone="neutral" label="Tools turned on" value={0.75} valueLabel="9 of 12" />;
}
export function Work() {
  return <Progress className="max-w-320" label="Calls" value={0.75} valueLabel="3 of 4" />;
}
export function Nothing() {
  return <Meter className="w-full max-w-320" label="Monthly budget" value={0} valueLabel="$0.00 of $50.00" thresholds={[0.5, 0.8]} />;
}
export function Near() {
  return <Meter className="w-full max-w-320" label="Monthly budget" value={0.86} valueLabel="$43.00 of $50.00" thresholds={[0.5, 0.8]} />;
}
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
export function Unknown() {
  return <Progress className="max-w-320" label="Exporting the request log" />;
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
    <>
      <StateSection title="Levels: empty, a trace, under, at 80%, over, over with alerts only, not known, neutral">
        <div className="flex w-400 flex-col gap-24">
          <Meter label="Requests per minute" value={0} valueLabel="0 of 600" thresholds={[0.8]} />
          <Meter label="Monthly budget" value={0.003} valueLabel="$0.12 of $40.00" thresholds={[0.5, 0.8]} />
          <Meter label="Requests per minute" value={0.31} valueLabel="186 of 600" thresholds={[0.8]} />
          <Meter label="Requests per minute" value={0.8} valueLabel="480 of 600" thresholds={[0.8]} caption="Alert sent at 80%" />
          <Meter label="Tokens per day" value={1.04} valueLabel="1.04M of 1M" thresholds={[0.8]} caption="Requests are refused until midnight" />
          <Meter label="Tokens per day" value={1.04} valueLabel="1.04M of 1M" thresholds={[0.8]} hard={false} caption="Only alerts" />
          <Meter label="Tokens per day" value={Number.NaN} valueLabel="–" />
          <Meter label="Storage" tone="neutral" value={0.42} valueLabel="4.2 GB of 10 GB" />
        </div>
      </StateSection>
      <StateSection title="In a card, with leading content and a long label">
        <div className="flex w-400 flex-col gap-24 rounded-group bg-raised p-20 shadow-xs">
          <Meter
            label="Output tokens per day for the checkout assistant production key"
            leading={<Badge>Key</Badge>}
            value={0.64}
            valueLabel="640K of 1M"
            thresholds={[0.5, 0.8]}
          />
          <Limits />
        </div>
      </StateSection>
      <StateSection title="Progress">
        <div className="flex w-400 flex-col gap-24">
          <Progress label="Calls" value={0.75} valueLabel="3 of 4" />
          <Progress aria-label="Export" value={0.38} />
          <Progress aria-label="Loading logs" />
        </div>
      </StateSection>
      <StateSection title="Gauge, deprecated">
        <div className="flex w-640 flex-wrap gap-32">
          <Meter shape="gauge" aria-label="Monthly budget used" value={0.64} label="of $2,000.00 budget" valueLabel="$1,284.50" />
          <Meter shape="gauge" aria-label="Tokens used" value={0.86} label="of 50M tokens" valueLabel="43M" />
          <Meter shape="gauge" aria-label="Over" value={1.05} label="over budget" />
          <Meter shape="gauge" aria-label="Nothing used" value={0} label="used" />
        </div>
      </StateSection>
    </>
  );
}
