import { keepPreviousData, useInfiniteQuery, useQueries } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { useCallback, useMemo, useState } from "react";
import { auditLogQuery, type AuditSearch } from "~/api/queries/audit";
import { instanceOrgQuery, instanceUserQuery, instanceUsersQuery } from "~/api/queries/instance";
import { useSession } from "~/auth/session";
import { AuditExportButton, AuditLog } from "~/kaeso/audit-log";
import { sharedNames, userLabel, type PartyLabel, type PartyRef } from "~/kaeso/party";
import { InstancePage } from "./instance-page";
import { t } from "~/i18n";
import { PageSection } from "~/shell/settings-page";

const unique = (ids: (string | null | undefined)[]): string[] => [...new Set(ids.filter((id): id is string => !!id))];
const loaded = <T,>(results: { data?: T | undefined }[]): T[] => results.flatMap((r) => (r.data ? [r.data] : []));

const targetHref = (kind: string, id: string) =>
  kind === "user" ? `/settings/instance/users?user=${id}` : kind === "org" ? `/settings/instance/orgs/${id}` : undefined;

export function InstanceAuditLogPage({ search }: { search: AuditSearch }) {
  const navigate = useNavigate();
  const session = useSession();
  const { event: _event, ...filters } = search;
  const [actorQuery, setActorQuery] = useState("");
  const found = useInfiniteQuery({ ...instanceUsersQuery(actorQuery, undefined), placeholderData: keepPreviousData });
  const log = useInfiniteQuery(auditLogQuery({ instance: true }, filters));
  const events = useMemo(() => log.data?.pages.flatMap((p) => p.data) ?? [], [log.data]);
  const matches = useMemo(() => found.data?.pages.flatMap((p) => p.data) ?? [], [found.data]);
  const listed = useMemo(() => new Set(matches.map((u) => u.id)), [matches]);
  // Only the people the user list doesn't name are looked up one by one, so that waits for the list to answer.
  const userIds = found.isPending
    ? []
    : unique([filters.actor, ...events.flatMap((e) => [e.actor.kind === "user" ? e.actor.id : null, e.target_kind === "user" ? e.target_id : null])]).filter(
        (id) => !listed.has(id),
      );
  const orgIds = unique(events.map((e) => (e.target_kind === "org" ? e.target_id : null)));
  const users = useQueries({ queries: userIds.map((id) => ({ ...instanceUserQuery(id), meta: { quiet: true } })), combine: loaded });
  const orgs = useQueries({ queries: orgIds.map((id) => ({ ...instanceOrgQuery(id), meta: { quiet: true } })), combine: loaded });
  const known = useMemo(() => new Map([...matches, ...users].map((u) => [u.id, u])), [matches, users]);
  const orgNames = useMemo(() => new Map(orgs.map((o) => [o.id, o.name])), [orgs]);
  const targetName = useCallback(
    (kind: string, id: string) => (kind === "user" ? known.get(id)?.name : kind === "org" ? orgNames.get(id) : undefined),
    [known, orgNames],
  );
  const shared = useMemo(() => {
    const people = events.flatMap((e) => [known.get(e.actor.id ?? ""), known.get(e.target_id ?? "")]);
    return sharedNames([session.user, ...people.filter((u) => u !== undefined)]);
  }, [events, known, session.user]);
  const partyLabel = useCallback(
    (p: PartyRef): PartyLabel => {
      if (p.kind === "system") return { name: t("instance.system", "System"), you: false };
      if (p.kind === "user" && p.id === session.user.id) return userLabel(session.user, true);
      const user = p.kind === "user" ? known.get(p.id ?? "") : undefined;
      if (user) return userLabel(user, false, shared);
      if (p.kind === "user") return { name: p.id ?? t("instance.aUser", "A user"), you: false };
      return { name: p.id ?? p.kind, you: false };
    },
    [known, session.user, shared],
  );
  const selected = filters.actor ? known.get(filters.actor) : undefined;
  const actors = [...(selected && !matches.some((u) => u.id === selected.id) ? [selected] : []), ...matches];
  return (
    <InstancePage
      title={t("instance.auditLog", "Audit log")}
      // Instance admins hold every instance right, `instance.audit_log.export` included.
      actions={<AuditExportButton scope={{ instance: true }} filters={filters} />}
    >
      <PageSection title={t("kaeso.audit.changes", "Recorded changes")}>
        <AuditLog
          scope={{ instance: true }}
          search={search}
          onSearch={(next) => void navigate({ to: "/settings/instance/audit-log", search: next, replace: true })}
          partyLabel={partyLabel}
          actors={actors}
          onActorSearch={setActorQuery}
          actorsLoading={found.isFetching}
          targetName={targetName}
          targetHref={targetHref}
        />
      </PageSection>
    </InstancePage>
  );
}
