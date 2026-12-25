import { pageBoundary, usePortalContainer } from "../../utils/portal-context.js";
import { forwardRef, useEffect, useMemo, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { Combobox as BaseCombobox } from "@base-ui/react/combobox";
import { Autocomplete as BaseAutocomplete } from "@base-ui/react/autocomplete";
import { cn } from "../../utils/cn.js";
import { figures } from "../../utils/figures.js";
import { warnStylingClassName } from "../../utils/dev.js";
import { useField, useFieldControl, withField, type FieldWrapProps } from "../field/field.js";
import { Icon, type IconData } from "../icon/icon.js";
import { icons } from "../../icons/vocabulary.js";
import { INPUT_ICON_SIZE, KAESO_INPUT_GROUP_VARIANTS, LEADING, type InputSize } from "../input/sizes.js";
import { Tag } from "../tag/tag.js";
import { MENU_ICON, MENU_ITEM, MENU_POPUP } from "../menu/styles.js";

import { scrollEdges } from "../../hooks/scroll-edges.js";
import { listStyle, useLayoutWidth } from "../../hooks/use-layout-width.js";
import { useInDialog } from "../../utils/inset.js";
import { useUiText } from "../../i18n/context.js";

export const KAESO_COMBOBOX_VARIANTS = {
  size: {
    sm: {
      classes: KAESO_INPUT_GROUP_VARIANTS.size.sm.classes,
      description: "32px",
    },
    md: {
      classes: KAESO_INPUT_GROUP_VARIANTS.size.md.classes,
      description: "36px (default)",
    },
    lg: {
      classes: KAESO_INPUT_GROUP_VARIANTS.size.lg.classes,
      description: "40px",
    },
    xl: {
      classes: KAESO_INPUT_GROUP_VARIANTS.size.xl.classes,
      description: "48px",
    },
  },
} as const;
export const KAESO_COMBOBOX_DEFAULT_VARIANTS = { size: "md" } as const;

export interface ComboboxOption {
  value: string;
  label: string;
  description?: ReactNode | undefined;
  /** A short value on the row's end, such as a time zone's offset. */
  meta?: ReactNode | undefined;
  icon?: IconData | undefined;
  leading?: ReactNode | undefined;
  disabled?: boolean | undefined;
}

interface CreateItem extends ComboboxOption {
  __create: true;
}

export interface HighlightProps {
  text: string;
  query: string;
}

export const Highlight = forwardRef<HTMLSpanElement, HighlightProps>(function Highlight({ text, query }, ref) {
  const q = query.trim().toLowerCase();
  if (!q) return <span ref={ref}>{text}</span>;
  const i = text.toLowerCase().indexOf(q);
  if (i < 0)
    return (
      <span ref={ref} className="text-fg-secondary group-data-disabled/item:text-fg-disabled">
        {text}
      </span>
    );
  return (
    <span ref={ref} className="text-fg-secondary group-data-disabled/item:text-fg-disabled">
      {text.slice(0, i)}
      <span className="text-fg group-data-disabled/item:text-fg-disabled">{text.slice(i, i + q.length)}</span>
      {text.slice(i + q.length)}
    </span>
  );
});
Highlight.displayName = "Highlight";

interface BaseProps extends FieldWrapProps {
  options: ComboboxOption[];
  placeholder?: string | undefined;
  size?: InputSize | undefined;
  emptyText?: ReactNode | undefined;
  loading?: boolean | undefined;
  onInputValueChange?: ((value: string) => void) | undefined;
  searchDelay?: number | undefined;
  onCreate?: ((label: string) => void) | undefined;
  createLabel?: ((label: string) => string) | undefined;
  disabled?: boolean | undefined;
  invalid?: boolean | undefined;
  id?: string | undefined;
  name?: string | undefined;
  "aria-label"?: string | undefined;
  className?: string | undefined;
  "data-force"?: string | undefined;
}
export interface SingleComboboxProps extends BaseProps {
  multiple?: false | undefined;
  value?: string | null | undefined;
  defaultValue?: string | null | undefined;
  onValueChange?: ((value: string | null) => void) | undefined;
}
export interface MultiComboboxProps extends BaseProps {
  multiple: true;
  value?: string[] | undefined;
  defaultValue?: string[] | undefined;
  onValueChange?: ((value: string[]) => void) | undefined;
}
export type ComboboxProps = SingleComboboxProps | MultiComboboxProps;

const SINGLE_END: Record<InputSize, string> = { sm: "pe-2", md: "pe-4", lg: "pe-6", xl: "pe-10" };

const CHIPS: Record<InputSize, { field: string; row: string; chevron: string; empty: string }> = {
  sm: { field: "min-h-32 p-4 pe-32", row: "h-24", chevron: "end-2 top-2", empty: "px-8" },
  md: { field: "min-h-36 p-4 pe-36", row: "h-28", chevron: "end-4 top-4", empty: "px-12" },
  lg: { field: "min-h-40 p-6 pe-36", row: "h-28", chevron: "end-6 top-6", empty: "px-12" },
  xl: { field: "min-h-48 p-8 pe-40 text-body-lg", row: "h-32", chevron: "end-10 top-10", empty: "px-14" },
};

const CHEVRON = "inline-flex size-28 shrink-0 items-center justify-center rounded-pill text-fg-tertiary transition-control hover:bg-raised-hover hover:text-fg";

function keepValueOnEscape(e: KeyboardEvent<HTMLInputElement> & { preventBaseUIHandler?: (() => void) | undefined }) {
  if (e.key === "Escape" && e.currentTarget.getAttribute("aria-expanded") !== "true") e.preventBaseUIHandler?.();
}

export const Combobox = forwardRef<HTMLInputElement, ComboboxProps>(function Combobox(props, ref) {
  const {
    options,
    placeholder,
    size = "md",
    emptyText,
    loading,
    onInputValueChange,
    searchDelay = 0,
    onCreate,
    createLabel,
    disabled,
    invalid,
    id,
    name,
    label,
    description,
    error,
    optional,
    required,
    layout,
    className,
    multiple,
    "aria-label": ariaLabel,
    "data-force": force,
  } = props;
  warnStylingClassName("Combobox", className);
  const t = useUiText();
  const field = useField();
  const fc = useFieldControl(props);
  const [query, setQuery] = useState("");
  const fieldRef = useRef<HTMLDivElement | null>(null);
  const fieldWidth = useLayoutWidth(fieldRef);
  const inDialog = useInDialog();
  const [inner, setInner] = useState<string | null | string[]>(() => props.defaultValue ?? (multiple ? [] : null));
  const current = props.value !== undefined ? props.value : inner;
  const chosenKey = (Array.isArray(current) ? current : current == null ? [] : [current]).join("\u0000");
  const seen = useRef(new Map<string, ComboboxOption>());
  const byValue = useMemo(() => {
    const chosen = new Set(chosenKey ? chosenKey.split("\u0000") : []);
    const next = new Map<string, ComboboxOption>();
    for (const [v, o] of seen.current) if (chosen.has(v)) next.set(v, o);
    for (const o of options) next.set(o.value, o);
    seen.current = next;
    return next;
  }, [options, chosenKey]);
  const { filtered, hidden } = useMemo(() => {
    const SHOWN_AT_MOST = 100;
    const q = query.trim().toLowerCase();
    const matched = q ? options.filter((o) => o.label.toLowerCase().includes(q) || o.value.toLowerCase().includes(q)) : options;
    const list: (ComboboxOption | CreateItem)[] = matched.slice(0, SHOWN_AT_MOST);
    if (onCreate && q && !options.some((o) => o.label.toLowerCase() === q))
      list.push({
        value: `__create__${query}`,
        label: query.trim(),
        __create: true,
      });
    return { filtered: list, hidden: Math.max(0, matched.length - SHOWN_AT_MOST) };
  }, [options, query, onCreate]);
  const report = useRef(onInputValueChange);
  report.current = onInputValueChange;
  const pending = useRef<ReturnType<typeof setTimeout> | null>(null);
  useEffect(() => {
    const timer = pending;
    return () => {
      if (timer.current) clearTimeout(timer.current);
    };
  }, []);
  const reportInput = (v: string) => {
    if (searchDelay <= 0) return report.current?.(v);
    if (pending.current) clearTimeout(pending.current);
    pending.current = setTimeout(() => {
      pending.current = null;
      report.current?.(v);
    }, searchDelay);
  };
  const rootValue = Array.isArray(current) ? current.flatMap((v) => byValue.get(v) ?? []) : current == null ? null : (byValue.get(current) ?? null);

  const handleChange = (v: unknown) => {
    const arr = Array.isArray(v) ? (v as (ComboboxOption | CreateItem)[]) : null;
    const created = (arr ?? [v as ComboboxOption | CreateItem | null]).find((x) => x && "__create" in x) as CreateItem | undefined;
    if (created) {
      onCreate?.(created.label);
      return;
    }
    const next = multiple ? (arr ?? []).map((x) => x.value) : ((v as ComboboxOption | null)?.value ?? null);
    if (props.value === undefined) setInner(next);
    if (multiple) (props.onValueChange as ((x: string[]) => void) | undefined)?.(next as string[]);
    else (props.onValueChange as ((x: string | null) => void) | undefined)?.(next as string | null);
  };

  const inputEl = (
    <BaseCombobox.Input
      ref={ref}
      placeholder={placeholder}
      {...(id ? { id } : {})}
      {...fc.controlProps}
      {...(ariaLabel ? { "aria-label": ariaLabel } : {})}
      {...(invalid || error ? { "aria-invalid": true } : {})}
      onKeyDown={keepValueOnEscape}
      className="min-w-0 flex-1 bg-transparent text-fg outline-none placeholder:text-fg-tertiary disabled:cursor-not-allowed disabled:text-fg-disabled"
    />
  );

  const control = (
    <BaseCombobox.Root
      items={filtered}
      filteredItems={filtered}
      value={rootValue}
      onValueChange={handleChange}
      onInputValueChange={(v: string, details: { reason: string }) => {
        // A pick writes the option's label into the field too; filtering by it would hide every other option on the next open.
        const typed = details.reason === "input-change" ? v : "";
        if (typed === query) return;
        setQuery(typed);
        reportInput(typed);
      }}
      autoHighlight
      itemToStringLabel={(o: ComboboxOption) => o?.label ?? ""}
      isItemEqualToValue={(a: ComboboxOption, b: ComboboxOption) => a?.value === b?.value}
      multiple={multiple === true}
      {...(disabled ? { disabled } : {})}
      {...(name ? { name } : {})}
    >
      {multiple ? (
        <BaseCombobox.Chips
          ref={fieldRef}
          {...(force ? { "data-force": force } : {})}
          className={cn(
            "relative flex w-full flex-wrap items-center gap-4 rounded-field material-field transition-control cursor-text",
            CHIPS[size].field,
            !(label || description || error) && className,
          )}
        >
          <BaseCombobox.Value>
            {(value: ComboboxOption[]) => (
              <>
                {value.map((o) => (
                  <BaseCombobox.Chip key={o.value} aria-label={o.label} className="outline-none">
                    <Tag className="pe-2">
                      {o.label}
                      <BaseCombobox.ChipRemove
                        aria-label={t("combobox.remove", "Remove {label}", { label: o.label })}
                        className="ms-2 inline-flex size-24 items-center justify-center rounded-pill text-fg-tertiary transition-control hover:bg-fill-2 hover:text-fg"
                      >
                        <Icon icon={icons.close} size="xs" />
                      </BaseCombobox.ChipRemove>
                    </Tag>
                  </BaseCombobox.Chip>
                ))}
                <span className={cn("flex min-w-64 flex-1 basis-64 items-center", CHIPS[size].row, value.length === 0 ? CHIPS[size].empty : "px-8")}>
                  {inputEl}
                </span>
                <BaseCombobox.Trigger aria-label={t("combobox.showOptions", "Show options")} className={cn(CHEVRON, "absolute", CHIPS[size].chevron)}>
                  <Icon icon={icons.chevronDown} size="sm" />
                </BaseCombobox.Trigger>
              </>
            )}
          </BaseCombobox.Value>
        </BaseCombobox.Chips>
      ) : (
        <BaseCombobox.InputGroup
          ref={fieldRef}
          {...(force ? { "data-force": force } : {})}
          className={cn(
            "relative flex w-full min-w-0 items-center rounded-pill material-field transition-control cursor-text",
            KAESO_COMBOBOX_VARIANTS.size[size].classes,
            SINGLE_END[size],
            !(label || description || error) && className,
          )}
        >
          {inputEl}
          <BaseCombobox.Trigger aria-label={t("combobox.showOptions", "Show options")} className={CHEVRON}>
            <Icon icon={icons.chevronDown} size="sm" />
          </BaseCombobox.Trigger>
        </BaseCombobox.InputGroup>
      )}
      <BaseCombobox.Portal container={usePortalContainer()}>
        <BaseCombobox.Positioner
          anchor={fieldRef}
          positionMethod="fixed"
          collisionBoundary={pageBoundary()}
          align="start"
          sideOffset={6}
          collisionPadding={8}
          className="z-50 outline-none"
        >
          <BaseCombobox.Popup data-phone-layer="" className={cn(MENU_POPUP, "relative min-w-anchor overflow-hidden")} style={listStyle(fieldWidth, inDialog)}>
            {loading && (
              <span aria-hidden className="absolute inset-x-16 top-0 h-2 overflow-hidden rounded-pill show-after-delay reduced:hidden">
                <span className="block h-full w-1/3 animate-indeterminate rounded-pill bg-fg-tertiary" />
              </span>
            )}
            <BaseCombobox.Status className="sr-only">{loading ? t("combobox.loadingResults", "Loading results") : ""}</BaseCombobox.Status>
            <BaseCombobox.Empty className="flex h-34 items-center px-10 text-body text-fg-secondary empty:hidden">
              {loading
                ? t("combobox.loading", "Loading…")
                : (emptyText ??
                  (query.trim() ? t("combobox.noMatch", "No results for “{query}”", { query: query.trim() }) : t("combobox.noResults", "No results")))}
            </BaseCombobox.Empty>
            <BaseCombobox.List
              ref={scrollEdges}
              className="-m-6 flex min-h-0 flex-col overflow-y-auto overscroll-contain p-6 outline-none scroll-more scrollbar-quiet"
            >
              {(o: ComboboxOption | CreateItem) => (
                <BaseCombobox.Item key={o.value} value={o} {...(o.disabled ? { disabled: true } : {})} className={MENU_ITEM}>
                  {"__create" in o ? (
                    <>
                      <Icon icon={icons.add} size="sm" className={MENU_ICON} />
                      <span className="min-w-0 flex-1 truncate">
                        {createLabel ? createLabel(o.label) : t("combobox.add", "Add “{label}”", { label: o.label })}
                      </span>
                    </>
                  ) : (
                    <>
                      {o.leading}
                      {o.icon && <Icon icon={o.icon} size="sm" className={MENU_ICON} />}
                      <span className={cn("flex min-w-0 flex-1 flex-col", o.description && "gap-2 py-8")}>
                        <span className="truncate">
                          <Highlight text={o.label} query={query} />
                        </span>
                        {o.description && <span className="text-small font-regular text-fg-secondary">{o.description}</span>}
                      </span>
                      {o.meta && <span className={cn("shrink-0 text-small font-regular text-fg-tertiary", figures(o.meta))}>{o.meta}</span>}
                      <BaseCombobox.ItemIndicator
                        keepMounted
                        className={cn(
                          "size-16 shrink-0 items-center justify-center text-fg opacity-0 data-selected:opacity-100",
                          chosenKey ? "flex" : "hidden",
                        )}
                      >
                        <Icon icon={icons.check} size="sm" />
                      </BaseCombobox.ItemIndicator>
                    </>
                  )}
                </BaseCombobox.Item>
              )}
            </BaseCombobox.List>
            {hidden > 0 && (
              <div className="flex h-28 shrink-0 items-center px-10 text-caption font-medium text-fg-tertiary">
                {t("combobox.more", "{count, plural, one {# more; type to narrow it down} other {# more; type to narrow them down}}", { count: hidden })}
              </div>
            )}
          </BaseCombobox.Popup>
        </BaseCombobox.Positioner>
      </BaseCombobox.Portal>
    </BaseCombobox.Root>
  );
  if (field) return control;
  return withField(
    {
      label,
      description,
      error,
      optional,
      required,
      layout,
      id: fc.wrapId ?? id,
      disabled,
      className,
    },
    control,
  );
});
Combobox.displayName = "Combobox";

export const KAESO_AUTOCOMPLETE_VARIANTS = { size: KAESO_COMBOBOX_VARIANTS.size } as const;
export const KAESO_AUTOCOMPLETE_DEFAULT_VARIANTS = { size: "md" } as const;

export interface AutocompleteProps extends FieldWrapProps {
  suggestions: string[];
  value?: string | undefined;
  defaultValue?: string | undefined;
  onValueChange?: ((value: string) => void) | undefined;
  placeholder?: string | undefined;
  size?: InputSize | undefined;
  disabled?: boolean | undefined;
  id?: string | undefined;
  name?: string | undefined;
  leadingIcon?: IconData | undefined;
  "aria-label"?: string | undefined;
  className?: string | undefined;
  "data-force"?: string | undefined;
}

export const Autocomplete = forwardRef<HTMLInputElement, AutocompleteProps>(function Autocomplete(props, ref) {
  const {
    suggestions,
    value,
    defaultValue,
    onValueChange,
    placeholder,
    size = "md",
    disabled,
    id,
    name,
    leadingIcon,
    label,
    description,
    error,
    optional,
    required,
    layout,
    className,
    "aria-label": ariaLabel,
    "data-force": force,
  } = props;
  const field = useField();
  const fc = useFieldControl(props);
  const [query, setQuery] = useState(defaultValue ?? "");
  const fieldRef = useRef<HTMLDivElement | null>(null);
  const fieldWidth = useLayoutWidth(fieldRef);
  const inDialog = useInDialog();
  const current = value ?? query;
  const control = (
    <BaseAutocomplete.Root
      items={suggestions}
      {...(value !== undefined ? { value } : {})}
      {...(defaultValue !== undefined ? { defaultValue } : {})}
      onValueChange={(v: string) => {
        setQuery(v);
        onValueChange?.(v);
      }}
      {...(disabled ? { disabled } : {})}
      {...(name ? { name } : {})}
    >
      <BaseAutocomplete.InputGroup
        ref={fieldRef}
        {...(force ? { "data-force": force } : {})}
        className={cn(
          "relative flex w-full min-w-0 items-center rounded-pill material-field transition-control cursor-text",
          KAESO_AUTOCOMPLETE_VARIANTS.size[size].classes,
          leadingIcon && LEADING[size],
          !(label || description || error) && className,
        )}
      >
        {leadingIcon && <Icon icon={leadingIcon} size={INPUT_ICON_SIZE[size]} className="text-fg-tertiary" />}
        <BaseAutocomplete.Input
          ref={ref}
          placeholder={placeholder}
          {...(id ? { id } : {})}
          {...fc.controlProps}
          {...(ariaLabel ? { "aria-label": ariaLabel } : {})}
          onKeyDown={keepValueOnEscape}
          className="min-w-0 flex-1 bg-transparent text-fg outline-none placeholder:text-fg-tertiary disabled:text-fg-disabled"
        />
      </BaseAutocomplete.InputGroup>
      <BaseAutocomplete.Portal container={usePortalContainer()}>
        <BaseAutocomplete.Positioner
          anchor={fieldRef}
          positionMethod="fixed"
          collisionBoundary={pageBoundary()}
          align="start"
          sideOffset={6}
          collisionPadding={8}
          className="z-50 outline-none"
        >
          <BaseAutocomplete.Popup
            data-phone-layer=""
            className={cn(MENU_POPUP, "min-w-anchor overflow-hidden data-empty:hidden")}
            style={listStyle(fieldWidth, inDialog)}
          >
            <BaseAutocomplete.List
              ref={scrollEdges}
              className="-m-6 flex min-h-0 flex-col overflow-y-auto overscroll-contain p-6 outline-none scroll-more scrollbar-quiet"
            >
              {(s: string) => (
                <BaseAutocomplete.Item key={s} value={s} className={MENU_ITEM}>
                  <span className="truncate">
                    <Highlight text={s} query={current} />
                  </span>
                </BaseAutocomplete.Item>
              )}
            </BaseAutocomplete.List>
          </BaseAutocomplete.Popup>
        </BaseAutocomplete.Positioner>
      </BaseAutocomplete.Portal>
    </BaseAutocomplete.Root>
  );
  if (field) return control;
  return withField(
    {
      label,
      description,
      error,
      optional,
      required,
      layout,
      id: fc.wrapId ?? id,
      disabled,
      className,
    },
    control,
  );
});
Autocomplete.displayName = "Autocomplete";
