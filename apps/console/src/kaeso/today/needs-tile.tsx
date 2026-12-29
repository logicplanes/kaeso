import { Icon, icons } from "@logicplanes/kaeso-ui";
import { formatNumber } from "@logicplanes/kaeso-ui/format";
import type { Overview, OverviewNeed, OverviewNeedKind } from "~/api/generated/types";
import { t } from "~/i18n";
import { RouterLink } from "~/shell/router-link";
import { needSaid, needsTitle, type NeedNames } from "./need-words";

// More than the three most urgent would be a list to work through, not a glance.
const SHOWN = 3;

export interface NeedsTileProps {
  overview: Overview;
  names: NeedNames;
  /** Whether there are provider keys the person may see, so that one can say they work. */
  hasKeys: boolean;
  /** Whether what is budgeted lasts the month; nothing without a budget. */
  budgetLasts: boolean | undefined;
}

/** What tells one from every other of its kind, also after a refresh. */
const idOf = (need: OverviewNeed): string =>
  [
    need.kind,
    ...Object.entries(need).flatMap(([k, v]) => (k.endsWith("_id") && v ? [String(v)] : [])),
    ...(need.kind === "failures" ? [need.projects[0], need.since] : []),
  ].join(" ");

/** What waits for somebody, the most urgent first, or what is in order where nothing does. */
export function NeedsTile({ overview: { needs, today }, names, hasKeys, budgetLasts }: NeedsTileProps) {
  const said = needs.data.slice(0, SHOWN).map((need) => ({ ...needSaid(need, names), id: idOf(need) }));
  const unsure = needs.missing.length > 0;
  // The gateway looks for all of these, so what it doesn't name is in order.
  const without = (kind: OverviewNeedKind) => !needs.data.some((x) => x.kind === kind) && !needs.missing.includes(kind);
  // Without a usual day to hold it against, one in ten is what the gateway itself calls failing.
  const few = !!today && today.so_far.errors * 10 < today.so_far.requests;
  const fine = [
    hasKeys && without("provider_key") && t("kaeso.today.fine.keys", "Every provider key works"),
    today &&
      today.so_far.requests > 0 &&
      without("failures") &&
      (!today.usual
        ? few &&
          t("kaeso.today.fine.failed", "{failed} of {count} requests failed", {
            failed: formatNumber(today.so_far.errors),
            count: formatNumber(today.so_far.requests),
          })
        : names.project
          ? t("kaeso.today.fine.failuresHere", "No more failures than usual")
          : t("kaeso.today.fine.failures", "No project fails more than usual")),
    budgetLasts && t("kaeso.today.fine.budget", "The budget lasts the month"),
  ].filter((x): x is string => !!x);
  const row = "flex min-h-64 flex-1 items-center border-line-subtle py-10 text-start";
  return (
    <section className="flex min-h-0 min-w-0 flex-col rounded-panel bg-fill-1 px-20 pt-18 pb-8" style={{ gridArea: "need" }}>
      <h2 className="text-metric text-pretty text-fg">
        {said.length === 0 && unsure ? t("kaeso.today.needs.unsure", "Not everything could be checked") : needsTitle(needs.total)}
      </h2>
      <ul className="mt-6 flex min-h-0 flex-1 flex-col">
        {said.map((x, i) => (
          <li key={x.id} className={i ? "flex max-h-112 flex-1 flex-col border-t border-line-subtle" : "flex max-h-112 flex-1 flex-col"}>
            <RouterLink href={x.href} className={`${row} w-full cursor-pointer gap-16 rounded-item focus-ring-inset`}>
              <span className="min-w-0 flex-1">
                <span className="block text-body font-medium text-pretty text-fg">{x.title}</span>
                <span className="block text-body text-pretty text-fg-secondary tabular">{x.detail}</span>
              </span>
              <Icon icon={icons.chevronRight} size="sm" className="shrink-0 text-fg-secondary" />
            </RouterLink>
          </li>
        ))}
        {said.length === 0 &&
          !unsure &&
          fine.map((x, i) => (
            <li key={x} className={`${row} max-h-112 gap-10 text-body text-pretty text-fg ${i ? "border-t" : ""}`}>
              <Icon icon={icons.check} size="sm" className="shrink-0 text-fg-secondary" />
              {x}
            </li>
          ))}
      </ul>
    </section>
  );
}
