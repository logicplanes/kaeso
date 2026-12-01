import { useMemo } from "react";
import { useQuery } from "@tanstack/react-query";
import { ProviderBadge, Tag, Tooltip, type ScopePickerModel } from "@logicplanes/kaeso-ui";
import type { CatalogueModelView, OrgLimitModel } from "~/api/generated/types";
import { catalogueQuery } from "~/api/queries/models";
import { useProjectRights } from "~/auth/rights";
import { modelName } from "~/format/models";
import { locale, t } from "~/i18n";
import { useProviders } from "./providers";

/** What a limit counts: every request when both lists are empty. */
export interface LimitScope {
  models: readonly string[];
  providers: readonly string[];
}

/**
 * A model a scope can name: a project's catalogue model by its id, or for an organization's limit a
 * provider's model as `provider/model`. `called` is the provider's model a catalogue entry calls.
 */
/** A model the scope picker offers, with the provider's model id its requests call. */
export type ScopeModel = ScopePickerModel & { called: string };

export const everyRequest = (s: LimitScope) => s.models.length === 0 && s.providers.length === 0;

type Named = { key: string; provider: string; name: string; model?: string };

// A model no list knows any more still reads as its provider and id when it is `provider/model`.
function unknownModel(value: string): Omit<Named, "key"> {
  const at = value.indexOf("/");
  return at > 0 ? { provider: value.slice(0, at), name: value.slice(at + 1), model: value.slice(at + 1) } : { provider: "", name: value };
}

/** The scope's providers, then its models, each with the provider that serves it and the name people know it by. */
export function scopeEntries(scope: LimitScope, models: readonly ScopeModel[], providerName: (id: string) => string): Named[] {
  const byValue = new Map(models.map((m) => [m.value, m]));
  return [
    ...scope.providers.map((p) => ({ key: `p:${p}`, provider: p, name: providerName(p) })),
    ...scope.models.map((value) => {
      const m = byValue.get(value);
      const model = m?.model ?? value;
      return m ? { key: `m:${value}`, provider: m.provider, name: m.name ?? model, model } : { key: `m:${value}`, ...unknownModel(value) };
    }),
  ];
}

const SHOWN_IN_A_SENTENCE = 4;

/** One sentence for what a scope counts, such as "Counts requests to Anthropic and deepseek-flash at DeepSeek." */
export function scopeList(scope: LimitScope, models: readonly ScopeModel[], providerName: (id: string) => string): string {
  const entries = scopeEntries(scope, models, providerName);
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
  return new Intl.ListFormat(locale(), { type: "conjunction" }).format(shown);
}

export function scopeSentence(scope: LimitScope, models: readonly ScopeModel[], providerName: (id: string) => string): string {
  if (everyRequest(scope)) return t("kaeso.limitScope.every", "Counts every request.");
  return t("kaeso.limitScope.counts", "Counts requests to {list}.", { list: scopeList(scope, models, providerName) });
}

/**
 * Whether every request `child` counts is counted by `parent` too: a model is covered by itself, by its provider, or by the
 * organization's `provider/model` it calls.
 */
export function scopeCovers(parent: LimitScope, child: LimitScope, models: readonly ScopeModel[]): boolean {
  if (everyRequest(parent)) return true;
  if (everyRequest(child)) return false;
  const byValue = new Map(models.map((m) => [m.value, m]));
  const providerOf = (value: string) => byValue.get(value)?.provider ?? unknownModel(value).provider;
  return (
    child.providers.every((p) => parent.providers.includes(p)) &&
    child.models.every((value) => {
      const m = byValue.get(value);
      const calls = m ? `${m.provider}/${m.called}` : value;
      return parent.models.includes(value) || parent.models.includes(calls) || parent.providers.includes(providerOf(value));
    })
  );
}

export const sameScope = (a: LimitScope, b: LimitScope) =>
  a.models.length === b.models.length &&
  a.providers.length === b.providers.length &&
  a.models.every((m) => b.models.includes(m)) &&
  a.providers.every((p) => b.providers.includes(p));

/** The catalogue as the scope picker offers it, with each model's provider. */
export function scopeModels(catalogue: readonly CatalogueModelView[]): ScopeModel[] {
  return catalogue.map((m) => {
    const name = modelName(m);
    return {
      value: m.id,
      provider: m.provider,
      model: m.model_id,
      called: m.line_target ?? m.model_id,
      ...(name !== m.model_id ? { name } : {}),
      ...(m.deprecated ? { deprecated: true } : {}),
    };
  });
}

/** The providers' models an organization's projects list, as its limits name them. */
export function namedModels(models: readonly OrgLimitModel[]): ScopeModel[] {
  return models.map((m) => ({
    value: m.model,
    provider: m.provider,
    model: m.model_id,
    called: m.model_id,
    ...(m.name ? { name: m.name } : {}),
    ...(m.deprecated ? { deprecated: true } : {}),
  }));
}

export function useScopeNames(org: string, project: string) {
  const providers = useProviders(org);
  // Without the right to see the catalogue a model reads as its id.
  const catalogue = useQuery({ ...catalogueQuery(org, project), enabled: useProjectRights(org, project).has("models.view") });
  const models = useMemo(() => scopeModels(catalogue.data ?? []), [catalogue.data]);
  return { providerName: (id: string) => providers.name(id), models };
}

const CHIPS_SHOWN = 2;

/** A limit's scope as chips with each provider's mark, the rest folded into "+N" with their names in a tooltip. */
export function ScopeChips({ org, models, scope, compact = false }: { org: string; models: readonly ScopeModel[]; scope: LimitScope; compact?: boolean }) {
  const providers = useProviders(org);
  const providerName = (id: string) => providers.name(id);
  if (everyRequest(scope)) return null;
  const entries = scopeEntries(scope, models, providerName);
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

/** A project limit's scope as chips, its models named from the project's catalogue. */
export function ProjectScopeChips({ org, project, scope, compact = false }: { org: string; project: string; scope: LimitScope; compact?: boolean }) {
  const { models } = useScopeNames(org, project);
  return <ScopeChips org={org} models={models} scope={scope} compact={compact} />;
}
