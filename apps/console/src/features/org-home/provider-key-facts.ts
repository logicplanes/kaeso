import { dateFormatter, formatRelative } from "@logicplanes/kaeso-ui/format";
import type { CredentialView, UsageRow } from "~/api/generated/types";
import { dayKey, inZone, yearOf } from "~/format/zone";
import { t } from "~/i18n";
import type { Providers } from "~/kaeso/providers";
import { stopped } from "./key-state";

export const signsIn = (k: CredentialView) => k.auth_method === "chatgpt" || k.auth_method === "grok";

// The gateway keeps an endpoint as `https://` and the host, without a path.
export const endpointHost = (v: string): string => v.replace(/^https:\/\//, "");

/** What recognizes a key beside its name: its secret's ending, or for an account the plan it signs in to. */
export const ending = (k: CredentialView, providers: Providers): string =>
  signsIn(k) ? t("orgHome.plan", "{product} plan", { product: providers.product(k.provider) }) : `…${k.last4}`;

/** Which projects use the key, where that isn't simply every one: a key that serves them all needs no word. */
export function serves(k: CredentialView): string | null {
  if (k.is_default) return null;
  const [first, ...more] = k.projects;
  if (!first) return t("orgHome.noProject", "No project");
  return more.length
    ? t("orgHome.projectsOnly", "{count, plural, one {# project} other {# projects}} only", { count: more.length + 1 })
    : t("orgHome.projectOnly", "{project} only", { project: first.name });
}

/** A time on its own in a column, beside others that begin with a capital. */
export const whenAlone = (at: string): string => {
  const when = formatRelative(at);
  return when.charAt(0).toLocaleUpperCase() + when.slice(1);
};

const since = (at: string): string => {
  const [then, now] = [new Date(at), new Date()];
  return dateFormatter({
    ...(dayKey(then) === dayKey(now)
      ? { hour: "2-digit", minute: "2-digit", hourCycle: "h23" }
      : { day: "numeric", month: "short", ...(yearOf(then) === yearOf(now) ? {} : { year: "numeric" }) }),
    ...inZone(),
  })(at);
};

/** Why the provider answers nothing with the key, and since when: it lasts, so no "23 h ago", which reads as over. */
export const needs = (k: CredentialView): string | null =>
  k.refused_at && !k.auth_error ? t("orgHome.refusedSince", "Refused since {when}", { when: since(k.refused_at) }) : stopped(k);

/** Not used since then, also where no cost says so. */
export const idle = (k: CredentialView, from: string): boolean => !k.last_used_at || Date.parse(k.last_used_at) < Date.parse(from);

export interface KeyGroup {
  provider: string;
  /** Those a search shows. */
  keys: CredentialView[];
  /** All of the provider's, which its sum and its place go by whatever a search shows. */
  every: CredentialView[];
}

export type Usage = ReadonlyMap<string, UsageRow>;

const spent = (keys: readonly CredentialView[], usage: Usage) => keys.reduce((sum, k) => sum + Number(usage.get(k.id)?.converted_cost ?? 0), 0);

/** What the keys cost together, as one row of usage; nothing where none of them was used. */
export function together(keys: readonly CredentialView[], usage: Usage): UsageRow | undefined {
  const [first, ...more] = keys.flatMap((k) => usage.get(k.id) ?? []);
  if (!first || !more.length) return first;
  const all = [first, ...more];
  const sum = (of: (r: UsageRow) => number) => all.reduce((n, r) => n + of(r), 0);
  return {
    ...first,
    cost: sum((r) => Number(r.cost)).toFixed(8),
    converted_cost: sum((r) => Number(r.converted_cost)).toFixed(8),
    unpriced: sum((r) => r.unpriced),
    requests: sum((r) => r.requests),
  };
}

/**
 * The keys by provider, what needs somebody first, then what costs most; without costs by name. Used but free stands before
 * what wasn't used at all, and within a provider the default leads the keys that work.
 */
export function arranged(all: readonly CredentialView[], shown: readonly CredentialView[], byName: Providers["byName"], usage: Usage | undefined): KeyGroup[] {
  const groups = new Map<string, CredentialView[]>();
  for (const k of all) groups.set(k.provider, [...(groups.get(k.provider) ?? []), k]);
  const seen = new Set(shown);
  const rank = (keys: readonly CredentialView[]) => {
    const used = !!usage && keys.some((k) => usage.has(k.id));
    return [keys.some((k) => stopped(k)) ? 1 : 0, usage ? spent(keys, usage) : 0, used ? 1 : 0];
  };
  const byRank = (a: readonly CredentialView[], b: readonly CredentialView[]) => {
    const y = rank(b);
    return (
      rank(a)
        .map((v, i) => Number(y[i]) - v)
        .find((d) => d !== 0) ?? 0
    );
  };
  const within = (a: CredentialView, b: CredentialView) =>
    Number(!!stopped(b)) - Number(!!stopped(a)) || Number(b.is_default) - Number(a.is_default) || byRank([a], [b]) || a.name.localeCompare(b.name);
  return [...groups]
    .map(([provider, every]) => ({ provider, keys: every.filter((k) => seen.has(k)).sort(within), every }))
    .filter((g) => g.keys.length > 0)
    .sort((a, b) => byRank(a.every, b.every) || byName(a.provider, b.provider));
}
