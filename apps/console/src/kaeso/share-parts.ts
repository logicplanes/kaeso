import type { SharedLinkView } from "~/api/generated/types";
import { locale, t } from "~/i18n";
import type { ShareKind } from "./share-button";

/** The parts of a page a link can leave out, as the gateway names them. */
export function partsOf(kind: ShareKind, project: boolean): string[] {
  if (kind === "member") return ["project", "model", "client"];
  if (kind !== "analytics") return [];
  return project ? ["model", "key", "member", "provider", "client"] : ["project", "model", "member", "provider", "client"];
}

const GAINS = {
  pairs: () => t("kaeso.share.gainsPairs", "which project uses which model"),
  member: () => t("kaeso.share.gainsMembers", "each member's usage day by day"),
  key: () => t("kaeso.share.gainsKeys", "each key's usage day by day"),
};

/**
 * What the page of a link from before shows beyond today once it is changed or gets a new address, as a sentence says it;
 * nothing for one that was made since, and for one whose parts have nothing more to tell.
 */
export function gains(l: Pick<SharedLinkView, "kind" | "project" | "detailed">, left: readonly string[]): string | undefined {
  const on = (part: string) => partsOf(l.kind as ShareKind, !!l.project).includes(part) && !left.includes(part);
  const more = l.detailed ? [] : [...(on("project") && on("model") ? (["pairs"] as const) : []), ...(["member", "key"] as const).filter(on)];
  if (more.length === 0) return undefined;
  return new Intl.ListFormat(locale(), { type: "conjunction" }).format(more.map((k) => GAINS[k]()));
}
