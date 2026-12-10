import type { CatalogueModelView, RouteStep } from "~/api/generated/types";
import { modelName } from "~/format/models";
import { t } from "~/i18n";
import { orList } from "./route-editor/labels";

function chain(route: RouteStep): string[] | undefined {
  const out: string[] = [];
  let step: RouteStep | null | undefined = route;
  while (step) {
    if (step.type !== "model") return undefined;
    out.push(step.model);
    step = step.fallback;
  }
  return out;
}

function shape(route: RouteStep): { conditions: number; splits: number; bests: number; labels: string[]; models: Set<string> } {
  const count = { conditions: 0, splits: 0, bests: 0, labels: [] as string[], models: new Set<string>() };
  const visit = (s: RouteStep | null | undefined) => {
    if (!s) return;
    if (s.type === "model") {
      count.models.add(s.model);
      return visit(s.fallback);
    }
    if (s.type === "condition") {
      count.conditions++;
      visit(s.then);
      visit(s.else);
      return;
    }
    if (s.type === "best") {
      count.bests++;
      for (const b of s.branches) visit(b.step);
      return visit(s.fallback);
    }
    if (s.type === "classify") {
      for (const b of s.branches) {
        if (!count.labels.includes(b.label)) count.labels.push(b.label);
        visit(b.step);
      }
      return visit(s.else);
    }
    count.splits++;
    for (const b of s.branches) visit(b.step);
  };
  visit(route);
  return count;
}

export function routeSummary(route: RouteStep, models: ReadonlyMap<string, CatalogueModelView>): string {
  const name = (id: string) => {
    const m = models.get(id);
    return m ? modelName(m) : t("models.route.removedModel", "Removed model");
  };
  const steps = chain(route);
  if (steps) return steps.map(name).join(" → ");
  const found = shape(route);
  const count = found.models.size;
  if (found.labels.length > 0)
    return t("models.alias.byLabels", "Labels requests {labels}, for {count, plural, one {# model} other {# models}}", { labels: orList(found.labels), count });
  if (found.bests > 0 && found.conditions === 0 && found.splits === 0)
    return t("models.alias.byBest", "Picks the best of {count, plural, one {# model} other {# models}}", { count });
  if (found.bests > 0) return t("models.alias.byMixed", "Routes to {count, plural, one {# model} other {# models}} by several steps", { count });
  if (found.conditions > 0 && found.splits > 0)
    return t("models.alias.byBoth", "Routes to {count, plural, one {# model} other {# models}} by conditions and splits", { count });
  if (found.conditions > 0) return t("models.alias.byConditions", "Routes to {count, plural, one {# model} other {# models}} by conditions", { count });
  return t("models.alias.bySplits", "Splits requests across {count, plural, one {# model} other {# models}}", { count });
}
