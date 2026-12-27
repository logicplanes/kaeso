import { Badge, Empty, List, Section, Text } from "@logicplanes/kaeso-ui";
import type { RoleView } from "~/api/generated/types";
import { t } from "~/i18n";
import { roleSize, rolesOfScope, useRoles } from "~/kaeso/roles";
import { INSIDE_REACH, Reach } from "~/shell/on-press";
import { usePhone } from "~/shell/use-phone";
import { RoleDialog } from "./member-parts";
import { draftFrom, type RoleDraft } from "./role-draft";
import { RoleBody, RoleSheet } from "./role-sheet";
import { PageSection } from "~/shell/settings-page";

const rightsOf = (r: RoleView) => (r.scope === "org" && r.id === "owner" ? t("org.roles.everyRight", "Every right") : roleSize(r));
const held = (count: number) => (count ? t("org.roles.heldBy", "Held by {count}", { count }) : t("org.roles.nobodyYet", "Nobody yet"));

export function RolesPanel({
  org,
  role,
  onRole,
  draft,
  onDraft,
}: {
  org: string;
  role: string | undefined;
  onRole: (role: string | undefined) => void;
  draft: RoleDraft | null;
  onDraft: (draft: RoleDraft | null) => void;
}) {
  const roles = useRoles(org);
  const open = onRole;
  const phone = usePhone();
  const rows = (list: RoleView[]) =>
    list.map((r) => ({
      id: `${r.scope}:${r.id}`,
      textValue: r.name,
      title: r.name,
      subtitle: r.description,
      meta: (!phone || r.kind === "custom") && (
        <>
          {r.kind === "custom" && <Badge>{t("org.roles.custom", "Custom")}</Badge>}
          {!phone && (
            <Text variant="small" tone="secondary" tabular>
              {rightsOf(r)}
            </Text>
          )}
        </>
      ),
      date: phone ? `${rightsOf(r)}\u00a0· ${held(r.holders)}` : held(r.holders),
    }));

  return (
    <>
      <PageSection
        title={t("org.roles.orgRoles", "Organization roles")}
        description={t("org.roles.orgRolesHint", "One per member: their rights in the organization, and in every project.")}
      >
        <Reach opens={[RoleBody]}>
          <List
            className={INSIDE_REACH}
            density="comfortable"
            aria-label={t("org.roles.orgRoles", "Organization roles")}
            items={rows(rolesOfScope(roles ?? [], "org"))}
            loading={!roles}
            wrapSubtitle
            activeRowId={role}
            onOpen={(item) => open(item.id)}
          />
        </Reach>
      </PageSection>
      {/* It comes with the roles, so the first list growing to its length moves nothing. */}
      {roles && (
        <Section
          spacing="settings"
          title={t("org.roles.projectRoles", "Project roles")}
          description={t("org.roles.projectRolesHint", "One per member or service account in each project they're in.")}
        >
          <Reach opens={[RoleBody]}>
            <List
              className={INSIDE_REACH}
              density="comfortable"
              aria-label={t("org.roles.projectRoles", "Project roles")}
              items={rows(rolesOfScope(roles, "project"))}
              wrapSubtitle
              activeRowId={role}
              onOpen={(item) => open(item.id)}
              empty={<Empty title={t("org.roles.noProjectRoles", "No project roles")} />}
            />
          </Reach>
        </Section>
      )}
      <RoleSheet
        org={org}
        roleKey={role}
        onClose={() => open(undefined)}
        onDuplicate={(r) => {
          open(undefined);
          onDraft(draftFrom(r));
        }}
      />
      {draft && (
        <RoleDialog
          org={org}
          draft={draft}
          onClose={() => onDraft(null)}
          onCreated={(r) => {
            onDraft(null);
            open(`${r.scope}:${r.id}`);
          }}
        />
      )}
    </>
  );
}
