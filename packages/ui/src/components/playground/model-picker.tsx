import { forwardRef, useCallback, useLayoutEffect, useMemo, useRef, useState, type KeyboardEvent } from "react";
import { useLocale, useUiText } from "../../i18n/context.js";
import { useFormatters } from "../../i18n/formatters.js";
import { useCutOff } from "../../hooks/use-cut-off.js";
import { icons } from "../../icons/vocabulary.js";
import { cn } from "../../utils/cn.js";
import { figures } from "../../utils/figures.js";
import { mergeRefs } from "../../utils/merge-refs.js";
import { Badge } from "../badge/badge.js";
import { CommandList, type CommandListGroup, type CommandListItem } from "../command-list/command-list.js";
import { PickerPopover, PickerTrigger } from "../command-list/picker-popover.js";
import { Highlight } from "../combobox/combobox.js";
import { Icon } from "../icon/icon.js";
import { Switch } from "../switch/switch.js";
import { KAESO_SELECT_VARIANTS, Select } from "../select/select.js";
import { itemMatch, SCATTERED } from "../command-list/match.js";
import { useFieldControl, type FieldWrapProps } from "../field/use-field-control.js";
import { CapabilityIcons, ProviderBadge, providerName, type Capability } from "../kaeso/identity.js";
import { modelMaker } from "../kaeso/model-makers.js";
import { CHIP_ROWS, chipClass, chipCross } from "../input/chip.js";
import { TruncatedText } from "../text/truncated.js";

const SELECT_APPEARANCE = { ghost: "header", default: "default" } as const;

export const KAESO_MODEL_PICKER_VARIANTS = {
  appearance: {
    ghost: { classes: KAESO_SELECT_VARIANTS.appearance.header.classes, description: "Transparent until hovered: a column header (default)" },
    default: { classes: KAESO_SELECT_VARIANTS.appearance.default.classes, description: "A pill with a text input's ring: a form or toolbar" },
  },
} as const;
export const KAESO_MODEL_PICKER_DEFAULT_VARIANTS = { appearance: "ghost" } as const;

export interface ModelPickerOption {
  value: string;
  provider: string;
  model?: string | undefined;
  name?: string | undefined;
  capabilities?: Capability[] | undefined;
  context?: number | undefined;
  price?: string | undefined;
  note?: string | undefined;
  deprecated?: boolean | undefined;
  disabled?: boolean | undefined;
}

export interface ModelPickerProvider {
  id: string;
  name?: string | undefined;
  connected?: boolean | undefined;
  /** With `wholeProviders`: listed only while the search has text, or once chosen. */
  searchOnly?: boolean | undefined;
}

/** What `wholeProviders` chooses: providers with every model they have, and single models of others. */
export interface ModelScope {
  providers: string[];
  models: string[];
}

interface BaseProps extends FieldWrapProps {
  options: ModelPickerOption[];
  providers?: ModelPickerProvider[] | undefined;
  recent?: readonly string[] | undefined;
  groupByProvider?: boolean | undefined;
  allLabel?: string | undefined;
  placeholder?: string | undefined;
  "aria-label"?: string | undefined;
  appearance?: keyof typeof KAESO_MODEL_PICKER_VARIANTS.appearance | undefined;
  size?: "sm" | "md" | undefined;
  fullWidth?: boolean | undefined;
  disabled?: boolean | undefined;
  disabledReason?: string | undefined;
  readOnly?: boolean | undefined;
  loading?: boolean | undefined;
  invalid?: boolean | undefined;
  open?: boolean | undefined;
  onOpenChange?: ((open: boolean) => void) | undefined;
  "data-force"?: string | undefined;
  className?: string | undefined;
}
export interface SingleModelPickerProps extends BaseProps {
  multiple?: false | undefined;
  wholeProviders?: undefined;
  value?: string | null | undefined;
  defaultValue?: string | null | undefined;
  onValueChange?: ((value: string) => void) | undefined;
}
export interface MultiModelPickerProps extends BaseProps {
  multiple: true;
  wholeProviders?: false | undefined;
  value?: string[] | undefined;
  defaultValue?: string[] | undefined;
  onValueChange?: ((value: string[]) => void) | undefined;
}
export interface ScopeModelPickerProps extends BaseProps {
  multiple: true;
  wholeProviders: true;
  value?: ModelScope | undefined;
  defaultValue?: ModelScope | undefined;
  onValueChange?: ((value: ModelScope) => void) | undefined;
}
export type ModelPickerProps = SingleModelPickerProps | MultiModelPickerProps | ScopeModelPickerProps;

