import type { RightChange } from "@logicplanes/kaeso-ui";
import type { RoleView } from "~/api/generated/types";
import { t } from "~/i18n";
import type { Scope } from "~/kaeso/catalogue";

export interface RoleDraft {
  scope: Scope;
  name: string;
  description: string;
  rights: string[];
  project_rights: string[];
}

export const emptyDraft: RoleDraft = { scope: "project", name: "", description: "", rights: [], project_rights: [] };

export const draftFrom = (r: RoleView): RoleDraft => ({
  scope: r.scope === "org" ? "org" : "project",
  name: t("org.role.copyName", "{name} copy", { name: r.name }).slice(0, 50),
  description: r.description,
  rights: r.rights,
  project_rights: r.project_rights,
});

export const applyRightChanges = (set: readonly string[], changes: readonly RightChange[]) => {
  const out = new Set(set);
  for (const c of changes) {
    if (c.granted) out.add(c.code);
    else out.delete(c.code);
  }
  return [...out];
};
