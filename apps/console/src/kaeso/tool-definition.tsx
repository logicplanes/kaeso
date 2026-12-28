import { useMemo, type ReactNode } from "react";
import { Badge, Collapsible, JsonView, ParameterList, Section, Text, type Parameter } from "@logicplanes/kaeso-ui";
import { t } from "~/i18n";
import type { ToolFacts } from "./tool-facts";
import { isBare, readParams, takesNothing, type Param } from "./tool-params";
import { claimsOf, firstSentence } from "./tool-text";
import { valueWithUnseen, withUnseen } from "./unseen";

function ToolInput({ tool }: { tool: ToolFacts }) {
  const schema = useMemo(() => valueWithUnseen(tool.input_schema), [tool.input_schema]);
  const { params, whole } = useMemo(() => {
    const read = readParams(schema, withUnseen(tool.description ?? ""));
    return { params: read.params.map(toItem), whole: read.whole };
  }, [schema, tool.description]);
  const nothing = takesNothing(schema);
  return (
    <Section title={t("project.tools.takes", "What it takes")} spacing="none">
      <div className="flex flex-col gap-12">
        {params.length > 0 ? (
          <ParameterList aria-label={t("project.tools.takes", "What it takes")} items={params} />
        ) : (
          <Text variant="small" tone="secondary">
            {nothing
              ? t("project.tools.takesNothing", "Nothing: it is called without any values.")
              : t("project.tools.takesOther", "Its schema can't be shown as a list; the JSON has all of it.")}
          </Text>
        )}
        {params.length > 0 && !whole && (
          <Text variant="small" tone="secondary">
            {t("project.tools.takesMore", "This schema is too large to list all of it: fields inside objects may be missing here. The JSON has them.")}
          </Text>
        )}
        {!isBare(schema) && (
          <Collapsible title={t("project.tools.inputSchema", "Input schema")} hint="JSON" keepMounted={false}>
            <JsonView value={schema} defaultDepth={3} />
          </Collapsible>
        )}
      </div>
    </Section>
  );
}

const toItem = (p: Param): Parameter => ({
  name: p.name,
  type: p.type,
  required: p.required,
  fallback: p.fallback,
  description: p.means,
  values: p.values,
  fields: p.fields.map(toItem),
});

function ToolOutput({ schema }: { schema: unknown }) {
  const shown = useMemo(() => valueWithUnseen(schema), [schema]);
  return (
    <Section title={t("project.tools.gives", "What it gives back")} spacing="none">
      <Collapsible title={t("project.tools.outputSchema", "Output schema")} hint="JSON" keepMounted={false}>
        <JsonView value={shown} defaultDepth={3} />
      </Collapsible>
    </Section>
  );
}

function ToolClaims({ annotations }: { annotations: unknown }) {
  return (
    <Section
      title={t("project.tools.claims", "What the server claims")}
      description={t("project.tools.claimsHint", "Its own words about the tool, not something Kaeso checks.")}
      spacing="none"
    >
      <ul className="flex flex-col gap-12">
        {claimsOf(annotations).map((c) => (
          <li key={c.id} className="flex flex-col items-start gap-2">
            {c.warns ? <Badge tone="warning">{c.label}</Badge> : <Text weight="medium">{c.label}</Text>}
            <Text variant="small" tone="secondary">
              {c.means}
            </Text>
          </li>
        ))}
      </ul>
    </Section>
  );
}

function ToolDescription({ description }: { description: string }) {
  return (
    <Section title={t("project.tools.wholeDescription", "Whole description")} spacing="none">
      <Text as="div" variant="small" className="whitespace-pre-wrap wrap-anywhere">
        <bdi>{withUnseen(description)}</bdi>
      </Text>
    </Section>
  );
}

/** Everything a tool's definition says, the same wherever a tool is opened; `children` stand between what it claims and its description. */
export function ToolDefinition({ tool, output, children }: { tool: ToolFacts; output?: unknown; children?: ReactNode }) {
  return (
    <>
      <ToolInput tool={tool} />
      {output != null && <ToolOutput schema={output} />}
      <ToolClaims annotations={tool.annotations} />
      {children}
      {tool.description?.trim() && withUnseen(tool.description).trim() !== firstSentence(tool.description) && (
        <ToolDescription description={tool.description.trim()} />
      )}
    </>
  );
}
