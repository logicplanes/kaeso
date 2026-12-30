import { formatNumber, formatPercent, formatTokens } from "@logicplanes/kaeso-ui/format";
import type { SplitBy } from "~/api/queries/usage-split";
import type { Money } from "~/format/currency";
import { errorKindLabel, joinClauses } from "~/format/labels";
import { t } from "~/i18n";
import { formatRate } from "~/kaeso/overview/metrics";
import type { Named } from "./names";
import type { Measure } from "./measures";
import { course, FACTS, keyOf, movers, nth, standout, type Split, type SplitGroup } from "./split";
import { stepNames, unitCost } from "./words";

export interface Scope {
  split: Split;
  /** What the sum is of: everything, an open group, or the small ones together. */
  whole: SplitGroup;
  parts: readonly SplitGroup[];
  by: SplitBy;
}

const joined = (parts: readonly (string | undefined)[]) => parts.filter(Boolean).join(" · ");

/** Who made the difference, or the one step that made most of it. */
function difference(
  { split, whole, parts, by }: Scope,
  measure: Measure,
  nameOf: (by: SplitBy, id: string, given?: string | null) => Named,
  write: (v: number) => string,
  running: boolean,
): string[] {
  const name = (g: SplitGroup) => nameOf(by, keyOf(g), g.name).label;
  const one = standout(whole, measure, split.before_counted, running);
  const led = one && [...parts].sort((a, b) => nth(course(b.steps, measure), one.step) - nth(course(a.steps, measure), one.step))[0];
  if (one && led) {
    const step = stepNames(split, split.steps)
      .flatMap(({ name }, i) => (i === one.step ? [name] : []))
      .join("");
    const amount = write(one.by);
    return [
      t("kaeso.analytics.says.standout", "{step}: {amount} more than usual, most of it {name}", { step, amount, name: name(led) }),
      t("kaeso.analytics.says.standoutShort", "{step}: {amount} more than usual", { step, amount }),
    ];
  }
  const said = movers(parts, whole, measure, split.before_counted).map(
    ({ group, by: more }) => `${name(group)} ${more > 0 ? "+" : "−"}${write(Math.abs(more))}`,
  );
  return said.map((_, i) => joinClauses(...said.slice(0, said.length - i)));
}

/** The kind of failure inside a sentence; the usual ones as one says them, any other as the log names it. */
const mostly = (kind: string) =>
  t(
    "kaeso.analytics.says.mostly",
    "mostly {kind, select, rate_limited {rate limits} overloaded {overload} authentication {authentication} timeout {timeouts} invalid_request {invalid requests} provider_error {provider errors} other {“{label}”}}",
    { kind, label: errorKindLabel(kind) },
  );

/** The second line beside the sum, in every wording it has, the longest first. `kind` is what most failures were. */
export function details(
  scope: Scope,
  measure: Measure,
  {
    nameOf,
    write,
    money,
    running,
    kind,
  }: {
    nameOf: (by: SplitBy, id: string, given?: string | null) => Named;
    write: (v: number) => string;
    money: Money;
    running: boolean;
    kind?: string | undefined;
  },
): string[] {
  const { sum } = scope.whole;
  if (measure === "tokens") {
    const [cache, each] = [FACTS.cache(sum), FACTS.each(sum)];
    return [
      joined([
        cache === null ? undefined : t("kaeso.analytics.says.cached", "{percent} from the cache", { percent: formatPercent(cache, 0) }),
        each === null ? undefined : t("kaeso.analytics.says.each", "{amount} per request", { amount: formatTokens(Math.round(each)) }),
      ]),
    ].filter(Boolean);
  }
  if (measure === "errors") {
    const rate = FACTS.rate(sum);
    if (rate === null) return [];
    const share = t("kaeso.analytics.says.ofRequests", "{percent} of {count} requests", { percent: formatRate(rate), count: formatNumber(sum.requests) });
    return kind ? [joinClauses(share, mostly(kind)), share] : [share];
  }
  const who = difference(scope, measure, nameOf, write, running);
  const unit = measure === "cost" ? FACTS.unit(sum, scope.whole.unpriced ?? 0) : null;
  if (unit === null) return who;
  const each = t("kaeso.analytics.says.each", "{amount} per request", { amount: unitCost(money, unit) });
  return who.length ? who.flatMap((w) => [joined([w, each]), w]).sort((a, b) => b.length - a.length) : [each];
}
