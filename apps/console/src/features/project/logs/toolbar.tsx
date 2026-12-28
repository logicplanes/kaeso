import { Fragment, useCallback, useEffect, useEffectEvent, useRef, useState, type ReactNode, type Ref, type RefObject } from "react";
import { useQuery } from "@tanstack/react-query";
import {
  Button,
  DateRangePicker,
  Field,
  FilterChip,
  type FilterChipChoice,
  type FilterChipProps,
  Input,
  Menu,
  SearchMenu,
  type SearchMenuGroup,
  Select,
  SourceBadge,
  Text,
  Toolbar,
  type ToolbarProps,
  icons,
} from "@logicplanes/kaeso-ui";
import { type LogFilters, type LogRange, logsParams } from "~/api/queries/logs";
import { allKeysQuery } from "~/api/queries/keys";
import { modelTokensQuery } from "~/api/queries/model-tokens";
import { projectMembersQuery, serviceAccountsQuery } from "~/api/queries/members";
import { timelineQuery } from "~/api/queries/usage";
import { useProjectRights } from "~/auth/rights";
import { CLIENT_IDS, clientKind, clientLabel, clientUsage } from "~/format/clients";
import { dayKey } from "~/format/zone";
import { DAY_PRESETS, afterToday, pickedDay, pickerDate } from "~/format/picked-day";
import { t } from "~/i18n";
import { usePhone } from "~/shell/use-phone";
import { readStored, writeStored } from "~/storage";
import { holdsKey } from "~/format/key-secret";
import { keyLabel, useKeysById, usePartyName } from "../keys/party";
import { scrollParentOf } from "./live";

export const ranges = (): { value: LogRange; label: string }[] => [
  { value: "1h", label: t("logs.range.hour", "Last hour") },
  { value: "24h", label: t("logs.range.day", "Last 24 hours") },
  { value: "7d", label: t("logs.range.week", "Last 7 days") },
  { value: "30d", label: t("logs.range.month", "Last 30 days") },
];

/** What a phone's bar has room for beside the switch and two buttons. */
const shortRanges = (): { value: LogRange; label: string }[] => [
  { value: "1h", label: t("logs.range.shortHour", "1 hour") },
  { value: "24h", label: t("logs.range.shortDay", "24 hours") },
  { value: "7d", label: t("logs.range.shortWeek", "7 days") },
  { value: "30d", label: t("logs.range.shortMonth", "30 days") },
];

export interface RangeSearch {
  range?: LogRange | undefined;
  from?: string | undefined;
  to?: string | undefined;
  utc?: boolean | undefined;
}

export function RangeControls({ value, onChange }: { value: RangeSearch; onChange: (next: Required<RangeSearch>) => void }) {
  const phone = usePhone();
  return (
    <>
      <div className="shrink-0">
        <Select
          aria-label={t("logs.timeRange", "Time range")}
          size="sm"
          {...(phone ? { appearance: "header" as const } : { icon: icons.calendar })}
          value={value.from ? "custom" : (value.range ?? "24h")}
          onValueChange={(v) =>
            v === "custom"
              ? onChange({ from: dayKey(new Date()), to: dayKey(new Date()), range: undefined, utc: undefined })
              : onChange({ range: ranges().find((r) => r.value === v && v !== "24h")?.value, from: undefined, to: undefined, utc: undefined })
          }
          options={[...(phone ? shortRanges() : ranges()), { value: "custom", label: t("logs.range.custom", "Custom range") }]}
        />
      </div>
      {value.from && value.to && (
        <DateRangePicker
          aria-label={t("logs.days", "Days")}
          size="sm"
          className="shrink-0"
          value={{ from: pickerDate(value.from), to: pickerDate(value.to) }}
          onValueChange={(r) => r?.from && onChange({ from: pickedDay(r.from), to: pickedDay(r.to ?? r.from), range: undefined, utc: undefined })}
          presets={DAY_PRESETS}
          disabledDays={(d) => afterToday(d)}
        />
      )}
      {value.from && value.to && value.utc && (
        <Text variant="small" tone="secondary" className="shrink-0">
          {t("logs.utcDays", "Days in UTC")}
        </Text>
      )}
    </>
  );
}

