import { CapabilityIcons, List, ModelLabel, ProviderBadge, RankList, SOURCE_NAMES, SourceBadge, Table } from "@logicplanes/kaeso-ui";
import { models, providerNames } from "~/fixtures/kaeso";
import { StateCell, StateMatrix, StateRow, StateSection } from "~/lib/states";

export const meta = {
  title: "Provider and model",
  description: "Says which model answered, whose it is and which app asked, with the owner's own mark.",
  group: "Small marks",
  entry: "kaeso",
  import: "ProviderBadge, ModelLabel, CapabilityIcons, SourceBadge",
  a11y: [
    "Beside its name a mark is decorative; pass it so, or the name is read twice.",
    "Alone it is a picture with the name as its text, and shows the name in a tooltip, to a finger with a tap. Where the name matters, write it.",
    "A model from another maker's platform is named after both: OpenAI model on Amazon Bedrock.",
    "Capabilities are read as one list; each icon says its name to the pointer.",
  ],
  instead: [
    { when: "A person, an organization or a project", use: "avatar" },
    { when: "Kaeso itself", use: "logo" },
    { when: "Choosing a model", use: "model-picker" },
    { when: "Choosing a provider", use: "provider-picker" },
  ],
};
export const examples = [
  {
    id: "ranking",
    title: "Models by requests",
    fn: "Ranking",
    description: "An id that only repeats the name is left out and shows under the pointer. One that says more, such as the platform or the region, stays.",
  },
  {
    id: "catalogue",
    title: "A project's models",
    fn: "Catalogue",
    description: "Here people look up the id their app has to send, so every id stays, and each capability has a column.",
  },
];
export const kinds = [
  { name: "Provider", says: "with its name", fn: "Provider" },
  { name: "Mark alone", says: "where the row is about something else; its name is the tooltip", fn: "Alone" },
  { name: "Model", says: "with its maker's mark", fn: "Model" },
  { name: "Model with its id", says: "where the id says more than the name", fn: "WithId", wide: true },
  { name: "Two lines", says: "in a row tall enough for them", fn: "Stacked" },
  { name: "App", says: "for what sent the request", fn: "App" },
  { name: "Capabilities", says: "after a model's name, or in a column", fn: "Capabilities" },
  { name: "Large", says: "in a list of providers", fn: "Large" },
];
export const conditions = [
  { name: "No mark of its own", fn: "NoMark" },
  { name: "A model without a name", fn: "NoName" },
  { name: "Too long for its place", fn: "TooLong" },
];

const RANKING = [
  { provider: "anthropic", model: "claude-haiku-5-5", name: "Claude Haiku 5.5", requests: 31425 },
  { provider: "openai", model: "text-embedding-3-small", requests: 13101 },
  { provider: "amazon-bedrock", model: "global.anthropic.claude-sonnet-5-6", name: "Claude Sonnet 5.6 (Global)", requests: 7911 },
  { provider: "openai", model: "gpt-5.4-mini", name: "GPT-5.4 mini", requests: 4672 },
];

