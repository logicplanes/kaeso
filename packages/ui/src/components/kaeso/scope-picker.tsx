import { forwardRef, useCallback, useMemo, useState } from "react";
import { useLocale, useUiText } from "../../i18n/context.js";
import { useFormatters } from "../../i18n/formatters.js";
import { cn } from "../../utils/cn.js";
import { CommandList, type CommandListGroup, type CommandListItem } from "../command-list/command-list.js";
import { PickerPopover, PickerTrigger } from "../command-list/picker-popover.js";
import { Highlight } from "../combobox/combobox.js";
import { Switch } from "../switch/switch.js";
import { Tag } from "../tag/tag.js";
import { useField, useFieldControl, withField, type FieldWrapProps } from "../field/field.js";
import { ProviderBadge, providerName } from "./identity.js";

export const KAESO_SCOPE_PICKER_VARIANTS = {
  size: {
    sm: { classes: "", description: "32px pill: toolbars and table filters" },
    md: { classes: "", description: "36px pill: forms and dialogs (default)" },
  },
} as const;
export const KAESO_SCOPE_PICKER_DEFAULT_VARIANTS = { size: "md" } as const;

export interface ScopePickerProvider {
  id: string;
  name?: string | undefined;
  connected?: boolean | undefined;
  /** Listed only while the search has text, or once chosen: a provider few limits name. */
  searchOnly?: boolean | undefined;
}

export interface ScopePickerModel {
  value: string;
  provider: string;
  model?: string | undefined;
  name?: string | undefined;
  deprecated?: boolean | undefined;
}

export interface ScopePickerValue {
  providers: string[];
  models: string[];
}

export interface ScopePickerProps extends FieldWrapProps {
  providers: ScopePickerProvider[];
  models: ScopePickerModel[];
  value?: ScopePickerValue | undefined;
  defaultValue?: ScopePickerValue | undefined;
  onValueChange?: ((value: ScopePickerValue) => void) | undefined;
  everyLabel?: string | undefined;
  size?: keyof typeof KAESO_SCOPE_PICKER_VARIANTS.size | undefined;
  disabled?: boolean | undefined;
  "aria-label"?: string | undefined;
  "data-force"?: string | undefined;
  className?: string | undefined;
}

const EVERY = "*";
const NOTHING: ScopePickerValue = { providers: [], models: [] };
const providerValue = (id: string) => `p:${id}`;
const modelValue = (value: string) => `m:${value}`;

function ModelRow({ name, model, query, note }: { name: string; model: string; query: string; note?: string | undefined }) {
  return (
    <>
      <span className="flex min-w-0 flex-1 items-baseline gap-8">
        <span className="min-w-0 shrink truncate">
          <Highlight text={name} query={query} />
        </span>
        {name !== model && (
          <span className="min-w-0 flex-1 truncate mono text-small font-regular text-fg-tertiary">
            <Highlight text={model} query={query} />
          </span>
        )}
      </span>
      {note && <span className="shrink-0 text-caption font-regular text-fg-secondary">{note}</span>}
    </>
  );
}