export type ValuesChip = (values: FilterChipChoice[], loading: boolean) => ReactNode;

// A menu that opens by itself mustn't take the keys someone is typing elsewhere meanwhile.
const typesElsewhere = () => !!document.activeElement?.matches("input, textarea, [contenteditable=true]");

export interface FilterDef {
  id: string;
  label: string;
  /** What it narrows by, over its kind in a long list of filters. */
  group?: string;
  value: string | undefined;
  flag?: boolean;
  valueLabel?: (value: string) => ReactNode;
  values?: FilterChipChoice[];
  groups?: FilterChipProps["groups"];
  /** Builds the groups only while the chip is shown, for choices too costly to build on every render of the page. */
  withGroups?: (chip: (groups: FilterChipProps["groups"]) => ReactNode) => ReactNode;
  /** Loads the values once the chip is there, for lists nobody needs before. */
  withValues?: (chip: ValuesChip) => ReactNode;
  width?: FilterChipProps["width"];
  searchable?: boolean;
  /** How the value compares, such as “contains”; “is” when left out, "" where the label says it, such as “Slower than”. */
  operator?: string;
  /** Lets the typed text be the value, for a filter no list can hold. */
  freeText?: (text: string) => ReactNode;
}

/** The bar over a log: its controls, the button that adds a filter, and the filters set on a line of their own. */
export function FilterToolbar({
  filters,
  onChange,
  compact,
  children,
  ...bar
}: Omit<ToolbarProps, "filters" | "onChange"> & {
  filters: FilterDef[];
  onChange: (id: string, value: string | undefined) => void;
  compact: boolean;
}) {
  const [adding, setAdding] = useState<string | null>(null);
  const [added, setAdded] = useState<string[]>([]);
  const button = useRef<HTMLButtonElement>(null);
  const wasAdding = useRef(adding);
  const [removed, setRemoved] = useState<string | null>(null);
  const present = filters.filter((f) => f.value !== undefined || adding === f.id);
  const gone = present.some((f) => f.id === removed) ? null : removed;
  const refocus = () => {
    if (document.activeElement === document.body) button.current?.focus({ preventScroll: true });
  };
  // Chosen or given up, a filter's list goes with its chip, or with the one drawn until the address has the value.
  useEffect(() => {
    if (wasAdding.current && !adding) refocus();
    wasAdding.current = adding;
  }, [adding]);
  // The last chip taken away leaves none beside it to go on with.
  useEffect(() => {
    if (gone) refocus();
  }, [gone]);
  const active = [...present.filter((f) => !added.includes(f.id)), ...added.flatMap((id) => present.filter((f) => f.id === id))];
  const rest = filters.filter((f) => !active.includes(f));
  const add = (f: FilterDef) => {
    setAdded((a) => [...a.filter((x) => x !== f.id), f.id]);
    if (f.flag) onChange(f.id, "true");
    else setAdding(f.id);
  };
  const chips = active.map((f) => {
    const id = f.id;
    const onRemove = () => {
      setRemoved(id);
      setAdding(null);
      onChange(id, undefined);
    };
    if (f.flag) return <FilterChip key={id} property={f.label} onRemove={onRemove} />;
    const picked = { current: false };
    const chip = (groups = f.groups, values = f.values, loading = false) => (
      <FilterChip
        key={id}
        property={f.label}
        operator={f.operator ?? t("logs.filter.is", "is")}
        value={f.value && (f.valueLabel?.(f.value) ?? values?.find((c) => c.value === f.value)?.label ?? f.value)}
        loading={loading}
        {...(groups ? { groups, width: f.width } : { values, searchable: !!f.searchable, width: f.width })}
        {...(f.freeText ? { freeText: f.freeText } : {})}
        selected={f.value ? [f.value] : []}
        defaultValuesOpen={adding === id && !typesElsewhere()}
        onValuesOpenChange={(open) => {
          if (!open && !picked.current && adding === id) setAdding(null);
        }}
        onSelectedChange={(v) => {
          picked.current = true;
          setAdding(null);
          onChange(id, v[0]);
        }}
        onRemove={onRemove}
      />
    );
    if (f.withValues) return <Fragment key={id}>{f.withValues((values, loading) => chip(undefined, values, loading))}</Fragment>;
    return f.withGroups ? <Fragment key={id}>{f.withGroups(chip)}</Fragment> : chip();
  });
  return (
    <Toolbar {...bar} {...(chips.length > 0 ? { filters: chips } : {})}>
      {children}
      <AddFilter ref={button} filters={rest} set={active.length} many={filters.length > FEW} compact={compact} onAdd={add} />
    </Toolbar>
  );
}

