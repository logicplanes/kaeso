import { forwardRef, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { isTouch } from "../../utils/keyboard-field.js";
import { useCompact } from "../../hooks/use-compact.js";
import { cn } from "../../utils/cn.js";
import { Icon, type IconData } from "../icon/icon.js";
import { icons } from "../../icons/vocabulary.js";
import { Menu } from "../menu/menu.js";
import { CommandList, type CommandListGroup } from "../command-list/command-list.js";
import { PickerPopover, type PickerPopoverProps } from "../command-list/picker-popover.js";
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

const SEARCH_ABOVE = 8;
const LIST_ABOVE = 50;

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

function choiceGroups(values: FilterChipChoice[]): CommandListGroup[] {
  const groups = new Map<string, CommandListGroup>();
  for (const v of values) {
    const key = v.group ?? "";
    const group = groups.get(key) ?? { id: key || "values", ...(key ? { label: key } : {}), items: [] };
    group.items.push({
      value: v.value,
      label: textOf(v),
      keywords: [v.value],
      ...(v.leading || v.icon ? { leading: v.leading ?? (v.icon ? <Icon icon={v.icon} size="sm" className="text-fg-secondary" /> : undefined) } : {}),
      ...(typeof v.label === "string" ? {} : { render: () => <span className="min-w-0 flex-1 truncate">{v.label}</span> }),
    });
    groups.set(key, group);
  }
  return [...groups.values()];
}

export interface FilterChipProps {
  property: ReactNode;
  propertyIcon?: IconData | undefined;
  operator: string;
  operators?: string[] | undefined;
  onOperatorChange?: ((operator: string) => void) | undefined;
  value: ReactNode;
  values?: FilterChipChoice[] | undefined;
  groups?: CommandListGroup[] | undefined;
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

const textOf = (v: FilterChipChoice) => v.textValue ?? (typeof v.label === "string" || typeof v.label === "number" ? String(v.label) : v.value);

const SEG =
  "relative inline-flex h-full min-w-0 cursor-pointer items-center gap-6 px-10 font-medium whitespace-nowrap transition-control tap-target disabled:cursor-default hover:bg-raised-hover active:bg-raised-pressed open:bg-raised-pressed focus-ring-segment focus-visible:z-10";
const VALUE = "min-w-0 max-w-240 truncate";

export const FilterChip = forwardRef<HTMLDivElement, FilterChipProps>(function FilterChip(
  {
    property,
    propertyIcon,
    operator,
    operators,
    onOperatorChange,
    value,
    values,
    groups: givenGroups,
    searchable: forceSearch,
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
  const choices = givenGroups ? givenGroups.reduce((n, g) => n + g.items.length, 0) : (values?.length ?? 0);
  const usable = choices > 0 || !!freeText;
  // Without values of its own, all a chip can do is go: under a finger the whole of it is the button that takes it away.
  const phone = useCompact();
  const plain = phone && !values && !givenGroups && !freeText && !operators?.length && !!onRemove;
  const [open, setOwnOpen] = useState(!!defaultValuesOpen && usable);
  const setOpen = (o: boolean) => {
    setOwnOpen(o);
    onValuesOpenChange?.(o);
  };
  const [query, setQuery] = useState("");
  const search = useRef<HTMLInputElement | null>(null);
  const searchable = !!forceSearch || !!freeText || choices > SEARCH_ABOVE;
  // Typed text is taken only from the menu's own search field.
  const long = !freeText && (!!givenGroups || choices > LIST_ABOVE);
  const groups = useMemo(() => givenGroups ?? (long && values ? choiceGroups(values) : []), [givenGroups, long, values]);
  const q = query.trim().toLowerCase();
  const shown = searchable && q ? (values ?? []).filter((v) => textOf(v).toLowerCase().includes(q) || v.value.toLowerCase().includes(q)) : (values ?? []);
  const typed = query.trim();
  const takeTyped = () => {
    onSelectedChange?.([typed]);
    setOpen(false);
    setQuery("");
  };
  useEffect(() => {
    if (!open || !searchable || long) return;
    const timer = setTimeout(() => (isTouch() ? search.current?.removeAttribute("tabindex") : search.current?.focus()), 0);
    return () => clearTimeout(timer);
  }, [open, searchable, long]);
  return (
    <div
      ref={ref}
      role="group"
      aria-label={typeof property === "string" ? t("filterChip.filterNamed", "Filter: {property}", { property }) : t("filterChip.filter", "Filter")}
      className={cn(
        "group/fc inline-flex max-w-full shrink-0 items-stretch rounded-pill bg-raised text-fg ring-over",
        plain ? "relative" : "overflow-hidden",
        KAESO_FILTER_CHIP_VARIANTS.size.sm.classes,
        className,
      )}
    >
      <span className={cn(SEG, "shrink-0 cursor-default pl-12 text-fg-secondary hover:bg-transparent active:bg-transparent")}>
        {propertyIcon && <Icon icon={propertyIcon} size="sm" />}
        {property}
      </span>
      {!operators?.length ? (
        <span className={cn(SEG, "shrink-0 cursor-default font-regular text-fg-secondary divider-l hover:bg-transparent active:bg-transparent")}>
          {operator}
        </span>
      ) : (
        <Menu>
          <Menu.Trigger>
            <button type="button" className={cn(SEG, "shrink-0 font-regular text-fg-secondary divider-l hover:text-fg open:text-fg")}>
              {operator}
            </button>
          </Menu.Trigger>
          {operators && (
            <Menu.Content>
              <Menu.RadioGroup value={operator} onValueChange={(v) => onOperatorChange?.(v)}>
                {operators.map((o) => (
                  <Menu.RadioItem key={o} value={o}>
                    {o}
                  </Menu.RadioItem>
                ))}
              </Menu.RadioGroup>
            </Menu.Content>
          )}
        </Menu>
      )}
      {plain ? (
        <span className="flex min-w-0 items-center px-10 font-medium whitespace-nowrap divider-l">
          <span className={VALUE}>{value}</span>
        </span>
      ) : long && (givenGroups || values) ? (
        <PickerPopover
          title={typeof property === "string" ? property : t("filterChip.filter", "Filter")}
          open={open}
          onOpenChange={setOpen}
          {...(width ? { width } : {})}
          trigger={
            <button type="button" {...(force ? { "data-force": force } : {})} className={cn(SEG, "divider-l", !onRemove && "pr-12")}>
              <span className={VALUE}>{value}</span>
            </button>
          }
        >
          <CommandList
            groups={groups}
            aria-label={typeof property === "string" ? property : t("filterChip.filter", "Filter")}
            value={selected}
            {...(multiple ? { multiple: true } : {})}
            autoFocus
            placeholder={
              typeof property === "string"
                ? t("filterChip.searchNamedValues", "Search {property} values", { property: locale === "en" ? property.toLowerCase() : property })
                : t("filterChip.searchValues", "Search values")
            }
            emptyText={t("filterChip.noMatches", "No values match")}
            onSelect={(v) => {
              if (multiple) onSelectedChange?.(selected.includes(v) ? selected.filter((s) => s !== v) : [...selected, v]);
              else {
                onSelectedChange?.([v]);
                setOpen(false);
              }
            }}
          />
        </PickerPopover>
      ) : (
        <Menu
          open={open}
          onOpenChange={(o) => {
            setOpen(o);
            if (!o) setQuery("");
          }}
        >
          <Menu.Trigger>
            <button type="button" {...(force ? { "data-force": force } : {})} className={cn(SEG, "divider-l", !onRemove && "pr-12")} disabled={!usable}>
              <span className={VALUE}>{value}</span>
            </button>
          </Menu.Trigger>
          {values && (
            <Menu.Content
              {...(typeof property === "string" ? { title: property } : {})}
              {...(searchable ? { className: "w-280" } : {})}
              {...(searchable
                ? {
                    header: (
                      <input
                        ref={search}
                        type="search"
                        // Passed over while the menu opens on a touch screen: a keyboard would lie over the values.
                        {...(isTouch() ? { tabIndex: -1 } : {})}
                        aria-label={
                          typeof property === "string"
                            ? t("filterChip.searchNamedValues", "Search {property} values", { property: locale === "en" ? property.toLowerCase() : property })
                            : t("filterChip.searchValues", "Search values")
                        }
                        placeholder={t("filterChip.search", "Search")}
                        autoComplete="off"
                        value={query}
                        onChange={(e) => setQuery(e.target.value)}
                        onKeyDown={(e) => {
                          if (e.key === "Enter" && freeText && typed) {
                            e.preventDefault();
                            takeTyped();
                            return;
                          }
                          if (!["ArrowDown", "ArrowUp", "Escape", "Tab", "Enter"].includes(e.key)) e.stopPropagation();
                        }}
                        className="h-28 w-full bg-transparent text-body text-fg outline-none placeholder:text-fg-tertiary coarse:h-36"
                      />
                    ),
                    ...(shown.length === 0 && !(freeText && typed) ? { footer: t("filterChip.noMatches", "No values match") } : {}),
                  }
                : {})}
            >
              {freeText && typed && <Menu.Item onClick={takeTyped}>{freeText(typed)}</Menu.Item>}
              {multiple ? (
                inRuns(shown, (v) => (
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
                  {inRuns(shown, (v) => (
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
          )}
        </Menu>
      )}
      {onRemove && (
        <span className="flex shrink-0 items-center pr-4 divider-l pl-4">
          <button
            type="button"
            aria-label={
              typeof property === "string" ? t("filterChip.removeNamed", "Remove the {property} filter", { property }) : t("filterChip.remove", "Remove filter")
            }
            onClick={onRemove}
            className={cn(
              "inline-flex size-24 cursor-pointer items-center justify-center rounded-pill text-fg-tertiary transition-control hover:bg-raised-hover hover:text-fg active:bg-raised-pressed focus-ring",
              plain ? "chip-tap" : "relative tap-target",
            )}
          >
            <Icon icon={icons.close} size="xs" />
          </button>
        </span>
      )}
    </div>
  );
});
FilterChip.displayName = "FilterChip";
