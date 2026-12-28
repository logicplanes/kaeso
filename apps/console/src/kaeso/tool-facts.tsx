import { Fragment } from "react";
import { Avatar, Badge, CopyButton, Text, VisuallyHidden } from "@logicplanes/kaeso-ui";
import { formatNumber } from "@logicplanes/kaeso-ui/format";
import { t } from "~/i18n";
import { hint } from "./mcp-servers";
import { firstSentence, nameParts } from "./tool-text";
import { withUnseen } from "./unseen";

export interface ToolFacts {
  name: string;
  title?: string | null | undefined;
  description?: string | null | undefined;
  annotations?: unknown;
  input_schema?: unknown;
}

/** The mark of an MCP server: the letter of its name on grey, never a picture from its address. */
export const ServerMark = ({ name, size = 24 }: { name: string; size?: 20 | 24 | 32 | 40 }) => <Avatar kind="org" name={name} size={size} decorative />;

/** How often something was called in 7 days, for a column that says so. */
export function Calls({ count }: { count: number | null | undefined }) {
  const said = t("project.tools.callsIn7Days", "{count, plural, one {# call} other {# calls}} in 7 days", { count: count ?? 0 });
  const figure = formatNumber(count ?? 0);
  const at = said.indexOf(figure);
  return (
    <Text variant="small" tabular tone={count ? "default" : "tertiary"}>
      {at > 0 && <VisuallyHidden>{said.slice(0, at)}</VisuallyHidden>}
      {figure}
      <VisuallyHidden>{said.slice(at + figure.length)}</VisuallyHidden>
    </Text>
  );
}

/** The one hint a list shows: the server says that the tool can destroy something. */
export const isDestructive = (annotations: unknown): boolean => hint(annotations, "destructiveHint");

/** Yellow only where the tool can be called: that a tool could destroy something is a trait, that it may is worth a look. */
export function DestructiveBadge({ annotations, on = false }: { annotations: unknown; on?: boolean }) {
  if (!isDestructive(annotations)) return null;
  return <Badge tone={on ? "warning" : "neutral"}>{t("project.tools.hint.destructive", "Destructive")}</Badge>;
}

/** A tool's title in every list: what it does, in its server's own words, else its name. What is off steps back. */
export function ToolTitle({ does, name, off = false, phone = false }: { does: string | undefined; name: string; off?: boolean; phone?: boolean }) {
  return (
    <Text
      {...(phone && does ? { lines: 2 } : { truncate: true })}
      variant={phone ? "touch" : "body"}
      weight="regular"
      tone={off ? "secondary" : "default"}
      mono={!does}
    >
      <bdi>{does ?? name}</bdi>
    </Text>
  );
}

// A long name breaks between its words, not within one; the text, and what is copied from it, stays as it is.
const breakable = (name: string) =>
  name.split(/(?<=_)(?=[^_])/).map((part, i) => (
    <Fragment key={i}>
      {i > 0 && <wbr />}
      {part}
    </Fragment>
  ));

/** A tool's name for clients, its server's prefix quiet, as the title of its sheet. */
export function ToolName({ exposed, handle }: { exposed: string; handle: string }) {
  const { prefix, name } = nameParts(exposed, handle);
  return (
    <Text variant="title-sm" mono>
      {prefix && (
        <Text variant="title-sm" weight="regular" mono tone="secondary">
          {breakable(prefix)}
        </Text>
      )}
      {breakable(name)}
    </Text>
  );
}

export const CopyToolName = ({ exposed }: { exposed: string }) => <CopyButton value={exposed} label={t("project.tools.copyName", "Copy the tool's name")} />;

/** The line under a sheet's title: whose tool it is, and whether that server says it can destroy something. */
export function ToolServer({ name, annotations }: { name: string; annotations: unknown }) {
  return (
    <span className="flex min-w-0 items-center gap-8">
      <ServerMark name={name} size={20} />
      <Text variant="small" tone="secondary" className="min-w-0">
        {name}
      </Text>
      <span className="ms-4 flex shrink-0">
        <DestructiveBadge annotations={annotations} />
      </span>
    </span>
  );
}

/** What the server says the tool does, as the sheet's first words; nothing where its description has no sentence. */
export function ToolLead({ tool }: { tool: ToolFacts }) {
  const lead = firstSentence(tool.description) || withUnseen(tool.title ?? "").trim();
  if (!lead) return null;
  return (
    <Text as="p" variant="body-lg">
      <bdi>{lead}</bdi>
    </Text>
  );
}