/** Up to so many filters are seen at a glance; more are searched. */
const FEW = 10;

function AddFilter({
  ref,
  filters,
  set,
  many,
  compact,
  onAdd,
}: {
  ref: Ref<HTMLButtonElement>;
  filters: FilterDef[];
  set: number;
  many: boolean;
  compact: boolean;
  onAdd: (f: FilterDef) => void;
}) {
  const label = t("logs.addFilter", "Add filter");
  const button = !compact ? (
    <Button ref={ref} variant="ghost" size="sm" leadingIcon={icons.add}>
      {label}
    </Button>
  ) : set ? (
    <Button ref={ref} variant="ghost" leadingIcon={icons.filter} size="sm" aria-label={t("logs.addFilterSet", "Add filter, {count} set", { count: set })}>
      {String(set)}
    </Button>
  ) : (
    <Button ref={ref} variant="ghost" icon={icons.filter} size="sm" aria-label={label} />
  );
  if (!many)
    return (
      <Menu>
        <Menu.Trigger>{button}</Menu.Trigger>
        <Menu.Content title={label}>
          {filters.map((f) => (
            <Menu.Item key={f.id} onClick={() => onAdd(f)}>
              {f.label}
            </Menu.Item>
          ))}
        </Menu.Content>
      </Menu>
    );
  const groups = new Map<string, SearchMenuGroup>();
  for (const { id, label: name, group = "" } of filters) {
    const into = groups.get(group) ?? { id: group, ...(group ? { label: group } : {}), items: [] };
    into.items.push({ value: id, label: name });
    groups.set(group, into);
  }
  return (
    <SearchMenu
      trigger={button}
      title={label}
      placeholder={t("logs.findFilter", "Find a filter")}
      emptyText={t("logs.noSuchFilter", "No filter by that name")}
      groups={[...groups.values()]}
      onSelect={(id) => {
        const picked = filters.find((f) => f.id === id);
        if (picked) onAdd(picked);
      }}
    />
  );
}

type Density = "default" | "compact";
const DENSITY_KEY = "kaeso:logs-density";

/** How close the rows of requests and tool calls stand, remembered as the columns are. */
export function useDensity(): [Density, (next: Density) => void] {
  const [density, setDensity] = useState<Density>(() => (readStored(DENSITY_KEY) === "compact" ? "compact" : "default"));
  return [
    density,
    (next) => {
      setDensity(next);
      writeStored(DENSITY_KEY, next);
    },
  ];
}

export const densityRow = (density: Density, onChange: (density: Density) => void) => ({
  label: t("logs.density", "Density"),
  value: density,
  onChange: (v: string) => onChange(v as Density),
  options: [
    { value: "default", label: t("logs.density.comfortable", "Comfortable") },
    { value: "compact", label: t("logs.density.compact", "Compact") },
  ],
});

