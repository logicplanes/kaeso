import { Fragment, useCallback, useEffect, useEffectEvent, useMemo, useState, type ReactNode, type RefObject } from "react";
import { useQuery } from "@tanstack/react-query";
import { Button, DateRangePicker, FilterChip, type FilterChipChoice, type FilterChipProps, Input, Menu, Select, Text, icons } from "@logicplanes/kaeso-ui";
import type { LogRange } from "~/api/queries/logs";
import { allKeysQuery } from "~/api/queries/keys";
import { modelTokensQuery } from "~/api/queries/model-tokens";
import { projectMembersQuery, serviceAccountsQuery } from "~/api/queries/members";
import { useProjectRights } from "~/auth/rights";
import { dayKey } from "~/format/zone";
import { pickedDay, pickerDate } from "~/format/picked-day";
import { t } from "~/i18n";
import { keyLabel } from "../keys/party";
import { scrollParentOf } from "./live";

export const ranges = (): { value: LogRange; label: string }[] => [
  { value: "1h", label: t("logs.range.hour", "Last hour") },
  { value: "24h", label: t("logs.range.day", "Last 24 hours") },
  { value: "7d", label: t("logs.range.week", "Last 7 days") },
  { value: "30d", label: t("logs.range.month", "Last 30 days") },
];

export interface RangeSearch {
  range?: LogRange | undefined;
  from?: string | undefined;
  to?: string | undefined;
  utc?: boolean | undefined;
}

export function RangeControls({ value, onChange }: { value: RangeSearch; onChange: (next: Required<RangeSearch>) => void }) {
  return (
    <>
      <div className="shrink-0">
        <Select
          aria-label={t("logs.timeRange", "Time range")}
          size="sm"
          icon={icons.calendar}
          value={value.from ? "custom" : (value.range ?? "24h")}
          onValueChange={(v) =>
            v === "custom"
              ? onChange({ from: dayKey(new Date()), to: dayKey(new Date()), range: undefined, utc: undefined })
              : onChange({ range: ranges().find((r) => r.value === v && v !== "24h")?.value, from: undefined, to: undefined, utc: undefined })
          }
          options={[...ranges(), { value: "custom", label: t("logs.range.custom", "Custom range") }]}
        />
      </div>
      {value.from && value.to && (
        <div className="w-240 shrink-0">
          <DateRangePicker
            aria-label={t("logs.days", "Days")}
            size="sm"
            value={{ from: pickerDate(value.from), to: pickerDate(value.to) }}
            onValueChange={(r) => r?.from && onChange({ from: pickedDay(r.from), to: pickedDay(r.to ?? r.from), range: undefined, utc: undefined })}
          />
        </div>
      )}
      {value.from && value.to && value.utc && (
        <Text variant="small" tone="secondary" className="shrink-0">
          {t("logs.utcDays", "Days in UTC")}
        </Text>
      )}
    </>
  );
}

export interface FilterDef {
  id: string;
  label: string;
  value: string | undefined;
  flag?: boolean;
  valueLabel?: (value: string) => ReactNode;
  values?: FilterChipChoice[];
  groups?: FilterChipProps["groups"];
  /** Builds the groups only while the chip is shown, for choices too costly to build on every render of the page. */
  withGroups?: (chip: (groups: FilterChipProps["groups"]) => ReactNode) => ReactNode;
  width?: FilterChipProps["width"];
  searchable?: boolean;
  /** How the value compares, such as “contains”; “is” when left out. */
  operator?: string;
  /** Lets the typed text be the value, for a filter no list can hold. */
  freeText?: (text: string) => ReactNode;
}

