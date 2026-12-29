import { useCallback, useMemo } from "react";
import { useFormatters } from "../../i18n/formatters.js";
import { cn } from "../../utils/cn.js";
import { figures } from "../../utils/figures.js";
import { Badge } from "../badge/badge.js";
import type { CommandListGroup, CommandListItem } from "../command-list/command-list.js";
import { Highlight } from "../combobox/highlight.js";
import { CapabilityIcons, ProviderBadge, providerName, type Capability } from "../kaeso/identity.js";
import { modelMaker } from "../kaeso/model-makers.js";
import { useLocale, useUiText } from "../../i18n/context.js";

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
// Keeps its identity, so the memoized rows aren't rebuilt on every render.
export const NO_PROVIDERS: ModelPickerProvider[] = [];

export const idOf = (o: ModelPickerOption) => o.model ?? o.value;
const lettersAndDigits = (text: string) => text.toLowerCase().replace(/[^\p{L}\p{N}]/gu, "");
/** A model's id where it says something its name doesn't: `gpt-5-mini` beside "GPT-5 mini" says nothing. */
export const ownId = (name: string | undefined, id: string) => (name && lettersAndDigits(name) !== lettersAndDigits(id) ? id : undefined);

/** Whether the model stands behind another company's gateway, whose name its picture, the maker's, doesn't say. */
export function resold(option: ModelPickerOption) {
  const maker = modelMaker(idOf(option));
  return !!maker && maker.mark !== option.provider;
}

export interface Columns {
  context: boolean;
  price: boolean;
}
export const columnsOf = (options: ModelPickerOption[]): Columns => ({ context: options.some((o) => !!o.context), price: options.some((o) => !!o.price) });

export interface RowLook {
  columns: Columns;
  providerLabel?: string | undefined;
  /** Why it is ticked already. */
  covered?: string | undefined;
}

export const DETAIL = "shrink-0 text-end text-caption font-regular text-fg-secondary";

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
      badge: providerLabel !== undefined && <ProviderBadge provider={option.provider} model={model} decorative />,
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

export function modelItem(o: ModelPickerOption, nameOf: (provider: string) => string, look: RowLook): CommandListItem {
  const model = idOf(o);
  return {
    value: o.value,
    label: o.name ?? model,
    keywords: [model, nameOf(o.provider), o.provider],
    render: ({ query }) => <ModelRow option={o} query={query} look={look} />,
    ...(o.disabled || look.covered ? { disabled: true } : {}),
  };
}

export const providerMark = (id: string) => <ProviderBadge provider={id} size="sm" decorative />;

export function modelGroups(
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
    return [{ id: `provider:${id}`, label: nameOf(id), leading: providerMark(id), count: models.length, items: models.map(itemOf) }];
  });
}

export function useProviderOrder(options: ModelPickerOption[], providers: ModelPickerProvider[]) {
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