export function LiveButton({ live, onChange }: { live: boolean; onChange: (live: boolean) => void }) {
  return (
    <Button size="sm" variant={live ? "primary" : "secondary"} leadingIcon={icons.refresh} aria-pressed={live} onClick={() => onChange(!live)}>
      {t("logs.live", "Live")}
    </Button>
  );
}

export function IdSearch({ label, placeholder, onOpen }: { label: string; placeholder: string; onOpen: (id: string) => void }) {
  const [value, setValue] = useState("");
  // It goes into the address, which ends in logs.
  const key = holdsKey(value);
  return (
    <div className="hidden w-160 md:block xl:w-200">
      {/* The field stands around it from the start: put there with the error, it would take the focus from who types. */}
      <Field error={key ? t("logs.keyNotId", "That's a key, not an id") : undefined}>
        <Input
          type="search"
          size="sm"
          aria-label={label}
          placeholder={placeholder}
          value={value}
          onChange={(e) => setValue(e.target.value)}
          onClear={() => setValue("")}
          onKeyDown={(e) => {
            const id = value.trim();
            if (e.key !== "Enter" || !id) return;
            e.preventDefault();
            if (!key) onOpen(id);
          }}
        />
      </Field>
    </div>
  );
}

interface ChoicesProps {
  org: string;
  project: string;
  chip: ValuesChip;
}

// Drawn anew once the values are in, so the menu of a filter just added opens with them.
const loaded = (chip: ValuesChip, values: FilterChipChoice[], loading: boolean) => (
  <Fragment key={loading ? "loading" : "in"}>{chip(loading ? [] : values, loading)}</Fragment>
);

function KeyChoices({ org, project, chip }: ChoicesProps) {
  const rights = useProjectRights(org, project);
  const keys = useQuery({ ...allKeysQuery(org, project, { include_archived: true }), enabled: rights.has("keys.all.view") });
  const modelTokens = useQuery({ ...modelTokensQuery(org, project), enabled: rights.has("keys.all.view") });
  return loaded(
    chip,
    [
      ...(keys.data ?? []).map((k) => ({ value: k.id, label: keyLabel(k) })),
      ...(modelTokens.data?.items ?? []).map((token) => ({ value: token.id, label: token.name })),
    ],
    keys.isLoading || modelTokens.isLoading,
  );
}

/**
 * The clients the period's requests came from, busiest first, then every other one Kaeso names. Someone who may not read
 * the usage, or whose period it doesn't reach, gets one list.
 */
export function ClientChoices({ org, project, period, chip }: ChoicesProps & { period: LogFilters }) {
  const [asked] = useState(Date.now);
  const { from, to } = logsParams(period, asked);
  const usage = useQuery({
    ...timelineQuery(org, project, from, to ?? new Date(asked).toISOString(), "hour", { group_by: "client" }),
    select: clientUsage,
    meta: { quiet: true },
  });
  const seen = [...(usage.data ?? [])].filter((r) => r.key).sort((a, b) => b.requests - a.requests);
  const rest = CLIENT_IDS.filter((id) => !seen.some((r) => r.key === id));
  const choice = (id: string, group?: string): FilterChipChoice => ({
    value: id,
    label: clientLabel(id),
    leading: <SourceBadge kind={clientKind(id)} size="sm" decorative />,
    ...(group ? { group } : {}),
  });
  return loaded(
    chip,
    seen.length > 0
      ? [
          ...seen.map((r) => choice(r.key, t("logs.filter.clientsSeen", "In this period"))),
          ...rest.map((id) => choice(id, t("logs.filter.clientsRest", "Not in this period"))),
        ]
      : rest.map((id) => choice(id)),
    usage.isLoading,
  );
}

function MemberChoices({ org, project, chip }: ChoicesProps) {
  const rights = useProjectRights(org, project);
  const members = useQuery({ ...projectMembersQuery(org, project), enabled: rights.has("project.members.view") });
  const accounts = useQuery({ ...serviceAccountsQuery(org, project, true), enabled: rights.has("service_accounts.view") });
  return loaded(
    chip,
    [
      ...(members.data ?? []).map((m) => ({ value: `user:${m.user.id}`, label: m.user.name })),
      ...(accounts.data ?? []).map((a) => ({ value: `sa:${a.id}`, label: accountLabel(a.name) })),
    ],
    members.isLoading || accounts.isLoading,
  );
}