export function Ranking() {
  return (
    <div className="w-full">
      <RankList
        aria-label="Models by requests"
        items={RANKING.map((m) => ({
          id: m.model,
          label: <ModelLabel provider={m.provider} providerName={providerNames[m.provider]} model={m.model} name={m.name} />,
          share: m.requests,
          value: m.requests.toLocaleString("en-US"),
        }))}
      />
    </div>
  );
}
export function Catalogue() {
  return (
    <div className="w-full">
      <List
        aria-label="Models"
        groups={["anthropic", "openai"].map((id) => ({
          id,
          title: providerNames[id],
          glyph: <ProviderBadge provider={id} size="sm" decorative />,
          items: models
            .filter((m) => m.provider === id)
            .map((m) => ({
              id: m.id,
              textValue: m.model,
              title: <ModelLabel provider={id} model={m.model} name={m.name} mark={false} keepId />,
              meta: <CapabilityIcons aligned capabilities={m.capabilities} />,
            })),
        }))}
      />
    </div>
  );
}
export function Provider() {
  return <ProviderBadge provider="anthropic" name="Anthropic" withName />;
}
export function Alone() {
  return <ProviderBadge provider="openai" name="OpenAI" />;
}
export function Model() {
  return <ModelLabel provider="anthropic" providerName="Anthropic" model="claude-haiku-5-5" name="Claude Haiku 5.5" />;
}
export function WithId() {
  return <ModelLabel provider="amazon-bedrock" providerName="Amazon Bedrock" model="openai.gpt-6.2-sol" name="GPT-6.2 Sol" />;
}
export function Stacked() {
  return <ModelLabel provider="amazon-bedrock" providerName="Amazon Bedrock" model="openai.gpt-6.2-sol" name="GPT-6.2 Sol" stacked />;
}
export function App() {
  return <SourceBadge kind="claude_code" withName />;
}
export function Capabilities() {
  return <CapabilityIcons capabilities={["tools", "reasoning", "structuredOutput", "vision", "pdf"]} />;
}
export function Large() {
  return (
    <div className="flex items-center gap-12">
      <ProviderBadge provider="openai" name="OpenAI" size="xl" />
      <ProviderBadge provider="mistral" name="Mistral" size="xl" />
      <ProviderBadge provider="groq" name="Groq" size="xl" />
    </div>
  );
}
export function NoMark() {
  return <ProviderBadge provider="custom:harbor" name="Harbor models" withName />;
}
export function NoName() {
  return <ModelLabel provider="openai" providerName="OpenAI" model="text-embedding-3-small" />;
}
export function TooLong() {
  return (
    <div className="flex w-200">
      <ModelLabel
        provider="amazon-bedrock"
        providerName="Amazon Bedrock"
        model="global.openai.gpt-daybreak-blue-6-luna"
        name="Daybreak Blue: GPT-6 Luna (Global)"
      />
    </div>
  );
}

function Prices() {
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

const SIZES = ["sm", "md", "lg", "xl", "page"] as const;
const OTHER_NAMES: Record<string, string> = { ollama: "Ollama", "novita-ai": "Novita AI", cerebras: "Cerebras" };
const MARKS = ["cartesia", "groq", "ollama", "siliconflow", "cerebras", "amazon-bedrock", "novita-ai"];

export function States() {
  return (
    <>
      <StateMatrix
        title="Owners' marks, Kaeso's icon for Amazon Bedrock and the provider icon, at every size"
        columns={["sm · 16", "md · 20", "lg · 28", "xl · 40", "page"]}
      >
        {MARKS.map((id) => {
          const name = providerNames[id] ?? OTHER_NAMES[id] ?? id;
          return (
            <StateRow key={id} label={name}>
              {SIZES.map((size) => (
                <StateCell key={size} id={`${id}-${size}`}>
                  <ProviderBadge provider={id} name={name} size={size} />
                </StateCell>
              ))}
            </StateRow>
          );
        })}
      </StateMatrix>
      <StateSection title="A mark whose owner asks for room of its own: the page size gives it">
        <ProviderBadge provider="docker-model-runner" name="Docker Model Runner" size="page" withName />
      </StateSection>
      <StateSection title="Beside figures in a table">
        <Prices />
      </StateSection>
      <StateSection title="Every kind of source">
        <div className="grid grid-cols-2 gap-12">
          {Object.keys(SOURCE_NAMES).map((kind) => (
            <SourceBadge key={kind} kind={kind} withName />
          ))}
        </div>
      </StateSection>
      <StateSection title="Models: names, ids and capabilities">
        <div className="flex flex-col gap-12">
          {models.map((m) => (
            <ModelLabel key={m.id} provider={m.provider} providerName={providerNames[m.provider]} model={m.model} name={m.name} capabilities={m.capabilities} />
          ))}
          <WithId />
          <Stacked />
          <NoName />
          <TooLong />
        </div>
      </StateSection>
    </>
  );
}