export function FilterBar({
  filters,
  onChange,
  compact,
}: {
  filters: FilterDef[];
  onChange: (id: string, value: string | undefined) => void;
  compact: boolean;
}) {
  const [adding, setAdding] = useState<string | null>(null);
  const [added, setAdded] = useState<string[]>([]);
  const present = filters.filter((f) => f.value !== undefined || adding === f.id);
  const active = [...present.filter((f) => !added.includes(f.id)), ...added.flatMap((id) => present.filter((f) => f.id === id))];
  const add = (f: FilterDef) => {
    setAdded((a) => [...a.filter((x) => x !== f.id), f.id]);
    if (f.flag) onChange(f.id, "true");
    else setAdding(f.id);
  };
  return (
    <>
      {active.map((f) => {
        const id = f.id;
        if (f.flag)
          return (
            <FilterChip
              key={id}
              property={f.label}
              operator={t("logs.filter.is", "is")}
              value={t("logs.filter.yes", "yes")}
              onRemove={() => onChange(id, undefined)}
            />
          );
        const picked = { current: false };
        const chip = (groups = f.groups) => (
          <FilterChip
            key={id}
            property={f.label}
            operator={f.operator ?? t("logs.filter.is", "is")}
            value={f.value ? (f.valueLabel?.(f.value) ?? f.values?.find((c) => c.value === f.value)?.label ?? f.value) : t("logs.filter.any", "any")}
            {...(groups ? { groups, width: f.width } : { values: f.values, searchable: !!f.searchable, width: f.width })}
            {...(f.freeText ? { freeText: f.freeText } : {})}
            selected={f.value ? [f.value] : []}
            defaultValuesOpen={adding === id}
            onValuesOpenChange={(open) => {
              if (!open && !picked.current && adding === id) setAdding(null);
            }}
            onSelectedChange={(v) => {
              picked.current = true;
              setAdding(null);
              onChange(id, v[0]);
            }}
            onRemove={() => {
              setAdding(null);
              onChange(id, undefined);
            }}
          />
        );
        return f.withGroups ? <Fragment key={id}>{f.withGroups(chip)}</Fragment> : chip();
      })}
      <Menu>
        <Menu.Trigger>
          {compact ? (
            <Button variant="ghost" icon={icons.add} size="sm" aria-label={t("logs.addFilter", "Add filter")} />
          ) : (
            <Button variant="ghost" size="sm" leadingIcon={icons.add}>
              {t("logs.addFilter", "Add filter")}
            </Button>
          )}
        </Menu.Trigger>
        <Menu.Content>
          {filters
            .filter((f) => !active.includes(f))
            .map((f) => (
              <Menu.Item key={f.id} onClick={() => add(f)}>
                {f.label}
              </Menu.Item>
            ))}
        </Menu.Content>
      </Menu>
    </>
  );
}

export type Density = "default" | "compact";

export const densityRow = (density: Density, onChange: (density: Density) => void) => ({
  label: t("logs.density", "Density"),
  icon: icons.displayOptions,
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
  return (
    <div className="hidden w-200 md:block lg:w-160 xl:w-200">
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
          onOpen(id);
        }}
      />
    </div>
  );
}

export function usePartyFilters(org: string, project: string) {
  const rights = useProjectRights(org, project);
  const keys = useQuery({ ...allKeysQuery(org, project, { include_archived: true }), enabled: rights.has("keys.all.view") });
  const modelTokens = useQuery({ ...modelTokensQuery(org, project), enabled: rights.has("keys.all.view") });
  const members = useQuery({ ...projectMembersQuery(org, project), enabled: rights.has("project.members.view") });
  const accounts = useQuery({ ...serviceAccountsQuery(org, project, true), enabled: rights.has("service_accounts.view") });
  // The tables' columns name keys with this, so it changes only with the keys: a new function draws every row again.
  const keyName = useCallback(
    (id: string) => {
      const key = keys.data?.find((k) => k.id === id);
      return key ? keyLabel(key) : (modelTokens.data?.items.find((token) => token.id === id)?.name ?? id);
    },
    [keys.data, modelTokens.data],
  );
  const keyOptions: FilterChipChoice[] = useMemo(
    () => [
      ...(keys.data ?? []).map((k) => ({ value: k.id, label: keyLabel(k) })),
      ...(modelTokens.data?.items ?? []).map((token) => ({ value: token.id, label: token.name })),
    ],
    [keys.data, modelTokens.data],
  );
  const memberOptions = useMemo(
    () => [
      ...(members.data ?? []).map((m) => ({ value: `user:${m.user.id}`, label: m.user.name })),
      ...(accounts.data ?? []).map((a) => ({ value: `sa:${a.id}`, label: t("logs.filter.serviceAccount", "{name} (service account)", { name: a.name }) })),
    ],
    [members.data, accounts.data],
  );
  return { keyName, keyOptions, memberOptions };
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
