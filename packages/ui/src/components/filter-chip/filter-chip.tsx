import { forwardRef, useEffect, useMemo, useRef, useState, type ButtonHTMLAttributes, type KeyboardEvent, type ReactNode } from "react";
import { useCompact } from "../../hooks/use-compact.js";
import { useCutOff } from "../../hooks/use-cut-off.js";
import { rowItems } from "../../utils/arrow-focus.js";
import { cn } from "../../utils/cn.js";
import { mergeRefs } from "../../utils/merge-refs.js";
import { Icon, type IconData } from "../icon/icon.js";
import { icons } from "../../icons/vocabulary.js";
import { Menu } from "../menu/menu.js";
import { MENU_ICON } from "../menu/styles.js";
import { LateList } from "../command-list/late-list.js";
import type { CommandListGroup, CommandListItem } from "../command-list/command-list.js";
import { itemMatch } from "../command-list/match.js";
import { PickerPopover, type PickerPopoverProps } from "../command-list/picker-popover.js";
import { TruncatedText } from "../text/truncated.js";
import { Tooltip } from "../tooltip/tooltip.js";
import { useLocale, useUiText } from "../../i18n/context.js";

export const KAESO_FILTER_CHIP_VARIANTS = {
  size: {
    sm: { classes: "h-32 text-body", description: "32px: toolbars (default)" },
  },
} as const;
export const KAESO_FILTER_CHIP_DEFAULT_VARIANTS = { size: "sm" } as const;

export interface FilterChipChoice {
  value: string;
  label: ReactNode;
  icon?: IconData | undefined;
  leading?: ReactNode | undefined;
  textValue?: string | undefined;
  group?: string | undefined;
}

const SEARCH_ABOVE = 10;
const WIDE_ABOVE = 50;

function inRuns(values: FilterChipChoice[], item: (v: FilterChipChoice) => ReactNode): ReactNode {
  if (!values.some((v) => v.group)) return values.map(item);
  const runs: { group: string | undefined; values: FilterChipChoice[] }[] = [];
  for (const v of values) {
    const last = runs[runs.length - 1];
    if (last && last.group === v.group) last.values.push(v);
    else runs.push({ group: v.group, values: [v] });
  }
  return runs.map((r, i) => (
    <Menu.Group key={`${r.group ?? ""}:${i}`} label={r.group}>
      {r.values.map(item)}
    </Menu.Group>
  ));
}

const textOf = (v: FilterChipChoice) => v.textValue ?? (typeof v.label === "string" || typeof v.label === "number" ? String(v.label) : v.value);
const drawn = (label: ReactNode) => () => <span className="min-w-0 flex-1 truncate">{label}</span>;

function choiceGroups(values: FilterChipChoice[]): CommandListGroup[] {
  const groups = new Map<string, CommandListGroup>();
  for (const v of values) {
    const key = v.group ?? "";
    const group = groups.get(key) ?? { id: key || "values", ...(key ? { label: key } : {}), items: [] };
    group.items.push({
      value: v.value,
      label: textOf(v),
      keywords: [v.value],
      ...(v.leading || v.icon ? { leading: v.leading ?? (v.icon ? <Icon icon={v.icon} size="sm" className={MENU_ICON} /> : undefined) } : {}),
      ...(typeof v.label === "string" ? {} : { render: drawn(v.label) }),
    });
    groups.set(key, group);
  }
  return [...groups.values()];
}

// The text typed stands over whatever else it finds, so Enter takes it.
const TYPED = "kaeso:typed";
const match = (item: CommandListItem, query: string) => (item.value === TYPED ? Infinity : itemMatch(item, query));

