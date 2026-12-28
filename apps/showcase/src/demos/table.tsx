import { Empty, Link, ProviderBadge, Section, Table } from "@logicplanes/kaeso-ui";
import { models, providerNames } from "~/fixtures/kaeso";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "Table",
  description: "A few things side by side that are only read: what models cost, what a setting does, what an install stores.",
  group: "Rows and tables",
  entry: "table",
  import: "Table",
  keyboard: [
    ["Tab", "Reaches a table wider than its place, and only such a table"],
    ["Left Right", "Scrolls it sideways"],
  ],
  a11y: [
    "It is a plain HTML table, so a screen reader says each cell with its column's heading.",
    "Give it an aria-label or stand it under a heading, so people know which table they are in.",
  ],
  instead: [
    { when: "Rows people sort, filter, choose or open", use: "data-table" },
    { when: "Things known by their name, with little beside it", use: "list" },
    { when: "The facts about one thing", use: "key-value" },
    { when: "Who or what used the most", use: "rank-list" },
  ],
};
export const examples = [{ id: "prices", title: "Prices", fn: "Prices" }];
export const kinds = [
  { name: "Sentences", says: "that wrap beside a short name", fn: "Notes", wide: true },
  { name: "Five columns or more", says: "stand closer together by themselves", fn: "Reference", wide: true },
  { name: "A state", says: "as a word in its color", fn: "Tones", wide: true },
];
export const conditions = [
  { name: "Wider than its place: it scrolls sideways", fn: "Narrow" },
  { name: "Nothing to show yet", fn: "Nothing" },
];
export function Prices() {
  return (
    <div className="w-640 max-w-full">
      <Table aria-label="Prices per million tokens">
        <Table.Head>
          <Table.Row>
            <Table.HeaderCell>Model</Table.HeaderCell>
            <Table.HeaderCell>Provider</Table.HeaderCell>
            <Table.HeaderCell align="end">Input / M</Table.HeaderCell>
            <Table.HeaderCell align="end">Output / M</Table.HeaderCell>
          </Table.Row>
        </Table.Head>
        <Table.Body>
          {models.map((m) => (
            <Table.Row key={m.id}>
              <Table.Cell className="whitespace-nowrap">{m.name}</Table.Cell>
              <Table.Cell>
                <ProviderBadge provider={m.provider} name={providerNames[m.provider] ?? m.provider} withName size="sm" />
              </Table.Cell>
              <Table.Cell align="end">${m.input}</Table.Cell>
              <Table.Cell align="end">${m.output}</Table.Cell>
            </Table.Row>
          ))}
        </Table.Body>
      </Table>
    </div>
  );
}
const limits = [
  {
    key: "checkout-web",
    limit: "600 requests a minute",
    note: "Requests over the limit get a 429 with the seconds to wait.",
    href: "https://docs.kaeso.app/console/limits-and-budgets",
    link: "How limits and budgets work",
  },
  {
    key: "ci-runner",
    limit: "$50.00 a month",
    note: "The key stops at its budget until the month resets or an owner raises it.",
    href: "https://docs.kaeso.app/console/api-keys",
    link: "Raise a key's budget",
  },
  {
    key: "checkout-worker",
    limit: "None",
    note: "Uses the project's limits.",
    href: "https://docs.kaeso.app/console/limits-and-budgets",
    link: "Project limits",
  },
] as const;
export function Notes() {
  return (
    <Table aria-label="Limits of the keys">
      <Table.Head>
        <Table.Row>
          <Table.HeaderCell>Key</Table.HeaderCell>
          <Table.HeaderCell>Limit</Table.HeaderCell>
          <Table.HeaderCell>Note</Table.HeaderCell>
        </Table.Row>
      </Table.Head>
      <Table.Body>
        {limits.map((l) => (
          <Table.Row key={l.key}>
            <Table.Cell className="whitespace-nowrap">{l.key}</Table.Cell>
            <Table.Cell className="min-w-120">{l.limit}</Table.Cell>
            <Table.Cell className="min-w-200">
              {l.note} <Link href={l.href}>{l.link}</Link>
            </Table.Cell>
          </Table.Row>
        ))}
      </Table.Body>
    </Table>
  );
}
const settings = [
  {
    variable: "KAESO_LISTEN",
    key: "listen",
    type: "text",
    default: "0.0.0.0:8080",
    does: "The address of the model API, the Platform API and the health checks.",
  },
  {
    variable: "KAESO_METRICS_LISTEN",
    key: "metrics_listen",
    type: "text",
    default: "127.0.0.1:9100",
    does: "The address of the Prometheus metrics. Never forward it publicly.",
  },
  { variable: "KAESO_TRUSTED_PROXIES", key: "trusted_proxies", type: "list", default: "none", does: "Networks whose X-Forwarded-For the gateway believes." },
] as const;
export function Reference() {
  return (
    <Table aria-label="Settings of the gateway">
      <Table.Head>
        <Table.Row>
          <Table.HeaderCell>Variable</Table.HeaderCell>
          <Table.HeaderCell>TOML key</Table.HeaderCell>
          <Table.HeaderCell>Type</Table.HeaderCell>
          <Table.HeaderCell>Default</Table.HeaderCell>
          <Table.HeaderCell>What it does</Table.HeaderCell>
        </Table.Row>
      </Table.Head>
      <Table.Body>
        {settings.map((s) => (
          <Table.Row key={s.variable}>
            <Table.Cell className="mono text-small">{s.variable}</Table.Cell>
            <Table.Cell className="mono text-small">{s.key}</Table.Cell>
            <Table.Cell>{s.type}</Table.Cell>
            <Table.Cell className="mono text-small whitespace-nowrap">{s.default}</Table.Cell>
            <Table.Cell className="min-w-140">{s.does}</Table.Cell>
          </Table.Row>
        ))}
      </Table.Body>
    </Table>
  );
}
const providers = [
  { name: "OpenAI", state: "Reachable", tone: undefined, latency: "412 ms" },
  { name: "Anthropic", state: "Slower than usual", tone: "warning", latency: "2.1 s" },
  { name: "Northwind vLLM", state: "Unreachable", tone: "danger", latency: "–" },
] as const;
export function Tones() {
  return (
    <Table aria-label="Providers">
      <Table.Head>
        <Table.Row>
          <Table.HeaderCell>Provider</Table.HeaderCell>
          <Table.HeaderCell>State</Table.HeaderCell>
          <Table.HeaderCell align="end">Median latency</Table.HeaderCell>
        </Table.Row>
      </Table.Head>
      <Table.Body>
        {providers.map((p) => (
          <Table.Row key={p.name}>
            <Table.Cell>{p.name}</Table.Cell>
            <Table.Cell tone={p.tone}>{p.state}</Table.Cell>
            <Table.Cell align="end">{p.latency}</Table.Cell>
          </Table.Row>
        ))}
      </Table.Body>
    </Table>
  );
}
export function Narrow() {
  return (
    <div className="w-280">
      <Prices />
    </div>
  );
}
export function Nothing() {
  return (
    <div className="w-280">
      <Section title="Storage by project" spacing="none">
        <Empty size="compact" title="No request logs yet" />
      </Section>
    </div>
  );
}
export function States() {
  return (
    <>
      <StateSection title="Table">
        <Prices />
      </StateSection>
      <StateSection title="Tones">
        <Tones />
      </StateSection>
      <StateSection title="Wrapping">
        <div className="w-560">
          <Notes />
        </div>
      </StateSection>
      <StateSection title="Five columns">
        <div className="w-640">
          <Reference />
        </div>
      </StateSection>
      <StateSection title="At 280px: it scrolls sideways in its own box, under a fade">
        <Narrow />
      </StateSection>
    </>
  );
}
