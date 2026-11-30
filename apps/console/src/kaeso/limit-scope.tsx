import { useMemo } from "react";
import { useQuery } from "@tanstack/react-query";
import { ProviderBadge, Tag, Tooltip, type ScopePickerModel } from "@logicplanes/kaeso-ui";
import type { CatalogueModelView } from "~/api/generated/types";
import { catalogueQuery } from "~/api/queries/models";
import { modelName } from "~/format/models";
import { locale, t } from "~/i18n";
import { useProviders } from "./providers";

/** What a limit counts: every request when both lists are empty. */
export interface LimitScope {
  models: readonly string[];
  providers: readonly string[];
}

export const everyRequest = (s: LimitScope) => s.models.length === 0 && s.providers.length === 0;

type Named = { key: string; provider: string; name: string; model?: string };

/** The scope's providers, then its models, each with the provider that serves it and the name people know it by. */
export function scopeEntries(scope: LimitScope, catalogue: readonly CatalogueModelView[], providerName: (id: string) => string): Named[] {
  const byId = new Map(catalogue.map((m) => [m.id, m]));
  return [
    ...scope.providers.map((p) => ({ key: `p:${p}`, provider: p, name: providerName(p) })),
    ...scope.models.map((id) => {
      const m = byId.get(id);
      return m ? { key: `m:${id}`, provider: m.provider, name: modelName(m), model: m.model_id } : { key: `m:${id}`, provider: "", name: id };
    }),
  ];
}

const SHOWN_IN_A_SENTENCE = 4;

/** One sentence for what a scope counts, such as "Counts requests to Anthropic and deepseek-flash at DeepSeek." */
export function scopeSentence(scope: LimitScope, catalogue: readonly CatalogueModelView[], providerName: (id: string) => string): string {
  if (everyRequest(scope)) return t("kaeso.limitScope.every", "Counts every request.");
  const entries = scopeEntries(scope, catalogue, providerName);
  const providersInvolved = new Set(entries.map((e) => e.provider).filter(Boolean));
  const named = entries.map((e) =>
    e.model && providersInvolved.size > 1
      ? t("kaeso.limitScope.modelAt", "{model} at {provider}", { model: e.name, provider: providerName(e.provider) })
      : e.name,
  );
  const shown =
    named.length > SHOWN_IN_A_SENTENCE
      ? [
          ...named.slice(0, SHOWN_IN_A_SENTENCE - 1),
          t("kaeso.limitScope.more", "{count, plural, one {# more} other {# more}}", { count: named.length - SHOWN_IN_A_SENTENCE + 1 }),
        ]
      : named;
  const list = new Intl.ListFormat(locale(), { type: "conjunction" }).format(shown);
  return t("kaeso.limitScope.counts", "Counts requests to {list}.", { list });
}

/** Whether a limit counts requests a provider serves: it names the provider or one of its models. */
export function countsProvider(scope: LimitScope, provider: string, catalogue: readonly CatalogueModelView[]): boolean {
  if (scope.providers.includes(provider)) return true;
  const ids = new Set(scope.models);
  return catalogue.some((m) => m.provider === provider && ids.has(m.id));
}

/** Whether every request `child` counts is counted by `parent` too; a model is covered by itself or by its provider. */
export function scopeCovers(parent: LimitScope, child: LimitScope, catalogue: readonly CatalogueModelView[]): boolean {
  if (everyRequest(parent)) return true;
  if (everyRequest(child)) return false;
  const providerOf = new Map(catalogue.map((m) => [m.id, m.provider]));
  return (
    child.providers.every((p) => parent.providers.includes(p)) &&
    child.models.every((m) => parent.models.includes(m) || parent.providers.includes(providerOf.get(m) ?? ""))
  );
}

export const sameScope = (a: LimitScope, b: LimitScope) =>
  a.models.length === b.models.length &&
  a.providers.length === b.providers.length &&
  a.models.every((m) => b.models.includes(m)) &&
  a.providers.every((p) => b.providers.includes(p));

/** The catalogue as the scope picker offers it, with each model's provider. */
export function scopeModels(catalogue: readonly CatalogueModelView[]): ScopePickerModel[] {
  return catalogue.map((m) => {
    const name = modelName(m);
    return { value: m.id, provider: m.provider, model: m.model_id, ...(name !== m.model_id ? { name } : {}), ...(m.deprecated ? { deprecated: true } : {}) };
  });
}

export function useScopeNames(org: string, project: string) {
  const providers = useProviders(org);
  const catalogue = useQuery(catalogueQuery(org, project));
  const models = useMemo(() => catalogue.data ?? [], [catalogue.data]);
  return { providerName: (id: string) => providers.name(id), catalogue: models };
}

const CHIPS_SHOWN = 2;

/** A limit's scope as chips with each provider's mark, the rest folded into "+N" with their names in a tooltip. */
export function ScopeChips({ org, project, scope, compact = false }: { org: string; project: string; scope: LimitScope; compact?: boolean }) {
  const { providerName, catalogue } = useScopeNames(org, project);
  if (everyRequest(scope)) return null;
  const entries = scopeEntries(scope, catalogue, providerName);
  const shown = entries.slice(0, compact ? 1 : CHIPS_SHOWN);
  const rest = entries.slice(shown.length);
  return (
    <span className="flex min-w-0 shrink items-center gap-4">
      {shown.map((e) => (
        <Tag key={e.key} size="sm" className="min-w-0 max-w-160" {...(e.model ? { title: `${providerName(e.provider)} · ${e.model}` } : {})}>
          <span className="flex min-w-0 items-center gap-4">
            {e.provider && (
              <span aria-hidden className="flex shrink-0">
                <ProviderBadge provider={e.provider} name={providerName(e.provider)} size="sm" />
              </span>
            )}
            <span className="min-w-0 truncate">{e.name}</span>
          </span>
        </Tag>
      ))}
      {rest.length > 0 && (
        <Tooltip content={new Intl.ListFormat(locale(), { type: "conjunction" }).format(rest.map((e) => e.name))}>
          <Tag
            size="sm"
            variant="outline"
            tabIndex={0}
            aria-label={t("kaeso.limitScope.moreNamed", "{count} more: {names}", { count: rest.length, names: rest.map((e) => e.name).join(", ") })}
          >
            {t("kaeso.limitScope.plus", "+{count}", { count: rest.length })}
          </Tag>
        </Tooltip>
      )}
    </span>
  );
}
