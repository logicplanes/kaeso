import { forwardRef, useMemo, useRef, useState, type Ref } from "react";
import { cn } from "../../utils/cn.js";
import { mergeRefs } from "../../utils/merge-refs.js";
import { icons } from "../../icons/vocabulary.js";
import { useLocale, useUiText } from "../../i18n/context.js";
import { LateList } from "../command-list/late-list.js";
import type { CommandListGroup } from "../command-list/command-list.js";
import { PickerPopover, PickerTrigger } from "../command-list/picker-popover.js";
import { useFieldControl, type FieldWrapProps } from "../field/use-field-control.js";
import { Icon } from "../icon/icon.js";
import { END_BUTTON } from "../input/sizes.js";
import { Select, type SelectOption } from "../select/select.js";
import { providerName } from "./identity.js";
import { providerEntries, providerMark, providerScore, type ProviderEntry, type ProviderPickerOption } from "./provider-options.js";
import { ProviderTiles, SEARCH_ABOVE } from "./provider-tiles.js";

export type { ProviderPickerOption } from "./provider-options.js";

export const KAESO_PROVIDER_PICKER_VARIANTS = {
  appearance: {
    list: { classes: "", description: "A search field over every provider, always open: a dialog step (default)" },
    select: { classes: "", description: "A pill that opens the list, with a search once there are more than nine: forms and toolbars" },
    grid: { classes: "", description: "Tiles with each provider's mark, connected ones first: the first step of a dialog" },
  },
} as const;
export const KAESO_PROVIDER_PICKER_DEFAULT_VARIANTS = { appearance: "list" } as const;

export interface ProviderPickerProps extends FieldWrapProps {
  providers: ProviderPickerOption[];
  value?: string | null | undefined;
  onValueChange?: ((id: string | null) => void) | undefined;
  onChoose?: ((id: string) => void) | undefined;
  appearance?: keyof typeof KAESO_PROVIDER_PICKER_VARIANTS.appearance | undefined;
  ordered?: boolean | undefined;
  allLabel?: string | undefined;
  placeholder?: string | undefined;
  size?: "sm" | "md" | undefined;
  fullWidth?: boolean | undefined;
  disabled?: boolean | undefined;
  disabledReason?: string | undefined;
  readOnly?: boolean | undefined;
  loading?: boolean | undefined;
  autoFocus?: boolean | undefined;
  "aria-label"?: string | undefined;
  className?: string | undefined;
  "data-force"?: string | undefined;
}

const ALL = "";
const CROSS = { sm: "end-2", md: "end-4" } as const;

function useProviderSections(providers: ProviderPickerOption[], ordered: boolean | undefined) {
  const t = useUiText();
  const locale = useLocale();
  return useMemo(() => {
    const { connected, rest } = providerEntries(providers, ordered, locale);
    return connected.length && rest.length
      ? [
          { id: "connected", label: t("providerPicker.connected", "Connected"), entries: connected },
          { id: "other", label: t("providerPicker.other", "Other providers"), entries: rest },
        ]
      : [{ id: "providers", label: undefined, entries: [...connected, ...rest] }];
  }, [providers, ordered, t, locale]);
}

const listItem = ({ option, label, keywords }: ProviderEntry) => ({
  value: option.id,
  label,
  keywords,
  leading: providerMark(option),
  ...(option.hint !== undefined ? { meta: option.hint } : {}),
  ...(option.disabled ? { disabled: true } : {}),
});

export function useProviderGroups(providers: ProviderPickerOption[], allLabel?: string | undefined, ordered?: boolean | undefined): CommandListGroup[] {
  const sections = useProviderSections(providers, ordered);
  return useMemo(
    () => [
      ...(allLabel ? [{ id: "all", items: [{ value: ALL, label: allLabel }] }] : []),
      ...sections.map(({ id, label, entries }) => ({ id, label, items: entries.map(listItem) })),
    ],
    [sections, allLabel],
  );
}

/** The field where there are few enough to see at once: a list to choose from, without a search. */
const FewProviders = forwardRef<HTMLButtonElement, ProviderPickerProps>(function FewProviders(
  { providers, value, onValueChange, onChoose: _choose, appearance: _appearance, ordered, allLabel, placeholder, autoFocus: _focus, ...field },
  ref,
) {
  const t = useUiText();
  const sections = useProviderSections(providers, ordered);
  const options: SelectOption[] = sections.flatMap(({ label, entries }) =>
    entries.map((e) => ({
      value: e.option.id,
      label: e.label,
      leading: providerMark(e.option),
      ...(label ? { group: label } : {}),
      ...(e.option.hint !== undefined ? { description: e.option.hint } : {}),
      ...(e.option.disabled ? { disabled: true } : {}),
    })),
  );
  return (
    <Select
      ref={ref}
      {...field}
      placeholder={placeholder ?? t("providerPicker.choose", "Choose a provider")}
      value={value ?? (allLabel ? ALL : null)}
      onValueChange={(id) => onValueChange?.(id === ALL ? null : id)}
      options={allLabel ? [{ value: ALL, label: allLabel }, ...options] : options}
    />
  );
});
FewProviders.displayName = "FewProviders";