const ALL = "";
const ALL_PROVIDERS = "*";
const WHOLE = "provider:";
// Defaults that keep their identity, so the memoized rows aren't rebuilt on every render.
const NONE: readonly string[] = [];
const NO_PROVIDERS: ModelPickerProvider[] = [];
const NOTHING: ModelScope = { providers: [], models: [] };

const idOf = (o: ModelPickerOption) => o.model ?? o.value;
const lettersAndDigits = (text: string) => text.toLowerCase().replace(/[^\p{L}\p{N}]/gu, "");
/** A model's id where it says something its name doesn't: `gpt-5-mini` beside "GPT-5 mini" says nothing. */
const ownId = (name: string | undefined, id: string) => (name && lettersAndDigits(name) !== lettersAndDigits(id) ? id : undefined);

/** Whether the model stands behind another company's gateway, whose name its picture, the maker's, doesn't say. */
function resold(option: ModelPickerOption) {
  const maker = modelMaker(idOf(option));
  return !!maker && maker.mark !== option.provider;
}

const isListed = (o: ModelPickerOption, kept: ReadonlySet<string>, showDeprecated: boolean) => showDeprecated || !o.deprecated || kept.has(o.value);

interface Columns {
  context: boolean;
  price: boolean;
}
const columnsOf = (options: ModelPickerOption[]): Columns => ({ context: options.some((o) => !!o.context), price: options.some((o) => !!o.price) });

interface RowLook {
  columns: Columns;
  providerLabel?: string | undefined;
  /** Why it is ticked already. */
  covered?: string | undefined;
}

const DETAIL = "shrink-0 text-end text-caption font-regular text-fg-secondary";

function ModelRow({ option, query, look: { columns, providerLabel, covered } }: { option: ModelPickerOption; query: string; look: RowLook }) {
  const t = useUiText();
  const { formatContext } = useFormatters();
  // Rows redraw on every keystroke for their highlights. The mark, the capability tooltips and the details don't
  // change with the query: keeping their elements lets React skip them, and formatting runs once per row.
  const { name, id, badge, end } = useMemo(() => {
    const model = idOf(option);
    const note = covered ?? option.note;
    return {
      name: option.name ?? model,
      id: ownId(option.name, model),
      badge: providerLabel !== undefined && (
        <span aria-hidden className="flex">
          <ProviderBadge provider={option.provider} name={providerLabel} model={model} />
        </span>
      ),
      end: (
        <>
          {option.capabilities && option.capabilities.length > 0 && <CapabilityIcons capabilities={option.capabilities} className="hidden @picker:flex" />}
          {note ? (
            <span className={cn(DETAIL, figures(note))}>{note}</span>
          ) : (
            <>
              {columns.context && (
                <span className={cn(DETAIL, "hidden w-48 justify-end tabular @picker:flex")}>{option.context ? formatContext(option.context) : ""}</span>
              )}
              {columns.price && <span className={cn(DETAIL, "min-w-96 tabular")}>{option.price}</span>}
            </>
          )}
        </>
      ),
    };
  }, [option, providerLabel, covered, columns, formatContext]);
  return (
    <>
      {badge}
      <span className="flex min-w-0 flex-1 items-center gap-8">
        <span className={cn("min-w-0 shrink truncate", !option.name && "mono text-small")}>
          <Highlight text={name} query={query} />
        </span>
        {option.deprecated && <Badge>{t("modelPicker.deprecated", "Deprecated")}</Badge>}
        {id && (
          <span className="min-w-0 flex-1 truncate mono text-small font-regular text-fg-secondary group-data-disabled/item:text-fg-disabled">
            <Highlight text={id} query={query} />
          </span>
        )}
      </span>
      {end}
    </>
  );
}

function modelItem(o: ModelPickerOption, nameOf: (provider: string) => string, look: RowLook): CommandListItem {
  const model = idOf(o);
  return {
    value: o.value,
    label: o.name ?? model,
    keywords: [model, nameOf(o.provider), o.provider],
    render: ({ query }) => <ModelRow option={o} query={query} look={look} />,
    ...(o.disabled || look.covered ? { disabled: true } : {}),
  };
}

