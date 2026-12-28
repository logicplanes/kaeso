import { useMemo, type ReactNode } from "react";
import { Badge, Collapsible, JsonView, ParameterList, Section, Text, type Parameter } from "@logicplanes/kaeso-ui";
import { t } from "~/i18n";
import type { ToolFacts } from "./tool-facts";
import { paramsOf, takesNothing, type Param } from "./tool-params";
import { claimsOf } from "./tool-text";
import { valueWithUnseen, withUnseen } from "./unseen";

function ToolInput({ tool }: { tool: ToolFacts }) {
  const schema = useMemo(() => valueWithUnseen(tool.input_schema), [tool.input_schema]);
  const params = useMemo(() => paramsOf(schema, withUnseen(tool.description ?? "")).map(toItem), [schema, tool.description]);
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
        {!nothing && (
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
export function ToolDefinition({ tool, children }: { tool: ToolFacts; children?: ReactNode }) {
  return (
    <>
      <ToolInput tool={tool} />
      <ToolClaims annotations={tool.annotations} />
      {children}
      {tool.description?.trim() && <ToolDescription description={tool.description.trim()} />}
    </>
  );
}
