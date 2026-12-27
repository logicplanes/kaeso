import { useQueries, useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import {
  Avatar,
  Button,
  CellInset,
  DashboardCell,
  Empty,
  ProviderBadge,
  RankList,
  Sparkline,
  Status,
  Text,
  icons,
  wholeShares,
  type RankItem,
} from "@logicplanes/kaeso-ui";
import { formatRelative } from "@logicplanes/kaeso-ui/format";
import { orgCredentialsQuery } from "~/api/queries/credentials";
import { mcpServersQuery } from "~/api/queries/mcp-servers";
import { newestModelsQuery } from "~/api/queries/models";
import { invitesQuery, orgMembersQuery } from "~/api/queries/orgs";
import { orgProjectsQuery } from "~/api/queries/projects";
import { projectUsageQuery } from "~/api/queries/usage";
import { useOrgRights, useSession } from "~/auth/session";
import { ProjectPicture } from "~/kaeso/project-picture";
import { t } from "~/i18n";
import { grantLabel } from "~/kaeso/grant";
import { statusWord } from "~/kaeso/mcp-servers";
import { CellEmpty } from "~/kaeso/overview/cell-empty";
import { LEAD_ROWS } from "~/kaeso/overview/glance-pending";
import type { Home } from "~/kaeso/overview/home";
import { formatRate, METRICS, rankedBy } from "~/kaeso/overview/metrics";
import { RecentChanges } from "~/kaeso/overview/recent-changes";
import { cellSpan } from "~/kaeso/overview/spans";
import { useProviders } from "~/kaeso/providers";
import { byBucket } from "~/kaeso/usage-panels";
import { orgPath, projectPath } from "~/shell/pages";
import { usePhone } from "~/shell/use-phone";
import { NewModels } from "./home-news";
import { stopped } from "./key-state";

const REFRESH = 30_000;
const ROWS = 4;

type CellProps = { org: string; home: Home; className: string };

export function OrgGlance({ org, home, narrow }: { org: string; home: Home; narrow: boolean }) {
  const rights = useOrgRights(org);
  const projects = useQuery(orgProjectsQuery(org, true));
  const first = projects.data?.find((p) => !p.archived_at);
  // The models only add to the page: when they can't load, their cell stays away.
  const news = useQuery({ ...newestModelsQuery(org, first?.id ?? ""), enabled: !!first, retry: false });
  const cells = [
    ...(rights.has("audit_log.view") ? [ChangesCell] : []),
    ...(rights.has("provider_credentials.view") ? [ProvidersCell] : []),
    ...(rights.has("mcp_servers.view") ? [McpCell] : []),
    ...(rights.has("members.view") ? [MembersCell] : []),
  ];
  const count = cells.length + (first && !news.isError ? 1 : 0);
  return (
    <>
      <ProjectsCell org={org} home={home} narrow={narrow} />
      {cells.map((Cell, i) => (
        <Cell key={i} org={org} home={home} className={cellSpan(i, count)} />
      ))}
      {first && count > cells.length && <NewModels org={org} project={first.id} className={cellSpan(count - 1, count)} />}
    </>
  );
}

function ProjectsCell({ org, home, narrow }: { org: string; home: Home; narrow: boolean }) {
  const rights = useOrgRights(org);
  const navigate = useNavigate();
  const phone = usePhone();
  const { canUsage, from, today, metric, money } = home;
  const m = METRICS[metric];
  // A phone and a narrow cell have no room for the trends: leaving them out gives their column to the project's name.
  const trends = !phone && !narrow;
  const projects = useQuery(orgProjectsQuery(org, true));
  const byProject = home.ranking;
  const usageOf = (id: string) => byProject.data?.find((r) => r.key === id);
  const rankOf = (id: string) => {
    const row = usageOf(id);
    return row ? m.rank(row) : 0;
  };
  const ranked = byProject.data ?? [];
  const shares = new Map(wholeShares(ranked.map(m.rank)).map((share, i) => [ranked[i]?.key, share]));
  const shown = (projects.data ?? [])
    .filter((p) => !p.archived_at)
    .sort((a, b) => rankOf(b.id) - rankOf(a.id) || a.name.localeCompare(b.name))
    .slice(0, LEAD_ROWS);
  // Which projects stand here is settled by their usage; before it, the trends would be asked for the first ones by name.
  const settled = !byProject.isPending;
  const daily = useQueries({
    queries: shown.map((p) => {
      const q = projectUsageQuery(org, p.id, from, today, "day");
      return { ...q, enabled: canUsage && trends && settled, refetchInterval: REFRESH, retry: false };
    }),
  });
  const items: RankItem[] = shown.map((p, i) => {
    const amount = rankOf(p.id);
    const row = usageOf(p.id);
    // Of the failures the rate says more than the share: one project often has nearly all of both.
    const part = metric === "errors" ? (row?.requests ? formatRate(row.errors / row.requests) : "") : amount > 0 ? shares.get(p.id) : "";
    return {
      id: p.id,
      label: (
        <>
          <ProjectPicture org={org} project={p} />
          <span className="min-w-0 truncate">{p.name}</span>
        </>
      ),
      ...(canUsage
        ? {
            secondary: !trends ? (
              part
            ) : (
              <span className="flex items-center justify-end gap-16">
                <span className="flex w-120 items-center">
                  {daily[i]?.data && (
                    <Sparkline
                      values={byBucket(daily[i].data, from, today).map((d) => m.of(d.row))}
                      fluid
                      color={m.color}
                      fromZero={metric === "errors"}
                      aria-label={t("kaeso.home.projectTrend", "{project}: {metric} per day", { project: p.name, metric: m.label() })}
                    />
                  )}
                </span>
                <span className="w-48">{part}</span>
              </span>
            ),
            value: byProject.isLoadingError ? "—" : m.formatRank(amount, money),
            share: amount,
          }
        : {}),
    };
  });
  const total = projects.data?.filter((p) => !p.archived_at).length ?? 0;
  return (
    <DashboardCell
      className={!canUsage ? "col-span-full" : narrow ? "@dashboard-3:col-span-1" : "@dashboard-3:col-span-2"}
      title={canUsage ? rankedBy("project", metric) : t("common.projects", "Projects")}
      {...(canUsage ? { href: home.link({ view: "projects", metric }) } : {})}
      actions={
        <Button size="sm" variant="quiet" href={`${orgPath(org)}/projects`}>
          {total > LEAD_ROWS ? t("orgHome.allCount", "All {count}", { count: total }) : t("orgHome.allProjects", "All projects")}
        </Button>
      }
    >
      {!projects.isPending && !projects.isError && total === 0 ? (
        <CellInset>
          <Empty
            size="compact"
            title={rights.has("projects.view.all") ? t("orgHome.noProjectsYet", "No projects yet") : t("orgHome.noProjects", "No projects you can see")}
            description={
              rights.has("projects.view.all")
                ? t("orgHome.noProjectsYetHint", "A project holds the keys, models and limits of one app or team.")
                : t("orgHome.noProjectsHint", "Projects you belong to are listed here.")
            }
            actions={
              rights.has("projects.create") && (
                <Button size="sm" leadingIcon={icons.add} href={`${orgPath(org)}/projects?create=true`}>
                  {t("orgHome.createProject", "Create project")}
                </Button>
              )
            }
          />
        </CellInset>
      ) : (
        <RankList
          aria-label={t("common.projects", "Projects")}
          items={items}
          fill
          loading={projects.isPending || (canUsage && byProject.isPending)}
          error={projects.isError}
          onRetry={projects.refetch}
          // As many as there are, so nothing under the list moves when their usage is in.
          rows={Math.min(LEAD_ROWS, total || LEAD_ROWS)}
          onOpen={(id) => void navigate({ href: `${projectPath(org, id)}${home.chosen && `?${home.chosen}`}` })}
        />
      )}
    </DashboardCell>
  );
}

function ProvidersCell({ org, className }: CellProps) {
  const rights = useOrgRights(org);
  const providers = useProviders(org);
  const navigate = useNavigate();
  const keys = useQuery(orgCredentialsQuery(org));
  // A key its provider turns away comes first, whenever it last worked.
  const list = [...(keys.data ?? [])].sort((a, b) => Number(!!stopped(b)) - Number(!!stopped(a)) || (b.last_used_at ?? "").localeCompare(a.last_used_at ?? ""));
  const none = keys.data?.length === 0;
  return (
    <DashboardCell
      className={className}
      title={
        list.length
          ? t("orgHome.home.providerKeys", "{count, plural, one {# provider key} other {# provider keys}}", { count: list.length })
          : t("orgHome.home.providerKeysTitle", "Provider keys")
      }
      actions={
        !none ? (
          <Button size="sm" variant="quiet" href={`${orgPath(org)}/providers`}>
            {t("project.home.manage", "Manage")}
          </Button>
        ) : (
          rights.has("provider_credentials.create") && (
            <Button size="sm" variant="quiet" href={`${orgPath(org)}/providers?add=true`}>
              {t("orgHome.addProviderKey", "Add provider key")}
            </Button>
          )
        )
      }
    >
      {none ? (
        <CellEmpty>{t("orgHome.home.noProviderKeys", "No provider key yet; Kaeso needs one to call models")}</CellEmpty>
      ) : (
        <RankList
          aria-label={t("shell.page.providers", "Providers")}
          loading={keys.isPending}
          error={keys.isError}
          onRetry={keys.refetch}
          items={list.slice(0, ROWS).map((k) => ({
            id: k.id,
            label: (
              <>
                <ProviderBadge provider={k.provider} size="sm" decorative />
                <span className="min-w-0 truncate">{providers.name(k.provider)}</span>
                {k.name && (
                  // From no width at all, the key's name gives way before the provider's.
                  <Text variant="small" tone="secondary" truncate className="flex-1">
                    {k.name}
                  </Text>
                )}
              </>
            ),
            secondary: stopped(k) ? (
              <Status tone="warning" size="sm">
                {stopped(k)}
              </Status>
            ) : k.last_used_at ? (
              formatRelative(k.last_used_at)
            ) : (
              t("project.home.neverUsed", "Never used")
            ),
          }))}
          rows={ROWS}
          onOpen={() => void navigate({ href: `${orgPath(org)}/providers` })}
        />
      )}
    </DashboardCell>
  );
}

function McpCell({ org, className }: CellProps) {
  const rights = useOrgRights(org);
  const navigate = useNavigate();
  const servers = useQuery(mcpServersQuery(org));
  const list = servers.data ?? [];
  const none = servers.data?.length === 0;
  return (
    <DashboardCell
      className={className}
      title={
        list.length
          ? t("orgHome.mcpCount", "{count, plural, one {# MCP server} other {# MCP servers}}", { count: list.length })
          : t("shell.page.mcpServers", "MCP servers")
      }
      actions={
        !none ? (
          <Button size="sm" variant="quiet" href={`${orgPath(org)}/mcp-servers`}>
            {t("project.home.manage", "Manage")}
          </Button>
        ) : (
          rights.has("mcp_servers.manage") && (
            <Button size="sm" variant="quiet" href={`${orgPath(org)}/mcp-servers?add=true`}>
              {t("orgHome.home.addMcp", "Add MCP server")}
            </Button>
          )
        )
      }
    >
      {none ? (
        <CellEmpty>{t("orgHome.home.noMcp", "No MCP server yet; one gives your apps tools to call")}</CellEmpty>
      ) : (
        <RankList
          aria-label={t("shell.page.mcpServers", "MCP servers")}
          loading={servers.isPending}
          error={servers.isError}
          onRetry={servers.refetch}
          items={list.slice(0, ROWS).map((s) => {
            const word = statusWord(s.status);
            return {
              id: s.id,
              label: <span className="min-w-0 truncate">{s.name}</span>,
              secondary:
                s.status === "ok" && s.last_checked_at ? (
                  formatRelative(s.last_checked_at)
                ) : (
                  <Status tone={word.tone} size="sm">
                    {word.label}
                  </Status>
                ),
            };
          })}
          rows={ROWS}
          onOpen={(id) => void navigate({ href: `${orgPath(org)}/mcp-servers?server=${encodeURIComponent(id)}` })}
        />
      )}
    </DashboardCell>
  );
}

function MembersCell({ org, home, className }: CellProps) {
  const session = useSession();
  const navigate = useNavigate();
  const members = useQuery(orgMembersQuery(org));
  const invites = useQuery(invitesQuery(org, true));
  const list = members.data ?? [];
  const pending = invites.data?.length ?? 0;
  const href = `/settings/orgs/${org}/members`;
  return (
    <DashboardCell
      className={className}
      {...(home.canUsage ? { href: home.link({ view: "members", metric: home.metric }) } : {})}
      title={
        pending
          ? t("orgHome.membersInvited", "{count, plural, one {# member} other {# members}}, {pending} invited", { count: list.length, pending })
          : t("project.home.members", "{count, plural, one {# member} other {# members}}", { count: list.length })
      }
      actions={
        <Button size="sm" variant="quiet" href={href}>
          {t("project.home.manage", "Manage")}
        </Button>
      }
    >
      <RankList
        aria-label={t("common.members", "Members")}
        loading={members.isPending}
        error={members.isError}
        onRetry={members.refetch}
        items={list.slice(0, ROWS).map((m) => ({
          id: m.user.id,
          label: (
            <>
              <Avatar name={m.user.name} size={20} decorative {...(m.user.avatar_url ? { src: m.user.avatar_url } : {})} />
              <span className="min-w-0 truncate">
                {m.user.id === session.user.id ? t("orgHome.nameYou", "{name} (you)", { name: m.user.name }) : m.user.name}
              </span>
            </>
          ),
          secondary: grantLabel(m.grant),
        }))}
        rows={ROWS}
        empty={t("project.home.noMembers", "No members yet")}
        onOpen={() => void navigate({ href })}
      />
    </DashboardCell>
  );
}

function ChangesCell({ org, className }: CellProps) {
  const rights = useOrgRights(org);
  const members = useQuery({ ...orgMembersQuery(org), enabled: rights.has("members.view") });
  const nameOf = (id: string | null | undefined) => members.data?.find((m) => m.user.id === id)?.user.name ?? t("orgHome.serviceAccount", "Service account");
  const href = `/settings/orgs/${org}/audit-log`;
  return (
    <DashboardCell
      className={className}
      title={t("kaeso.home.recentChanges", "Recent changes")}
      actions={
        <Button size="sm" variant="quiet" href={href}>
          {t("project.home.auditLog", "Audit log")}
        </Button>
      }
    >
      <RecentChanges scope={{ org }} href={href} actorName={(e) => nameOf(e.actor.id)} rows={ROWS} />
    </DashboardCell>
  );
}