const providerMark = (id: string, name: string) => (
  <span aria-hidden className="flex shrink-0">
    <ProviderBadge provider={id} name={name} size="sm" />
  </span>
);

function modelGroups(
  options: ModelPickerOption[],
  providerOrder: string[],
  grouped: boolean,
  nameOf: (provider: string) => string,
  itemOf: (o: ModelPickerOption) => CommandListItem,
): CommandListGroup[] {
  if (!grouped) return [{ id: "models", items: options.map(itemOf) }];
  const byProvider = new Map<string, ModelPickerOption[]>();
  for (const o of options) {
    const models = byProvider.get(o.provider);
    if (models) models.push(o);
    else byProvider.set(o.provider, [o]);
  }
  return providerOrder.flatMap((id) => {
    const models = byProvider.get(id);
    if (!models) return [];
    return [{ id: `provider:${id}`, label: nameOf(id), leading: providerMark(id, nameOf(id)), count: models.length, items: models.map(itemOf) }];
  });
}

function useProviderOrder(options: ModelPickerOption[], providers: ModelPickerProvider[]) {
  const locale = useLocale();
  const provider = useMemo(() => new Map(providers.map((p) => [p.id, p])), [providers]);
  const nameOf = useCallback((id: string) => providerName(id, provider.get(id)?.name), [provider]);
  const inOrder = useCallback(
    (ids: Iterable<string>) =>
      [...new Set(ids)].sort(
        (a, b) =>
          Number(!!provider.get(b)?.connected) - Number(!!provider.get(a)?.connected) || nameOf(a).localeCompare(nameOf(b), locale, { sensitivity: "base" }),
      ),
    [provider, nameOf, locale],
  );
  const providerOrder = useMemo(() => inOrder(options.map((o) => o.provider)), [options, inOrder]);
  return { provider, nameOf, inOrder, providerOrder };
}

export function useModelGroups(
  options: ModelPickerOption[],
  { providers = NO_PROVIDERS, groupByProvider }: { providers?: ModelPickerProvider[] | undefined; groupByProvider?: boolean | undefined } = {},
): CommandListGroup[] {
  const { nameOf, providerOrder } = useProviderOrder(options, providers);
  const grouped = groupByProvider ?? providerOrder.length > 1;
  return useMemo(() => {
    const columns = columnsOf(options);
    return modelGroups(options, providerOrder, grouped, nameOf, (o) =>
      modelItem(o, nameOf, { columns, ...(grouped ? {} : { providerLabel: nameOf(o.provider) }) }),
    );
  }, [options, providerOrder, grouped, nameOf]);
}

/** What the button says of the one that is chosen: its picture, its name, and what tells it from another of that name. */
function ChosenModel({ option, provider, watchName }: { option: ModelPickerOption; provider: string; watchName: (el: Element | null) => void }) {
  const id = idOf(option);
  const aside = ownId(option.name, id);
  const from = aside ? undefined : resold(option) ? provider : undefined;
  return (
    <span className="flex min-w-0 flex-1 items-center gap-8">
      {/* The button has one tooltip, for all of it. */}
      <span className="pointer-events-none flex shrink-0">
        <ProviderBadge provider={option.provider} name={provider} model={id} />
      </span>
      <span ref={watchName} className={cn("min-w-0 truncate", !option.name && "mono text-small")}>
        {option.name ?? id}
      </span>
      {(aside ?? from) && (
        // Goes to the next line, out of sight, before it takes room from the name.
        <span className="flex h-20 min-w-0 flex-1 basis-0 flex-wrap content-start items-center overflow-hidden">
          <span aria-hidden className="h-20 w-0" />
          <span className={cn("min-w-96 flex-1 truncate text-small font-regular text-fg-secondary", aside && "mono")}>{aside ?? from}</span>
        </span>
      )}
    </span>
  );
}

interface Chip {
  key: string;
  provider: string;
  label: string;
  /** An id stands in the place of a name. */
  mono: boolean;
}
const CHIPS_AT_MOST = 12;

/**
 * The chosen ones as chips on the field, which is the button under them: a press between them opens the list. While it is
 * open the field keeps its height, so nothing moves under the pointer with every tick.
 */
