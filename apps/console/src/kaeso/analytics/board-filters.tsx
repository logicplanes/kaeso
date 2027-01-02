import type { ReactNode } from "react";
import { useQuery } from "@tanstack/react-query";
import type { FilterChipChoice } from "@logicplanes/kaeso-ui";
import { usageSplitQuery, type CountedBy, type SplitBy } from "~/api/queries/usage-split";
import { FilterToolbar, type FilterDef } from "~/features/project/logs/toolbar";
import { t } from "~/i18n";
import type { Only } from "./address";
import type { Named } from "./names";
import { splitName } from "./words";

// Every one can be chosen, as far as the gateway lists them; the menu has a search.
const CHOICES = 500;

type NameOf = (by: SplitBy, id: string, given?: string | null) => Named;

/** The groups of the period, largest first, once the chip that offers them is there. */
function Choices({
  org,
  project,
  from,
  to,
  by,
  nameOf,
  children,
}: {
  org: string;
  project: string | undefined;
  from: string;
  to: string;
  by: SplitBy;
  nameOf: NameOf;
  children: (values: FilterChipChoice[], loading: boolean) => ReactNode;
}) {
  const groups = useQuery(usageSplitQuery(org, project, { from, to, step: "month", by, top: CHOICES, top_by: "requests" }));
  return children(
    (groups.data?.groups ?? []).flatMap((g) => (g.key ? [{ value: g.key, label: nameOf(by, g.key, g.name).label }] : [])),
    groups.isPending,
  );
}

/** What narrows a board beside its measure and its period: any of its splits, each to one of its groups. */
export function BoardFilters({
  org,
  project,
  from,
  to,
  by,
  only,
  nameOf,
  onChange,
  children,
}: {
  org: string;
  project: string | undefined;
  from: string;
  to: string;
  by: readonly CountedBy[];
  only: Only;
  nameOf: NameOf;
  onChange: (by: CountedBy, value: string | undefined) => void;
  children: ReactNode;
}) {
  const filters: FilterDef[] = by.map((x) => ({
    id: x,
    label: splitName(x),
    value: only[x],
    valueLabel: (v) => nameOf(x, v).label,
    withValues: (chip) => (
      <Choices org={org} project={project} from={from} to={to} by={x} nameOf={nameOf}>
        {chip}
      </Choices>
    ),
  }));
  return (
    <FilterToolbar
      size="inset"
      // Under the sentence the head sets the distances; beside it the bar's own padding does.
      className="-my-16 abreast:my-0"
      aria-label={t("kaeso.analytics.filters", "Filter usage")}
      filters={filters}
      compact
      onChange={(id, v) => onChange(id as CountedBy, v)}
    >
      {children}
    </FilterToolbar>
  );
}