const Picker = forwardRef<HTMLElement, ProviderPickerProps>(function Picker(props, ref) {
  const {
    providers,
    value,
    onValueChange,
    onChoose,
    appearance = "list",
    ordered,
    allLabel,
    placeholder,
    size = "md",
    fullWidth,
    readOnly,
    loading,
    autoFocus,
    "aria-label": ariaLabel,
    "data-force": force,
    label,
  } = props;
  const t = useUiText();
  const fc = useFieldControl(props);
  const { disabled } = fc;
  const [open, setOpen] = useState(false);
  const trigger = useRef<HTMLButtonElement | null>(null);
  const triggerRefs = useMemo(() => mergeRefs(trigger, ref as Ref<HTMLButtonElement>), [ref]);
  const offered = useMemo(
    () => (disabled && appearance === "list" ? providers.map((p) => ({ ...p, disabled: true })) : providers),
    [providers, disabled, appearance],
  );
  const groups = useProviderGroups(offered, appearance === "select" ? allLabel : undefined, ordered);
  const listLabel = ariaLabel ?? (typeof label === "string" ? label : t("providerPicker.providers", "Providers"));
  const search = placeholder ?? t("providerPicker.search", "Search providers");
  if (appearance === "grid")
    return fc.wrap(
      <ProviderTiles
        ref={ref as Ref<HTMLDivElement>}
        {...{ providers, ordered, disabled, value, onValueChange, onChoose, autoFocus }}
        label={listLabel}
        placeholder={search}
        controlProps={fc.controlProps}
        className={fc.className}
      />,
    );
  const list = (height?: "inline") => (
    <LateList
      groups={groups}
      aria-label={listLabel}
      value={value ?? (allLabel ? ALL : null)}
      match={(item, query) => providerScore(item, query, providers.find((p) => p.id === item.value) ?? { id: "" })}
      onSelect={(id) => {
        onValueChange?.(id === ALL ? null : id);
        setOpen(false);
      }}
      placeholder={search}
      emptyText={t("providerPicker.noMatch", "No providers match")}
      {...(height ? { height } : {})}
      {...(autoFocus || appearance === "select" ? { autoFocus: true } : {})}
      {...(height && force ? { "data-force": force } : {})}
      {...(height && fc.className ? { className: fc.className } : {})}
      {...(height ? { ref: ref as Ref<HTMLInputElement> } : {})}
    />
  );
  if (appearance === "list") return fc.wrap(list("inline"));
  const chosen = providers.find((p) => p.id === value);
  const clears = !!allLabel && !!chosen && !disabled && !readOnly && !loading;
  return fc.wrap(
    <span className={cn("relative min-w-0", fullWidth ? "flex w-full" : "inline-flex max-w-full", fc.className)}>
      <PickerPopover
        title={listLabel}
        width={fullWidth ? "field" : "sm"}
        open={open}
        onOpenChange={setOpen}
        trigger={
          <PickerTrigger
            ref={triggerRefs}
            size={size}
            {...fc.controlProps}
            {...(ariaLabel ? { "aria-label": ariaLabel } : {})}
            {...(disabled ? { disabled } : {})}
            {...(fc.reason ? { disabledReason: fc.reason } : {})}
            {...{ readOnly, loading }}
            fullWidth
            arrow={!clears}
            {...(force ? { "data-force": force } : {})}
            placeholder={placeholder ?? t("providerPicker.choose", "Choose a provider")}
          >
            {chosen ? (
              <span className="flex min-w-0 items-center gap-8">
                {providerMark(chosen)}
                <span className="min-w-0 truncate">{providerName(chosen.id, chosen.name)}</span>
              </span>
            ) : (
              allLabel
            )}
          </PickerTrigger>
        }
      >
        {list()}
      </PickerPopover>
      {clears && (
        <button
          type="button"
          aria-label={t("providerPicker.clear", "Clear provider")}
          className={cn(END_BUTTON, "absolute top-1/2 -translate-y-1/2 focus-ring-inset", CROSS[size])}
          onClick={() => {
            onValueChange?.(null);
            setOpen(false);
            trigger.current?.focus();
          }}
        >
          <Icon icon={icons.close} size="sm" />
        </button>
      )}
    </span>,
  );
});

export const ProviderPicker = forwardRef<HTMLElement, ProviderPickerProps>(function ProviderPicker(props, ref) {
  const { appearance, providers } = props;
  if (appearance === "select" && providers.length > 0 && providers.length <= SEARCH_ABOVE)
    return <FewProviders ref={ref as Ref<HTMLButtonElement>} {...props} />;
  return <Picker ref={ref} {...props} />;
});
ProviderPicker.displayName = "ProviderPicker";
