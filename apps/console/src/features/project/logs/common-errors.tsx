import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Button, Collapsible, List, Skeleton, Text, type ListItemData } from "@logicplanes/kaeso-ui";
import { formatNumber } from "@logicplanes/kaeso-ui/format";
import type { ErrorGroupView } from "~/api/generated/types";
import { logErrorsQuery, type LogFilters } from "~/api/queries/logs";
import { errorKindLabel } from "~/format/labels";
import { t } from "~/i18n";

const MAX_MESSAGE = 200;

/**
 * The part of a message that names the failure, before its first number or id, so it finds
 * the same failure with other numbers: "Rate limit reached; retry after 12 s" → "Rate limit
 * reached; retry after". Nothing when the message starts with one.
 */
export function messagePrefix(message: string): string | undefined {
  const cut = message.search(/req_|[0-9]/);
  const head = (cut < 0 ? message : message.slice(0, cut)).replace(/[\s([{:;,.-]+$/, "").trim();
  return head ? head.slice(0, MAX_MESSAGE) : undefined;
}

/** The filters a row of the most common errors sets, to list the requests it counts; none it leaves unset. */
export function filtersOf(g: ErrorGroupView): { error: string | undefined; status: number; provider: string | undefined; error_message: string | undefined } {
  return {
    error: g.error_kind || undefined,
    status: g.status,
    provider: g.provider || undefined,
    error_message: messagePrefix(g.example),
  };
}

// The most common errors keep the room of this many rows whatever the answer holds, so the table under them never moves
// when it lands; the rest are a click away.
const SHOWN = 3;
const ROOM: ListItemData[] = Array.from({ length: SHOWN }, (_, i) => ({ id: `room-${i}`, textValue: "", title: "\u00a0", subtitle: "\u00a0", meta: "\u00a0" }));
// While they load, rows of the same shape stand in for them.
const LOADING: ListItemData[] = Array.from({ length: SHOWN }, (_, i) => ({
  id: `loading-${i}`,
  textValue: "",
  title: <Skeleton shape="line" className="w-240 max-w-full" />,
  subtitle: <Skeleton shape="line" className="w-160 max-w-full" />,
  meta: <Skeleton shape="word" className="w-64" />,
}));

export function CommonErrors({
  org,
  project,
  filters,
  providerName,
  onPick,
}: {
  org: string;
  project: string;
  filters: LogFilters;
  providerName: (id: string) => string;
  onPick: (g: ErrorGroupView) => void;
}) {
  const errors = useQuery(logErrorsQuery(org, project, filters));
  const [all, setAll] = useState(false);
  const groups = errors.data ?? [];
  const more = groups.length > SHOWN;
  // Open only while there's more to show: a filter that leaves three or fewer puts them back in their room.
  const open = all && more;
  const shown = open ? groups : groups.slice(0, SHOWN);
  const label = t("logs.commonErrors", "Most common errors");
  const list = (
    <List
      aria-label={label}
      loading={errors.isPending}
      items={
        errors.isPending
          ? LOADING
          : shown.map((g, i) => ({
              id: String(i),
              textValue: g.example || errorKindLabel(g.error_kind),
              title: <Text truncate>{g.example || errorKindLabel(g.error_kind)}</Text>,
              subtitle: [errorKindLabel(g.error_kind), String(g.status), ...(g.provider ? [providerName(g.provider)] : [])].join(" · "),
              meta: t("logs.commonErrorsCount", "{count, plural, one {# request} other {# requests}}", { count: g.count }),
            }))
      }
      {...(errors.isPending ? {} : { onOpen: (item: ListItemData) => onPick(groups[Number(item.id)] as ErrorGroupView) })}
    />
  );
  const note = errors.isError
    ? t("logs.commonErrorsFailed", "The most common errors couldn't load.")
    : errors.isSuccess && groups.length === 0
      ? t("logs.commonErrorsNone", "No failures to group.")
      : undefined;
  return (
    <Collapsible defaultOpen title={label} hint={t("logs.commonErrorsHint", "Choose one to list its requests")}>
      {open ? (
        list
      ) : (
        // An invisible list of as many rows, shaped like the real ones at this width, sizes the box; what shows sits over it.
        // The box is a formatting context of its own, so a list's top margin counts the same in both.
        <div className="relative flow-root">
          <div aria-hidden className="invisible">
            <List aria-label={label} items={ROOM} />
          </div>
          <div className="absolute inset-0">
            {note ? (
              <Text as="p" variant="small" tone="secondary">
                {note}
              </Text>
            ) : (
              list
            )}
          </div>
        </div>
      )}
      <div className={more ? "flex justify-end" : "invisible flex justify-end"} {...(more ? {} : { "aria-hidden": true })}>
        <Button size="sm" variant="ghost" onClick={() => setAll(!open)} {...(more ? {} : { tabIndex: -1 })}>
          {open ? t("logs.commonErrorsFewer", "Show the most common") : t("logs.commonErrorsAll", "Show all {count}", { count: formatNumber(groups.length) })}
        </Button>
      </div>
    </Collapsible>
  );
}
