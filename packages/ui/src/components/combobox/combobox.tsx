import { pageBoundary, usePortalContainer } from "../../utils/portal-context.js";
import { Fragment, forwardRef, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { Combobox as BaseCombobox } from "@base-ui/react/combobox";
import { Autocomplete as BaseAutocomplete } from "@base-ui/react/autocomplete";
import { cn } from "../../utils/cn.js";
import { figures } from "../../utils/figures.js";
import { warnStylingClassName } from "../../utils/dev.js";
import { useFieldControl, type FieldWrapProps } from "../field/use-field-control.js";
import { Icon, type IconData } from "../icon/icon.js";
import { icons } from "../../icons/vocabulary.js";
import { END_BUTTON, INPUT_ICON_SIZE, KAESO_INPUT_GROUP_VARIANTS, type InputSize } from "../input/sizes.js";
import { CHIP_FIELD, CHIP_ROWS, chipClass, chipCross } from "../input/chip.js";
import { MENU_ICON, MENU_ITEM, MENU_POPUP } from "../menu/styles.js";
import { Spinner, useDelayedLoading } from "../loader/loader.js";
import { Tooltip } from "../tooltip/tooltip.js";
import { TruncatedText } from "../text/truncated.js";
import { marksIn, searchFor, type Mark, type Search } from "../command-palette/find.js";
import { resultsOf, type Results } from "./results.js";

import { scrollEdges } from "../../hooks/scroll-edges.js";
import { listStyle, useLayoutWidth } from "../../hooks/use-layout-width.js";
import { isCut } from "../../hooks/use-truncated.js";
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
      description: "40px: for older code only",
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

// The letters that were typed at full strength, the rest a step back: by colour alone, or a name would move with every letter.
const Marked = forwardRef<HTMLSpanElement, { text: string; marks: readonly Mark[] }>(function Marked({ text, marks }, ref) {
  let at = 0;
  return (
    <span ref={ref} className="text-fg-secondary group-data-disabled/item:text-fg-disabled">
      {marks.map(([start, end]) => {
        const before = text.slice(at, start);
        at = end;
        return (
          <Fragment key={start}>
            {before}
            <span className="text-fg group-data-disabled/item:text-fg-disabled">{text.slice(start, end)}</span>
          </Fragment>
        );
      })}
      {text.slice(at)}
    </span>
  );
});
Marked.displayName = "Marked";

export const Highlight = forwardRef<HTMLSpanElement, HighlightProps>(function Highlight({ text, query }, ref) {
  const marks = query.trim() ? marksIn({ label: text }, searchFor(query)) : [];
  // Found by something else the row says, or by letters far apart: nothing in it is worth more than the rest.
  return marks.length ? <Marked ref={ref} text={text} marks={marks} /> : <span ref={ref}>{text}</span>;
});
Highlight.displayName = "Highlight";

const found = (text: string, search: Search | null) => (search ? <Marked text={text} marks={marksIn({ label: text }, search)} /> : text);

interface BaseProps extends FieldWrapProps {
  options: ComboboxOption[];
  placeholder?: string | undefined;
  size?: InputSize | undefined;
  leadingIcon?: IconData | undefined;
  emptyText?: ReactNode | undefined;
  loading?: boolean | undefined;
  onInputValueChange?: ((value: string) => void) | undefined;
  searchDelay?: number | undefined;
  onCreate?: ((label: string) => void) | undefined;
  createLabel?: ((label: string) => string) | undefined;
  disabled?: boolean | undefined;
  disabledReason?: string | undefined;
  readOnly?: boolean | undefined;
  busy?: boolean | "quiet" | undefined;
  invalid?: boolean | undefined;
  id?: string | undefined;
  name?: string | undefined;
  "aria-label"?: string | undefined;
  className?: string | undefined;
  "data-force"?: string | undefined;
}
export interface SingleComboboxProps extends BaseProps {
  multiple?: false | undefined;
  freeText?: false | undefined;
  clearable?: boolean | undefined;
  value?: string | null | undefined;
  defaultValue?: string | null | undefined;
  onValueChange?: ((value: string | null) => void) | undefined;
}
export interface MultiComboboxProps extends BaseProps {
  multiple: true;
  freeText?: false | undefined;
  clearable?: undefined;
  value?: string[] | undefined;
  defaultValue?: string[] | undefined;
  onValueChange?: ((value: string[]) => void) | undefined;
}
export interface FreeTextComboboxProps extends BaseProps {
  freeText: true;
  multiple?: false | undefined;
  clearable?: undefined;
  value?: string | undefined;
  defaultValue?: string | undefined;
  onValueChange?: ((value: string) => void) | undefined;
}
export type ComboboxProps = SingleComboboxProps | MultiComboboxProps | FreeTextComboboxProps;

const START: Record<InputSize, string> = { sm: "ps-10", md: "ps-14", lg: "ps-14", xl: "ps-20" };
const END: Record<InputSize, string> = { sm: "pe-2", md: "pe-4", lg: "pe-6", xl: "pe-10" };

const CHIPS: Record<InputSize, { end: string; icon: string }> = {
  sm: { end: "end-2", icon: "" },
  md: { end: "end-4", icon: "ps-10" },
  lg: { end: "end-6", icon: "ps-10" },
  xl: { end: "end-10", icon: "ps-12" },
};

export const Combobox = forwardRef<HTMLInputElement, ComboboxProps>(function Combobox(props, ref) {
  const {
    options,
    placeholder,
    size = "md",
    leadingIcon,
    emptyText,
    loading,
    onInputValueChange,
    searchDelay = 0,
    onCreate,
    createLabel,
    readOnly = false,
    busy = false,
    invalid,
    id,
    name,
    label,
    error,
    optional,
    className,
    multiple = false,
    freeText = false,
    clearable = !!optional,
    "aria-label": ariaLabel,
    "data-force": force,
  } = props;
  warnStylingClassName("Combobox", className);
  const t = useUiText();
  // Disabled with a reason it stays in the tab order, so the reason can be read.
  const fc = useFieldControl(props);
  const { disabled, reason } = fc;
  const read = readOnly && !disabled;
  const still = read || !!busy || !!reason;
  const spinning = useDelayedLoading(busy === true);
  const single = !multiple && !freeText;
  const input = useRef<HTMLInputElement | null>(null);
  const setInput = useCallback(
    (el: HTMLInputElement | null) => {
      input.current = el;
      if (typeof ref === "function") ref(el);
      else if (ref) ref.current = el;
    },
    [ref],
  );
  const fieldRef = useRef<HTMLDivElement | null>(null);
  const [atEnd, setAtEnd] = useState(false);
  const setField = useCallback((el: HTMLDivElement | null) => {
    fieldRef.current = el;
    if (el) setAtEnd(!!el.closest("[data-line-end]"));
  }, []);
  const fieldWidth = useLayoutWidth(fieldRef);
  const inDialog = useInDialog();

  const [inner, setInner] = useState<string | null | string[]>(() => props.defaultValue ?? (multiple ? [] : freeText ? "" : null));
  const current = props.value !== undefined ? props.value : inner;
  const chosenKey = freeText ? "" : (Array.isArray(current) ? current : current == null ? [] : [current]).join("\u0000");
  const seen = useRef(new Map<string, ComboboxOption>());
  const byValue = useMemo(() => {
    const chosen = new Set(chosenKey ? chosenKey.split("\u0000") : []);
    const next = new Map<string, ComboboxOption>();
    for (const [v, o] of seen.current) if (chosen.has(v)) next.set(v, o);
    for (const o of options) next.set(o.value, o);
    seen.current = next;
    return next;
  }, [options, chosenKey]);
  const chosen = Array.isArray(current) ? current.flatMap((v) => byValue.get(v) ?? []) : null;
  const picked = single && typeof current === "string" ? (byValue.get(current) ?? null) : null;

  // What is typed until something is chosen or the field is left; without it the field says what is chosen.
  const [typed, setTyped] = useState<string | null>(null);
  const [knownKey, setKnownKey] = useState(chosenKey);
  if (knownKey !== chosenKey) {
    setKnownKey(chosenKey);
    if (typed === "") setTyped(null);
  }
  const own = freeText ? String(current ?? "") : (picked?.label ?? "");
  const text = freeText ? own : (typed ?? own);
  const query = typed ?? "";
  const [open, setOpen] = useState(false);
  const results = useMemo(() => resultsOf(options, query, picked), [options, query, picked]);
  // A list that closes keeps the rows it had: a pick ends the search, and every other option would flash up on its way out.
  const [leaving, setLeaving] = useState<Results | null>(null);
  const { shown, hidden, search } = leaving ?? results;
  const items = useMemo(() => {
    const q = query.trim();
    if (!onCreate || !q || options.some((o) => o.label.toLowerCase() === q.toLowerCase())) return shown;
    return [...shown, { value: `__create__${query}`, label: q, __create: true } satisfies CreateItem];
  }, [shown, options, query, onCreate]);

  const report = useRef(onInputValueChange);
  report.current = onInputValueChange;
  const pending = useRef<ReturnType<typeof setTimeout> | null>(null);
  useEffect(() => {
    const timer = pending;
    return () => {
      if (timer.current) clearTimeout(timer.current);
    };
  }, []);
  const asked = useRef("");
  const ask = (v: string) => {
    if (v === asked.current) return;
    asked.current = v;
    if (searchDelay <= 0) return report.current?.(v);
    if (pending.current) clearTimeout(pending.current);
    pending.current = setTimeout(() => {
      pending.current = null;
      report.current?.(v);
    }, searchDelay);
  };

  const change = (next: string | null | string[]) => {
    if (still) return;
    if (props.value === undefined) setInner(next);
    (props.onValueChange as ((value: unknown) => void) | undefined)?.(next);
  };
  const choose = (v: unknown) => {
    const all = (Array.isArray(v) ? v : v ? [v] : []) as (ComboboxOption | CreateItem)[];
    const created = all.find((x) => "__create" in x);
    if (created) onCreate?.(created.label);
    else change(multiple ? all.map((x) => x.value) : (all[0]?.value ?? null));
  };
  const write = (v: string, details: { reason: string; cancel: () => void }) => {
    if (still) return details.cancel();
    const typing = details.reason === "input-change";
    setTyped(typing || (details.reason === "input-clear" && !freeText) ? v : null);
    ask(typing ? v : "");
    if (freeText) change(v);
  };

  // A chosen name is looked at or replaced, hardly ever written on: what is typed after opening the list, or on a closed one, stands
  // in its place. A press puts the cursor somewhere after it has opened the list, so there the whole name is marked with the click.
  const pressed = useRef(false);
  const markAll = () => {
    if (single && picked && document.activeElement === input.current) input.current?.select();
  };
  const replaceChosen = () => {
    const el = input.current;
    if (el && !open && typed === null && !still && el.selectionStart === el.value.length) markAll();
  };
  const openChange = (next: boolean, details: { reason: string; event: Event; cancel: () => void }) => {
    if (next && still) return details.cancel();
    setOpen(next);
    setLeaving(next ? null : results);
    if (!next || details.reason === "input-change") return;
    pressed.current = /mouse|pointer|click/.test(details.event.type);
    markAll();
  };

  const [cut, setCut] = useState(false);
  useLayoutEffect(() => {
    setCut(!!picked && !!input.current && isCut(input.current));
  }, [picked, text, fieldWidth]);
  const tip = reason ? (label ? "" : reason) : cut ? (picked?.label ?? "") : "";

  const inputEl = (
    <Tooltip content={tip} disabled={!tip || open}>
      <BaseCombobox.Input
        ref={setInput}
        placeholder={placeholder}
        {...(id ? { id } : {})}
        {...fc.controlProps}
        {...(ariaLabel ? { "aria-label": ariaLabel } : {})}
        {...(invalid || error ? { "aria-invalid": true } : {})}
        {...(reason ? { "aria-disabled": true, inputMode: "none" as const } : {})}
        {...(busy ? { "aria-busy": true } : {})}
        onKeyDown={(e: KeyboardEvent<HTMLInputElement> & { preventBaseUIHandler?: (() => void) | undefined }) => {
          // Base UI empties a closed field with Escape, which here gives up the search and never the choice.
          if (e.key === "Escape" && !open) e.preventBaseUIHandler?.();
          // Enter takes the row it stands on, also with Cmd or Ctrl; the form would save what was chosen before it.
          if (e.key === "Enter" && open && (e.currentTarget.getAttribute("aria-activedescendant") || (typed && !freeText))) e.stopPropagation();
          if (e.key.length === 1 && e.key !== " " && !e.ctrlKey && !e.metaKey && !e.altKey) replaceChosen();
        }}
        onPaste={() => replaceChosen()}
        onBlur={() => !open && setTyped(null)}
        className={cn(
          "min-w-0 flex-1 bg-transparent text-ellipsis text-fg outline-none placeholder:text-fg-tertiary disabled:cursor-not-allowed disabled:text-fg-disabled",
          reason && "cursor-not-allowed text-fg-disabled",
          busy && "cursor-progress",
        )}
      />
    </Tooltip>
  );

  // In a form the magnifier says that one can type here; in a bar it would read as one more search of the list under it. What is chosen
  // shows its own picture in that place. A list that begins empty and only takes what one adds has nothing to search.
  const picture = picked && (picked.leading ?? (picked.icon && <Icon icon={picked.icon} size={INPUT_ICON_SIZE[size]} className="text-fg-secondary" />));
  const untouched = !read && !freeText && size !== "sm" && !chosenKey && (options.length > 0 || !onCreate);
  const startIcon = leadingIcon ?? (picture || untouched ? icons.search : undefined);
  const start = picture && typed === null ? picture : startIcon && <Icon icon={startIcon} size={INPUT_ICON_SIZE[size]} className="text-fg-tertiary" />;

  const endClass = cn(END_BUTTON, multiple && ["absolute top-1/2 -translate-y-1/2", CHIPS[size].end]);
  const suggests = !freeText || options.length > 0;
  const end =
    read || !suggests ? null : spinning ? (
      <span className={endClass}>
        <Spinner size="sm" />
      </span>
    ) : single && clearable && current !== null && !disabled ? (
      <button
        type="button"
        tabIndex={-1}
        aria-label={t("combobox.clear", "Clear")}
        className={endClass}
        onMouseDown={(e) => e.preventDefault()}
        onClick={() => {
          setTyped(null);
          ask("");
          change(null);
          input.current?.focus();
        }}
      >
        <Icon icon={icons.close} size="sm" />
      </button>
    ) : (
      <BaseCombobox.Trigger aria-label={t("combobox.showOptions", "Show options")} disabled={!!reason} className={endClass}>
        <Icon icon={icons.chevronDown} size="sm" />
      </BaseCombobox.Trigger>
    );

  const group = {
    ref: setField,
    ...(force ? { "data-force": force } : {}),
    ...(reason ? { "data-disabled": "" } : {}),
    onClick: () => {
      if (pressed.current && input.current?.selectionStart === input.current?.selectionEnd) markAll();
      pressed.current = false;
    },
  };
  const groupClass = cn(
    "relative flex w-full min-w-0 items-center material-field field-reach tap-target transition-control cursor-text",
    disabled && "cursor-not-allowed",
    fc.className,
  );
  const held = read || disabled;

  const parts = (
    <>
      {chosen ? (
        <BaseCombobox.Chips {...group} className={cn(groupClass, CHIP_ROWS, "rounded-field", CHIP_FIELD[size].field, end && "pe-36")}>
          {chosen.map((o) => (
            <BaseCombobox.Chip
              key={o.value}
              aria-label={o.label}
              // Said of the field itself; a chip has no role that may carry it.
              aria-readonly={undefined}
              className={cn(chipClass(size, !!held), "focus-ring-inset")}
            >
              <TruncatedText>{o.label}</TruncatedText>
              {!held && (
                <BaseCombobox.ChipRemove aria-label={t("combobox.remove", "Remove {label}", { label: o.label })} className={chipCross(size)}>
                  <Icon icon={icons.close} size="xs" />
                </BaseCombobox.ChipRemove>
              )}
            </BaseCombobox.Chip>
          ))}
          <span
            className={cn(
              "flex flex-1 items-center gap-8",
              CHIP_FIELD[size].row,
              // What can't be typed into needs no line of its own under the chips.
              chosen.length ? (held ? "min-w-0" : "min-w-64 basis-64 px-8") : ["min-w-0", CHIP_FIELD[size].empty],
              !chosen.length && start && CHIPS[size].icon,
            )}
          >
            {!chosen.length && start}
            {inputEl}
          </span>
          {end}
        </BaseCombobox.Chips>
      ) : (
        <BaseCombobox.InputGroup
          {...group}
          className={cn(groupClass, "rounded-pill", KAESO_COMBOBOX_VARIANTS.size[size].classes, start && START[size], end && END[size])}
        >
          {start}
          {inputEl}
          {end}
        </BaseCombobox.InputGroup>
      )}
      <BaseCombobox.Portal container={usePortalContainer()}>
        <BaseCombobox.Positioner
          anchor={fieldRef}
          positionMethod="fixed"
          collisionBoundary={pageBoundary()}
          align={atEnd ? "end" : "start"}
          sideOffset={6}
          collisionPadding={8}
          className="z-50 outline-none"
        >
          <BaseCombobox.Popup
            data-phone-layer=""
            className={cn(MENU_POPUP, "relative min-w-anchor overflow-hidden", freeText && "data-empty:hidden")}
            style={listStyle(fieldWidth, inDialog)}
          >
            {loading && (
              <span aria-hidden className="absolute inset-x-16 top-0 h-2 overflow-hidden rounded-pill show-after-delay reduced:hidden">
                <span className="block h-full w-1/3 animate-indeterminate rounded-pill bg-fg-tertiary" />
              </span>
            )}
            <BaseCombobox.Status className="sr-only">{loading ? t("combobox.loadingResults", "Loading results") : ""}</BaseCombobox.Status>
            {!freeText && (
              <BaseCombobox.Empty className="flex h-34 items-center px-10 text-body text-fg-secondary empty:hidden">
                {loading
                  ? t("combobox.loading", "Loading…")
                  : (emptyText ??
                    (query.trim() ? t("combobox.noMatch", "No results for “{query}”", { query: query.trim() }) : t("combobox.noResults", "No results")))}
              </BaseCombobox.Empty>
            )}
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
                        <span className="truncate">{found(o.label, search)}</span>
                        {o.description && (
                          <span className="text-small font-regular text-fg-secondary">
                            {typeof o.description === "string" ? found(o.description, search) : o.description}
                          </span>
                        )}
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
    </>
  );
  const root = {
    onOpenChange: openChange,
    onOpenChangeComplete: (now: boolean) => {
      if (now) return;
      setLeaving(null);
      if (freeText) setTyped(null);
    },
    ...(disabled && !reason ? { disabled } : {}),
    ...(read ? { readOnly: true } : {}),
    ...(name ? { name } : {}),
  };
  const control = freeText ? (
    <BaseAutocomplete.Root
      {...root}
      items={items}
      filter={null}
      openOnInputClick
      value={text}
      onValueChange={write}
      itemToStringValue={(o: ComboboxOption) => o.value}
    >
      {parts}
    </BaseAutocomplete.Root>
  ) : (
    <BaseCombobox.Root
      {...root}
      items={items}
      filteredItems={items}
      value={chosen ?? picked}
      onValueChange={choose}
      inputValue={text}
      onInputValueChange={write}
      autoHighlight
      itemToStringLabel={(o: ComboboxOption) => o?.label ?? ""}
      isItemEqualToValue={(a: ComboboxOption, b: ComboboxOption) => a?.value === b?.value}
      multiple={multiple}
    >
      {parts}
    </BaseCombobox.Root>
  );
  return fc.wrap(control);
});
Combobox.displayName = "Combobox";

/** @deprecated The next minor release removes it; a `Combobox` has `KAESO_COMBOBOX_VARIANTS`. */
export const KAESO_AUTOCOMPLETE_VARIANTS = { size: KAESO_COMBOBOX_VARIANTS.size } as const;
/** @deprecated The next minor release removes it; a `Combobox` has `KAESO_COMBOBOX_DEFAULT_VARIANTS`. */
export const KAESO_AUTOCOMPLETE_DEFAULT_VARIANTS = { size: "md" } as const;

/** @deprecated The next minor release removes it with `Autocomplete`; `ComboboxProps`. */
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

/** @deprecated The next minor release removes it; `<Combobox freeText options={…}>` is the same field. */
export const Autocomplete = forwardRef<HTMLInputElement, AutocompleteProps>(function Autocomplete({ suggestions, ...props }, ref) {
  const options = useMemo(() => suggestions.map((value) => ({ value, label: value })), [suggestions]);
  return <Combobox ref={ref} freeText options={options} {...props} />;
});
Autocomplete.displayName = "Autocomplete";