export const ScopePicker = forwardRef<HTMLButtonElement, ScopePickerProps>(function ScopePicker(props, ref) {
  const {
    providers,
    models,
    everyLabel,
    size = "md",
    disabled,
    "aria-label": ariaLabel,
    "data-force": force,
    className,
    label,
    description,
    error,
    optional,
    required,
    layout,
  } = props;
  const t = useUiText();
  const locale = useLocale();
  const { formatNumber } = useFormatters();
  const field = useField();
  const fc = useFieldControl(props);
  const [own, setOwn] = useState<ScopePickerValue>(() => props.defaultValue ?? NOTHING);
  const current = props.value ?? own;
  const [query, setQuery] = useState("");
  const [open, setOpen] = useState(false);
  const [showDeprecated, setShowDeprecated] = useState(false);
  const every = everyLabel ?? t("scopePicker.every", "Every provider and model");

  const providerById = useMemo(() => new Map(providers.map((p) => [p.id, p])), [providers]);
  const nameOf = useCallback((id: string) => providerName(id, providerById.get(id)?.name), [providerById]);
  const modelByValue = useMemo(() => new Map(models.map((m) => [m.value, m])), [models]);
  const chosenProviders = useMemo(() => new Set(current.providers), [current.providers]);
  const order = useMemo(() => {
    const ids = [...new Set([...providers.map((p) => p.id), ...models.map((m) => m.provider)])];
    return ids.sort(
      (a, b) =>
        Number(!!providerById.get(b)?.connected) - Number(!!providerById.get(a)?.connected) ||
        nameOf(a).localeCompare(nameOf(b), locale, { sensitivity: "base" }),
    );
  }, [providers, models, providerById, nameOf, locale]);

  const change = (next: ScopePickerValue) => {
    if (props.value === undefined) setOwn(next);
    props.onValueChange?.(next);
  };
  const pick = (v: string) => {
    if (v === EVERY) {
      change(NOTHING);
      return;
    }
    if (v.startsWith("p:")) {
      const id = v.slice(2);
      if (chosenProviders.has(id)) change({ ...current, providers: current.providers.filter((p) => p !== id) });
      else
        change({
          providers: [...current.providers, id],
          // A provider counts every model of its own, so the models it covers leave the scope.
          models: current.models.filter((m) => modelByValue.get(m)?.provider !== id),
        });
      return;
    }
    const value = v.slice(2);
    change({ ...current, models: current.models.includes(value) ? current.models.filter((m) => m !== value) : [...current.models, value] });
  };

  // Only whether there is a search changes the groups, so typing keeps the list's search cache.
  const searching = query.trim() !== "";
  const groups = useMemo<CommandListGroup[]>(() => {
    if (!open) return [];
    const providerItems: CommandListItem[] = order
      .filter((id) => providerById.has(id) && (searching || !providerById.get(id)?.searchOnly || chosenProviders.has(id)))
      .map((id) => ({
        value: providerValue(id),
        label: nameOf(id),
        keywords: [id],
        leading: (
          <span aria-hidden className="flex">
            <ProviderBadge provider={id} name={nameOf(id)} size="sm" />
          </span>
        ),
        meta: t("scopePicker.allModels", "All its models"),
      }));
    const byProvider = new Map<string, ScopePickerModel[]>();
    for (const m of models) {
      if (m.deprecated && !showDeprecated && !current.models.includes(m.value)) continue;
      const list = byProvider.get(m.provider);
      if (list) list.push(m);
      else byProvider.set(m.provider, [m]);
    }
    const modelGroups = order.flatMap((id): CommandListGroup[] => {
      const list = byProvider.get(id);
      if (!list) return [];
      const covered = chosenProviders.has(id);
      return [
        {
          id: `models:${id}`,
          label: nameOf(id),
          leading: (
            <span aria-hidden className="flex">
              <ProviderBadge provider={id} name={nameOf(id)} size="sm" />
            </span>
          ),
          count: formatNumber(list.length),
          items: list.map((m) => {
            const model = m.model ?? m.value;
            const name = m.name ?? model;
            const note = covered
              ? t("scopePicker.withProvider", "With {provider}", { provider: nameOf(id) })
              : m.deprecated
                ? t("scopePicker.deprecated", "Deprecated")
                : undefined;
            return {
              value: modelValue(m.value),
              label: name,
              keywords: [model, nameOf(id), id],
              render: ({ query: q }) => <ModelRow name={name} model={model} query={q} note={note} />,
              ...(covered ? { disabled: true } : {}),
            };
          }),
        },
      ];
    });
    return [
      { id: "every", items: [{ value: EVERY, label: every }] },
      ...(providerItems.length ? [{ id: "providers", label: t("scopePicker.providers", "Providers"), items: providerItems }] : []),
      ...modelGroups,
    ];
  }, [open, order, providerById, nameOf, models, current.models, chosenProviders, every, t, formatNumber, showDeprecated, searching]);
  // Deprecated models stay out of the way until asked for, as in the model picker; one already
  // chosen always shows.
  const hasDeprecated = models.some((m) => m.deprecated && !current.models.includes(m.value));

  const selected = useMemo(() => {
    if (current.providers.length === 0 && current.models.length === 0) return [EVERY];
    const covered = models.filter((m) => chosenProviders.has(m.provider)).map((m) => modelValue(m.value));
    return [...current.providers.map(providerValue), ...current.models.map(modelValue), ...covered];
  }, [current, models, chosenProviders]);

  const count = current.providers.length + current.models.length;
  const title = ariaLabel ?? (typeof label === "string" ? label : t("scopePicker.label", "Providers and models"));
  const chips = [
    ...current.providers.map((id) => ({ key: providerValue(id), provider: id, label: nameOf(id), title: undefined as string | undefined })),
    ...current.models.map((v) => {
      const m = modelByValue.get(v);
      const model = m?.model ?? v;
      return {
        key: modelValue(v),
        provider: m?.provider ?? "",
        label: m?.name ?? model,
        title: m ? `${nameOf(m.provider)} · ${model}` : undefined,
      };
    }),
  ];

  const control = (
    <div className={cn("flex min-w-0 flex-col gap-8", !(label || description || error) && className)}>
      <PickerPopover
        title={title}
        width="lg"
        open={open}
        onOpenChange={(o) => {
          setOpen(o);
          if (o) setQuery("");
        }}
        trigger={
          <PickerTrigger
            ref={ref}
            size={size}
            fullWidth
            {...fc.controlProps}
            {...(ariaLabel || !label ? { "aria-label": title } : {})}
            {...(disabled ? { disabled } : {})}
            {...(error ? { invalid: true } : {})}
            {...(force ? { "data-force": force } : {})}
          >
            {count === 0 ? every : t("scopePicker.chosen", "{count, plural, one {# provider or model} other {# providers and models}}", { count })}
          </PickerTrigger>
        }
      >
        <CommandList
          groups={groups}
          aria-label={title}
          value={selected}
          multiple
          onSelect={pick}
          query={query}
          onQueryChange={setQuery}
          placeholder={t("scopePicker.search", "Search providers and models")}
          emptyText={t("scopePicker.noMatch", "No provider or model matches")}
          toolbar={
            hasDeprecated ? (
              <Switch size="sm" label={t("modelPicker.showDeprecated", "Show deprecated")} checked={showDeprecated} onCheckedChange={setShowDeprecated} />
            ) : undefined
          }
          autoFocus
        />
      </PickerPopover>
      {chips.length > 0 && (
        <ul aria-label={t("scopePicker.chosenList", "Chosen providers and models")} className="flex min-w-0 flex-wrap gap-6">
          {chips.map((c) => (
            <li key={c.key} className="flex min-w-0 max-w-full">
              <Tag
                {...(disabled ? {} : { onRemove: () => pick(c.key), removeLabel: t("combobox.remove", "Remove {label}", { label: c.label }) })}
                {...(c.title ? { title: c.title } : {})}
                className="max-w-full"
              >
                <span className="flex min-w-0 items-center gap-6">
                  {c.provider && (
                    <span aria-hidden className="flex shrink-0">
                      <ProviderBadge provider={c.provider} name={nameOf(c.provider)} size="sm" />
                    </span>
                  )}
                  <span className="min-w-0 truncate">{c.label}</span>
                </span>
              </Tag>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
  if (field) return control;
  return withField({ label, description, error, optional, required, layout, id: fc.wrapId, disabled, className }, control);
});
ScopePicker.displayName = "ScopePicker";