function Chips({
  chips,
  size,
  open,
  fixed,
  label,
  nameOf,
  onRemove,
  toField,
  listRef,
}: {
  chips: Chip[];
  size: "sm" | "md";
  open: boolean;
  fixed: boolean;
  label: string;
  nameOf: (provider: string) => string;
  onRemove: (key: string) => void;
  toField: () => void;
  listRef: { current: HTMLUListElement | null };
}) {
  const t = useUiText();
  const [height, setHeight] = useState<number>();
  const next = useRef<number | null>(null);
  const crosses = () => [...(listRef.current?.querySelectorAll("button") ?? [])];
  const line = size === "sm" ? 32 : 36;
  useLayoutEffect(() => setHeight(open ? (listRef.current?.offsetHeight ?? line) : undefined), [open, listRef, line]);
  // The cross that was pressed is gone: the focus goes to its neighbour, and from the last one to the field.
  useLayoutEffect(() => {
    if (next.current === null) return;
    const all = crosses();
    (all[Math.min(next.current, all.length - 1)] ?? { focus: toField }).focus();
    next.current = null;
  });
  const shown = chips.length > CHIPS_AT_MOST ? chips.slice(0, CHIPS_AT_MOST - 2) : chips;
  const move = (e: KeyboardEvent<HTMLUListElement>) => {
    const all = crosses();
    const at = all.indexOf(e.target as HTMLButtonElement);
    if (e.key === "ArrowLeft") all[Math.max(0, at - 1)]?.focus();
    else if (e.key === "ArrowRight" && all[at + 1]) all[at + 1]?.focus();
    else if (e.key === "ArrowRight" || e.key === "Escape") toField();
    else if (e.key === "Backspace" || e.key === "Delete") all[at]?.click();
    else return;
    e.preventDefault();
    e.stopPropagation();
  };
  if (!chips.length) return null;
  return (
    <ul
      ref={listRef}
      aria-label={label}
      onKeyDown={move}
      style={{ height }}
      className={cn("pointer-events-none relative flex min-w-0 overflow-hidden p-4", CHIP_ROWS, !fixed && "pe-36")}
    >
      {shown.map((c, i) => (
        <li key={c.key} className={cn(chipClass(size, fixed), c.provider && "pl-6")}>
          {c.provider && providerMark(c.provider, nameOf(c.provider))}
          <TruncatedText className={cn(c.mono && "mono")}>{c.label}</TruncatedText>
          {!fixed && (
            <button
              type="button"
              tabIndex={-1}
              aria-label={t("combobox.remove", "Remove {label}", { label: c.label })}
              onMouseDown={(e) => e.preventDefault()}
              onClick={(e) => {
                // By mouse to the field, by keyboard to the next one.
                next.current = e.detail ? -1 : i;
                onRemove(c.key);
              }}
              className={cn(chipCross(size), "pointer-events-auto focus-ring-inset")}
            >
              <Icon icon={icons.close} size="xs" />
            </button>
          )}
        </li>
      ))}
      {chips.length > shown.length && (
        <li className="flex items-center px-4 text-small text-fg-secondary tabular">
          {t("select.more", "+{count}", { count: String(chips.length - shown.length) })}
        </li>
      )}
    </ul>
  );
}

const scopeOf = (value: string | string[] | ModelScope | null): ModelScope => {
  if (Array.isArray(value)) return { providers: [], models: value };
  if (value && typeof value === "object") return value;
  return value ? { providers: [], models: [value] } : NOTHING;
};

/** The same set until other values stand in it, whichever array brings them. */
function useSetOf(values: readonly string[]): ReadonlySet<string> {
  const key = values.join("\u0000");
  return useMemo(() => new Set(key ? key.split("\u0000") : []), [key]);
}