export interface FilterChipProps {
  property: ReactNode;
  propertyIcon?: IconData | undefined;
  operator?: string | undefined;
  operators?: string[] | undefined;
  onOperatorChange?: ((operator: string) => void) | undefined;
  value?: ReactNode | undefined;
  values?: FilterChipChoice[] | undefined;
  groups?: CommandListGroup[] | undefined;
  loading?: boolean | undefined;
  searchable?: boolean | undefined;
  /**
   * Lets the search field's text be the value: the label of the item that takes it, such as
   * `(text) => \`Contains “${text}”\``. The menu then always has a search field.
   */
  freeText?: ((text: string) => ReactNode) | undefined;
  width?: PickerPopoverProps["width"] | undefined;
  selected?: string[] | undefined;
  multiple?: boolean | undefined;
  onSelectedChange?: ((selected: string[]) => void) | undefined;
  onRemove?: (() => void) | undefined;
  defaultValuesOpen?: boolean | undefined;
  onValuesOpenChange?: ((open: boolean) => void) | undefined;
  className?: string | undefined;
  "data-force"?: string | undefined;
}

/** A part one presses: a pill of its own in the chip, seen once the pointer or the focus is on it. */
const PART =
  "relative inline-flex h-28 min-w-0 cursor-pointer items-center gap-4 rounded-pill whitespace-nowrap material-ghost transition-control focus-ring-inset tap-target";
const VALUE = "max-w-240 min-w-0 truncate font-medium";

/** The part that opens the values. Where the value is cut off, the whole sentence is its tooltip. On paper it says what the list shows. */
const ValueButton = forwardRef<HTMLButtonElement, ButtonHTMLAttributes<HTMLButtonElement> & { before: ReactNode; shown: ReactNode; none: boolean }>(
  function ValueButton({ before, shown, none, ...props }, ref) {
    const [cut, watch] = useCutOff();
    const sentence = (
      <>
        {before} {shown}
      </>
    );
    return (
      <Tooltip content={sentence} disabled={!cut}>
        <button ref={ref} type="button" data-static="" data-prints="" {...props}>
          {before}{" "}
          <span ref={watch} className={none ? "text-fg-secondary" : VALUE}>
            {shown}
          </span>
        </button>
      </Tooltip>
    );
  },
);
ValueButton.displayName = "FilterChip.ValueButton";