const accountLabel = (name: string) => t("logs.filter.serviceAccount", "{name} (service account)", { name });

export function usePartyFilters(org: string, project: string) {
  const rights = useProjectRights(org, project);
  const { find } = useKeysById(org, project);
  const modelTokens = useQuery({ ...modelTokensQuery(org, project), enabled: rights.has("keys.all.view") });
  const partyName = usePartyName(org, project);
  // The tables' columns name keys with this, so it changes only with the keys: a new function draws every row again.
  const keyName = useCallback(
    (id: string) => {
      const token = modelTokens.data?.items.find((x) => x.id === id);
      if (token) return token.name;
      if (modelTokens.isLoading) return "…";
      const key = find(id);
      return key ? keyLabel(key) : key === undefined ? "…" : id;
    },
    [find, modelTokens.data, modelTokens.isLoading],
  );
  const memberName = (value: string): string => {
    const [kind, id = ""] = value.split(":");
    return kind === "sa" ? accountLabel(partyName({ kind: "service_account", id })) : partyName({ kind: "user", id });
  };
  const choices = (Choices: typeof KeyChoices): NonNullable<FilterDef["withValues"]> =>
    function LoadedChoices(chip) {
      return <Choices org={org} project={project} chip={chip} />;
    };
  return { keyName, memberName, keyChoices: choices(KeyChoices), memberChoices: choices(MemberChoices) };
}

export function useLoadMoreNearEnd(
  scroller: RefObject<HTMLElement | null>,
  {
    hasNextPage,
    isFetchingNextPage,
    isFetchNextPageError,
    fetchNextPage,
  }: { hasNextPage: boolean; isFetchingNextPage: boolean; isFetchNextPageError: boolean; fetchNextPage: () => unknown },
) {
  const loadMore = useEffectEvent(() => hasNextPage && !isFetchingNextPage && !isFetchNextPageError && void fetchNextPage());
  useEffect(() => {
    const more = scroller.current?.querySelector("nav");
    if (!more || !hasNextPage || isFetchingNextPage || isFetchNextPageError) return;
    // Tab scrolls Load more into view; loading then would push the focused button away before it's pressed.
    let near = false;
    const load = (focused: EventTarget | null) => near && !(focused instanceof Node && more.contains(focused)) && loadMore();
    const seen = new IntersectionObserver(
      (entries) => {
        near = entries.some((e) => e.isIntersecting);
        load(document.activeElement);
      },
      { root: scrollParentOf(scroller.current), rootMargin: "800px 0px" },
    );
    const left = (e: FocusEvent) => load(e.relatedTarget);
    seen.observe(more);
    more.addEventListener("focusout", left);
    return () => {
      seen.disconnect();
      more.removeEventListener("focusout", left);
    };
  }, [scroller, hasNextPage, isFetchingNextPage, isFetchNextPageError]);
}

export function useRowStepping(rows: readonly { id: string }[], open: string | undefined, onOpen: (id: string) => void) {
  const step = useEffectEvent((e: KeyboardEvent) => {
    if (e.metaKey || e.ctrlKey || e.altKey || (e.target as HTMLElement).closest("input, textarea, [contenteditable], [role=combobox]")) return;
    if (e.key !== "j" && e.key !== "k") return;
    const i = rows.findIndex((r) => r.id === open);
    const next = rows[e.key === "j" ? i + 1 : i - 1];
    if (next) {
      e.preventDefault();
      onOpen(next.id);
    }
  });
  useEffect(() => {
    if (!open) return;
    window.addEventListener("keydown", step);
    return () => window.removeEventListener("keydown", step);
  }, [open]);
}
