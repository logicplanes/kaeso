import type { CatalogueModelView, LimitView } from "~/api/generated/types";
import { scopeOf, type LimitDraft } from "./limit-editor";
import { scopeCovers } from "./limit-scope";

const isRate = (k: string) => k === "request_rate" || k === "token_rate" || k === "tool_call_rate";

export function parentConflict(draft: LimitDraft, parents: LimitView[], catalogue: readonly CatalogueModelView[] = []): LimitView | null {
  const amount = Number(draft.amount);
  if (!Number.isFinite(amount) || amount <= 0) return null;
  const period = isRate(draft.kind) ? "minute" : draft.period;
  const scope = scopeOf(draft);
  const over = parents.filter((p) => p.kind === draft.kind && p.period === period && scopeCovers(p, scope, catalogue) && Number(p.amount) < amount);
  return over.sort((a, b) => Number(a.amount) - Number(b.amount))[0] ?? null;
}

export function parentFilters(target: { level: "project" | "member" | "key" }, owner?: { kind: "user" | "service_account"; id: string }) {
  if (target.level === "project") return [];
  const project = { level: "project" as const };
  if (target.level === "member" || !owner) return [project];
  return [project, owner.kind === "user" ? { user: owner.id, level: "member" as const } : { service_account: owner.id, level: "member" as const }];
}