export const FilterChip = forwardRef<HTMLDivElement, FilterChipProps>(function FilterChip(
  {
    property,
    propertyIcon,
    operator,
    operators,
    onOperatorChange,
    value: givenValue,
    values,
    groups: givenGroups,
    loading = false,
    searchable,
    freeText,
    width,
    selected = [],
    multiple,
    onSelectedChange,
    onRemove,
    defaultValuesOpen,
    onValuesOpenChange,
    className,
    "data-force": force,
  },
  ref,
) {
  const t = useUiText();
  const locale = useLocale();
  const compact = useCompact();
  const named = typeof property === "string" ? property : undefined;
  const title = named ?? t("filterChip.filter", "Filter");
  const choices = givenGroups ? givenGroups.reduce((n, g) => n + g.items.length, 0) : (values?.length ?? 0);
  const chooses = !!values || !!givenGroups || !!freeText;
  const opens = chooses && !loading;
  // Without values of its own, all a chip can do is go: under a finger the whole of it is the button that takes it away.
  const whole = compact && !chooses && !loading && !operators?.length && !!onRemove;
  const none = givenValue === undefined && (chooses || loading);
  const value = givenValue ?? (loading ? "…" : chooses ? t("filterChip.any", "any") : undefined);

  const [open, setOwnOpen] = useState(!!defaultValuesOpen && opens);
  // A list whose values still load opens once they are there, unless that isn't wanted any more.
  const [waits, setWaits] = useState(!!defaultValuesOpen && loading);
  if (waits && !loading) {
    setWaits(false);
    setOwnOpen(!!defaultValuesOpen && opens);
  }
  const setOpen = (o: boolean) => {
    setOwnOpen(o);
    onValuesOpenChange?.(o);
    if (!o) setQuery("");
  };
  const [query, setQuery] = useState("");
  const typed = freeText ? query.trim() : "";
  // On a phone a list with a search fills the screen: a few values come up as a small sheet.
  const listed = !!freeText || (choices > 0 && (!!givenGroups || (!!searchable && !compact) || choices > SEARCH_ABOVE));
  const found = useMemo(() => givenGroups ?? (listed && values ? choiceGroups(values) : []), [givenGroups, listed, values]);
  const groups = useMemo(
    () => (freeText && typed ? [{ id: TYPED, items: [{ value: TYPED, label: typed, render: drawn(freeText(typed)) }] }, ...found] : found),
    [freeText, typed, found],
  );

  const root = useRef<HTMLDivElement | null>(null);
  const roots = useMemo(() => mergeRefs(root, ref), [ref]);
  // Who takes a chip away by keyboard goes on with the next one, not from the top of the page.
  const next = useRef<HTMLElement | null>(null);
  useEffect(
    () => () => {
      if (document.activeElement === document.body) next.current?.focus({ preventScroll: true });
    },
    [],
  );
  const remove = () => {
    const chip = root.current;
    if (chip?.parentElement && chip.contains(document.activeElement)) {
      const beside = (bar: Element | null | undefined) => (bar ? rowItems(bar as HTMLElement).filter((el) => !chip.contains(el)) : []);
      const others = beside(chip.parentElement);
      const bar = chip.closest('[role="toolbar"]');
      // The last chip of a toolbar's own line leads to the bar's controls, whose last is what adds a filter.
      next.current =
        others.find((el) => chip.compareDocumentPosition(el) & Node.DOCUMENT_POSITION_FOLLOWING) ??
        others.at(-1) ??
        beside(bar?.firstElementChild).at(-1) ??
        beside(bar).at(-1) ??
        null;
    }
    onRemove?.();
  };
  const onKeyDown = (e: KeyboardEvent) => {
    if (!onRemove || open || (e.key !== "Backspace" && e.key !== "Delete")) return;
    e.preventDefault();
    remove();
  };

  const icon = propertyIcon && <Icon icon={propertyIcon} size="sm" className="text-fg-secondary" />;
  const start = icon ? "ps-8" : "ps-10";
  const split = !!operators?.length;
  const words = (
    <>
      {icon}
      <span className={cn("shrink-0", value !== undefined ? "text-fg-secondary" : "font-medium")}>
        {property}
        {!split && operator ? ` ${operator}` : ""}
      </span>
    </>
  );
  const trigger = (
    <ValueButton
      {...(force ? { "data-force": force } : {})}
      before={split ? null : words}
      shown={value}
      none={none}
      onKeyDown={onKeyDown}
      className={cn(PART, split ? "ps-4" : start, onRemove ? "pe-8" : "pe-10")}
    />
  );
  return (
    <div
      ref={roots}
      role="group"
      aria-label={named ? t("filterChip.filterNamed", "Filter: {property}", { property: named }) : t("filterChip.filter", "Filter")}
      {...(loading ? { "aria-busy": true } : {})}
      onFocus={() => (next.current = null)}
      className={cn(
        "inline-flex max-w-full shrink-0 items-center rounded-pill p-2 text-fg chip-plate",
        whole && "relative",
        KAESO_FILTER_CHIP_VARIANTS.size.sm.classes,
        className,
      )}
    >
      {split && (
        <>
          <span className={cn("inline-flex shrink-0 items-center gap-4 whitespace-nowrap", start)}>{words}</span>{" "}
          <Menu>
            <Menu.Trigger>
              <button
                type="button"
                data-static=""
                data-prints=""
                onKeyDown={onKeyDown}
                className={cn(PART, "shrink-0 px-4 text-fg-secondary hover:text-fg open:text-fg")}
              >
                {operator}
              </button>
            </Menu.Trigger>
            <Menu.Content>
              <Menu.RadioGroup value={operator ?? ""} onValueChange={(v) => onOperatorChange?.(v)}>
                {operators?.map((o) => (
                  <Menu.RadioItem key={o} value={o}>
                    {o}
                  </Menu.RadioItem>
                ))}
              </Menu.RadioGroup>
            </Menu.Content>
          </Menu>{" "}
        </>
      )}
      {!opens ? (
        <span className={cn("inline-flex min-w-0 items-center gap-4 whitespace-nowrap", split ? "ps-4" : start, onRemove ? "pe-8" : "pe-10")}>
          {!split && words}{" "}
          {value !== undefined && (none ? <span className="text-fg-secondary">{value}</span> : <TruncatedText className={VALUE}>{value}</TruncatedText>)}
        </span>
      ) : listed ? (
        <PickerPopover
          title={title}
          open={open}
          onOpenChange={setOpen}
          trigger={trigger}
          width={width ?? (givenGroups || freeText || choices > WIDE_ABOVE ? "md" : "sm")}
        >
          <LateList
            groups={groups}
            aria-label={title}
            value={selected}
            {...(multiple ? { multiple: true } : {})}
            autoFocus
            query={query}
            onQueryChange={setQuery}
            match={match}
            placeholder={
              named
                ? t("filterChip.searchNamedValues", "Search {property} values", { property: locale === "en" ? named.toLowerCase() : named })
                : t("filterChip.searchValues", "Search values")
            }
            emptyText={query.trim() ? t("filterChip.noMatches", "No values match") : t("filterChip.nothing", "Nothing to choose from yet")}
            onSelect={(v) => {
              if (multiple && v !== TYPED) onSelectedChange?.(selected.includes(v) ? selected.filter((s) => s !== v) : [...selected, v]);
              else {
                onSelectedChange?.([v === TYPED ? typed : v]);
                setOpen(false);
              }
            }}
          />
        </PickerPopover>
      ) : (
        <Menu open={open} onOpenChange={setOpen}>
          <Menu.Trigger>{trigger}</Menu.Trigger>
          <Menu.Content title={title} {...(choices ? {} : { footer: t("filterChip.nothing", "Nothing to choose from yet") })}>
            {multiple ? (
              inRuns(values ?? [], (v) => (
                <Menu.CheckboxItem
                  key={v.value}
                  checked={selected.includes(v.value)}
                  onCheckedChange={(c) => onSelectedChange?.(c ? [...selected, v.value] : selected.filter((s) => s !== v.value))}
                  {...(v.icon ? { icon: v.icon } : {})}
                >
                  <span className="inline-flex items-center gap-8">
                    {v.leading}
                    {v.label}
                  </span>
                </Menu.CheckboxItem>
              ))
            ) : (
              <Menu.RadioGroup value={selected[0] ?? ""} onValueChange={(s) => onSelectedChange?.([s])}>
                {inRuns(values ?? [], (v) => (
                  <Menu.RadioItem key={v.value} value={v.value} closeOnClick {...(v.icon ? { icon: v.icon } : {})}>
                    <span className="inline-flex items-center gap-8">
                      {v.leading}
                      {v.label}
                    </span>
                  </Menu.RadioItem>
                ))}
              </Menu.RadioGroup>
            )}
          </Menu.Content>
        </Menu>
      )}
      {onRemove && (
        <button
          type="button"
          data-static=""
          aria-label={named ? t("filterChip.removeNamed", "Remove the {property} filter", { property: named }) : t("filterChip.remove", "Remove filter")}
          onClick={remove}
          onKeyDown={onKeyDown}
          className={cn(
            "inline-flex size-28 shrink-0 cursor-pointer items-center justify-center rounded-pill material-ghost text-fg-secondary transition-control focus-ring-inset chip-tap hover:text-fg",
            !whole && "relative coarse:w-32",
          )}
        >
          <Icon icon={icons.close} size="xs" />
        </button>
      )}
    </div>
  );
});
FilterChip.displayName = "FilterChip";