export const ModelPicker = forwardRef<HTMLButtonElement, ModelPickerProps>(function ModelPicker(props, ref) {
  const {
    options,
    providers = NO_PROVIDERS,
    recent = NONE,
    groupByProvider,
    placeholder,
    "aria-label": ariaLabel,
    appearance = "ghost",
    size = "sm",
    fullWidth,
    readOnly,
    loading,
    invalid,
    open: openProp,
    onOpenChange,
    "data-force": force,
    label,
    error,
  } = props;
  const t = useUiText();
  const { formatNumber } = useFormatters();
  const fc = useFieldControl(props);
  const { disabled, reason } = fc;
  const trigger = useRef<HTMLButtonElement | null>(null);
  const list = useRef<HTMLUListElement | null>(null);
  const setTrigger = useMemo(() => mergeRefs(trigger, ref), [ref]);
  const [cut, watchName] = useCutOff();
  const [ownOpen, setOwnOpen] = useState(false);
  const open = openProp ?? ownOpen;
  const setOpen = (o: boolean) => {
    if (openProp === undefined) setOwnOpen(o);
    onOpenChange?.(o);
  };
  const whole = !!props.wholeProviders;
  const [own, setOwn] = useState<string | string[] | ModelScope | null>(() => props.defaultValue ?? null);
  const current = props.value !== undefined ? props.value : own;
  const chosen = scopeOf(current);
  const allLabel = props.allLabel ?? (whole ? t("modelPicker.every", "Every provider and model") : undefined);
  const [query, setQuery] = useState("");
  const [only, setOnly] = useState<string | null>(null);
  const [showDeprecated, setShowDeprecated] = useState(false);
  const [wasOpen, setWasOpen] = useState(open);
  // Turns on at the first opening and stays on: the rows are built only once someone opens the picker, and
  // kept while it closes, so the fading popover never shows an empty list.
  const [opened, setOpened] = useState(open);
  if (open !== wasOpen) {
    setWasOpen(open);
    if (open) {
      setQuery("");
      setOnly(null);
      setOpened(true);
    }
  }

  const byValue = useMemo(() => new Map(options.map((o) => [o.value, o])), [options]);
  const { provider, nameOf, inOrder, providerOrder } = useProviderOrder(options, providers);
  const grouped = groupByProvider ?? (whole || providerOrder.length > 1);
  const hasDeprecated = options.some((o) => o.deprecated && !chosen.models.includes(o.value));

  const kept = useSetOf(chosen.models);
  const covering = useSetOf(chosen.providers);
  const q = query.trim();
  const searching = q !== "";
  // Built once, not on every keystroke: the list filters these same items, and their match scores are kept per
  // item, so the provider counts and the list score each model only once.
  const columns = useMemo(() => columnsOf(opened ? options : []), [opened, options]);
  const items = useMemo(() => {
    if (!opened) return null;
    const look = (o: ModelPickerOption): RowLook => ({
      columns,
      ...(grouped ? {} : { providerLabel: nameOf(o.provider) }),
      ...(covering.has(o.provider) ? { covered: t("modelPicker.withProvider", "With {provider}", { provider: nameOf(o.provider) }) } : {}),
    });
    return new Map(options.map((o) => [o, modelItem(o, nameOf, look(o))]));
  }, [opened, options, columns, nameOf, grouped, covering, t]);
  // How many models of each provider the search finds. Where it means a deprecated one, by its name while the others fit by
  // scattered letters at most, those are shown too: a list would otherwise say that there is none of a model it holds back.
  const { counts, revived } = useMemo(() => {
    const counts = new Map<string, number>();
    const old: string[] = [];
    let [best, bestOld] = [0, 0];
    const count = (id: string) => counts.set(id, (counts.get(id) ?? 0) + 1);
    for (const [o, item] of items ?? []) {
      const score = q ? itemMatch(item, q) : 1;
      if (score <= 0) continue;
      const counted = !only || o.provider === only;
      if (isListed(o, kept, showDeprecated)) {
        count(o.provider);
        if (counted) best = Math.max(best, score);
      } else {
        old.push(o.provider);
        if (counted) bestOld = Math.max(bestOld, score);
      }
    }
    const revived = q !== "" && bestOld > 0 && (best === 0 || (best <= SCATTERED && bestOld > SCATTERED));
    if (revived) old.forEach(count);
    return { counts, revived };
  }, [items, q, kept, showDeprecated, only]);
  const deprecatedToo = showDeprecated || revived;
  const listed = useMemo<CommandListGroup[]>(() => {
    if (!items) return [];
    const shown = [...items.keys()].filter((o) => isListed(o, kept, deprecatedToo) && (!only || o.provider === only));
    return modelGroups(shown, providerOrder, grouped, nameOf, (o) => items.get(o)!);
  }, [items, providerOrder, grouped, nameOf, deprecatedToo, kept, only]);
  const head = useMemo<CommandListGroup[]>(() => {
    if (!opened || only) return [];
    const out: CommandListGroup[] = [];
    if (allLabel) out.push({ id: "all", items: [{ value: ALL, label: allLabel }] });
    const recentItems = (searching ? NONE : recent).flatMap((v) => {
      const o = byValue.get(v);
      return o && isListed(o, kept, showDeprecated) ? [modelItem(o, nameOf, { columns, providerLabel: nameOf(o.provider) })] : [];
    });
    if (recentItems.length) out.push({ id: "recent", label: t("modelPicker.recent", "Recent"), items: recentItems });
    const wholes = whole ? inOrder(providers.map((p) => p.id)).filter((id) => searching || !provider.get(id)?.searchOnly || covering.has(id)) : NONE;
    if (wholes.length)
      out.push({
        id: "providers",
        label: t("modelPicker.providers", "Providers"),
        items: wholes.map((id) => ({
          value: WHOLE + id,
          label: nameOf(id),
          keywords: [id],
          leading: providerMark(id, nameOf(id)),
          meta: t("modelPicker.allItsModels", "All its models"),
        })),
      });
    return out;
  }, [opened, only, allLabel, searching, recent, byValue, kept, showDeprecated, columns, nameOf, t, whole, inOrder, providers, provider, covering]);
  const groups = useMemo(() => (head.length ? [...head, ...listed] : listed), [head, listed]);
  const ticked = useMemo(() => {
    if (!kept.size && !covering.size) return allLabel ? [ALL] : [];
    const covered = covering.size ? options.filter((o) => covering.has(o.provider)).map((o) => o.value) : [];
    return [...[...covering].map((id) => WHOLE + id), ...kept, ...covered];
  }, [covering, kept, options, allLabel]);

  const change = (next: ModelScope) => {
    if (props.wholeProviders) {
      if (props.value === undefined) setOwn(next);
      props.onValueChange?.(next);
    } else if (props.multiple) {
      if (props.value === undefined) setOwn(next.models);
      props.onValueChange?.(next.models);
    }
  };
  const pick = (v: string) => {
    if (!props.multiple) {
      if (props.value === undefined) setOwn(v === ALL ? null : v);
      props.onValueChange?.(v);
      setOpen(false);
      return;
    }
    if (v === ALL) return change(NOTHING);
    if (whole && v.startsWith(WHOLE) && !byValue.has(v)) {
      const id = v.slice(WHOLE.length);
      if (covering.has(id)) return change({ ...chosen, providers: chosen.providers.filter((p) => p !== id) });
      // A provider counts every model of its own, so the models it covers leave the choice.
      return change({ providers: [...chosen.providers, id], models: chosen.models.filter((m) => byValue.get(m)?.provider !== id) });
    }
    change({ ...chosen, models: chosen.models.includes(v) ? chosen.models.filter((m) => m !== v) : [...chosen.models, v] });
  };

  const providerFilter =
    !whole && grouped && providerOrder.length > 1 ? (
      <Select
        aria-label={t("modelPicker.provider", "Provider")}
        size="sm"
        appearance="ghost"
        value={only ?? ALL_PROVIDERS}
        onValueChange={(v: string) => setOnly(v === ALL_PROVIDERS ? null : v)}
        options={[
          { value: ALL_PROVIDERS, label: t("modelPicker.everyProvider", "All providers") },
          ...providerOrder
            .filter((id) => counts.has(id) || id === only)
            .map((id) => ({
              value: id,
              textValue: nameOf(id),
              label: (
                <span className="flex min-w-0 items-center gap-8">
                  {providerMark(id, nameOf(id))}
                  <span className="min-w-0 truncate">{nameOf(id)}</span>
                  <span className="shrink-0 text-fg-secondary tabular">{formatNumber(counts.get(id) ?? 0)}</span>
                </span>
              ),
            })),
        ]}
      />
    ) : undefined;

  const names = [...chosen.providers.map(nameOf), ...chosen.models.map((v) => byValue.get(v)?.name ?? byValue.get(v)?.model ?? v)];
  const first = byValue.get(chosen.models[0] ?? "");
  // In a form's column the chosen ones stand on the field, each with its cross; in a bar one line has to do.
  const chipped = !!props.multiple && !!fullWidth;
  const still = !!disabled || !!readOnly;
  const summary = () => {
    if (!names.length) return allLabel;
    if (chipped) return <span className="sr-only">{names.join(", ")}</span>;
    if (names.length > 1)
      return (
        <>
          <span className="min-w-0 truncate">{names[0]}</span>{" "}
          <span className="shrink-0 pl-4 tabular">{t("select.more", "+{count}", { count: String(names.length - 1) })}</span>
        </>
      );
    if (first) return <ChosenModel option={first} provider={nameOf(first.provider)} watchName={watchName} />;
    // One that isn't among the options: a list keeps it under what it is called there, one model waits for its name.
    return props.multiple ? names[0] : undefined;
  };
  const hint = chipped
    ? undefined
    : names.length > 1
      ? names.join(", ")
      : first && [cut && first.name, nameOf(first.provider), idOf(first)].filter(Boolean).join(" · ");
  const title =
    ariaLabel ?? (typeof label === "string" ? label : whole ? t("modelPicker.providersAndModels", "Providers and models") : t("modelPicker.model", "Model"));

  const picker = (
    <PickerPopover
      title={title}
      width={fullWidth ? "field" : "lg"}
      open={open}
      onOpenChange={setOpen}
      trigger={
        <PickerTrigger
          ref={setTrigger}
          appearance={SELECT_APPEARANCE[appearance]}
          size={size}
          {...fc.controlProps}
          {...(ariaLabel || !label ? { "aria-label": title } : {})}
          {...(disabled ? { disabled } : {})}
          {...(reason && !label ? { disabledReason: reason } : {})}
          {...(readOnly ? { readOnly } : {})}
          {...(loading ? { loading } : {})}
          {...(invalid || error ? { invalid: true } : {})}
          {...(fullWidth ? { fullWidth } : {})}
          {...(force ? { "data-force": force } : {})}
          {...(hint ? { hint } : {})}
          placeholder={placeholder ?? (props.multiple ? t("modelPicker.chooseSome", "Choose models") : t("modelPicker.choose", "Choose a model"))}
          {...(chipped
            ? {
                onKeyDown: (e: KeyboardEvent) => {
                  if (e.key !== "ArrowLeft" || still) return;
                  e.preventDefault();
                  [...(list.current?.querySelectorAll("button") ?? [])].at(-1)?.focus();
                },
              }
            : {})}
          className={cn(chipped ? "absolute inset-0 h-auto rounded-field" : "max-w-full", !chipped && fc.className)}
        >
          {summary()}
        </PickerTrigger>
      }
    >
      <CommandList
        groups={groups}
        aria-label={title}
        value={ticked}
        {...(props.multiple ? { multiple: true } : {})}
        onSelect={pick}
        query={query}
        onQueryChange={setQuery}
        placeholder={whole ? t("modelPicker.searchBoth", "Search providers and models") : t("modelPicker.search", "Search models")}
        emptyText={
          only
            ? t("modelPicker.noMatchAt", "No model of {provider} matches", { provider: nameOf(only) })
            : whole
              ? t("modelPicker.noneMatches", "No provider or model matches")
              : t("modelPicker.noMatch", "No models match")
        }
        {...(loading ? { loading } : {})}
        searchEnd={
          providerFilter && (
            <div data-line-end="" className="flex max-w-160 shrink-0">
              {providerFilter}
            </div>
          )
        }
        footer={
          hasDeprecated && (
            <div className="flex h-44 shrink-0 items-center px-16 hairline-t-strong foot:px-20">
              <Switch size="sm" label={t("modelPicker.showDeprecated", "Show deprecated")} checked={showDeprecated} onCheckedChange={setShowDeprecated} />
            </div>
          )
        }
        autoFocus
      />
    </PickerPopover>
  );
  const control = chipped ? (
    <div className={cn("relative w-full min-w-0", size === "sm" ? "min-h-32" : "min-h-36", fc.className)}>
      {picker}
      <Chips
        chips={[
          ...chosen.providers.map((id) => ({ key: WHOLE + id, provider: id, label: nameOf(id), mono: false })),
          ...chosen.models.map((v, i) => ({
            key: v,
            provider: byValue.get(v)?.provider ?? "",
            label: names[chosen.providers.length + i] ?? v,
            mono: !byValue.get(v)?.name,
          })),
        ]}
        size={size}
        open={open}
        fixed={still}
        label={whole ? t("modelPicker.chosenBoth", "Chosen providers and models") : t("modelPicker.chosen", "Chosen models")}
        nameOf={nameOf}
        onRemove={pick}
        toField={() => trigger.current?.focus()}
        listRef={list}
      />
    </div>
  ) : (
    picker
  );
  return fc.wrap(control);
});
ModelPicker.displayName = "ModelPicker";
