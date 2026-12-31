import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { AlertDialog, AppFrame, Button, DialogScope, Empty, Link, List, Menu, SearchMenu, Select, Text, Toolbar, icons } from "@logicplanes/kaeso-ui";
import { handsOver } from "@logicplanes/kaeso-ui/utils";
import { formatRelative } from "@logicplanes/kaeso-ui/format";
import { docsPage } from "~/format/docs";
import { api, data } from "~/api/client";
import type { ProjectMcpServerView } from "~/api/generated/types";
import { projectToolViews } from "~/api/queries/invalidation";
import { mcpServersQuery } from "~/api/queries/mcp-servers";
import { projectServersQuery, projectToolsQuery } from "~/api/queries/tools";
import { useApiMutation } from "~/auth/mutation";
import { useNeedsRight } from "~/auth/needs-right";
import { useProjectRights } from "~/auth/rights";
import { useOrgRights } from "~/auth/session";
import { LoadFailed, type Retryable } from "~/features/org/load-failed";
import { compareNames } from "~/format/collate";
import { t } from "~/i18n";
import { hostOf } from "~/kaeso/mcp-servers";
import { ServerState, needsOf, offeredOf } from "~/kaeso/server-state";
import { Calls, ServerMark } from "~/kaeso/tool-facts";
import type { SearchPatch } from "~/search";
import { toast } from "~/shell/toast";
import { usePhone } from "~/shell/use-phone";
import type { ToolsSearch } from "./tools-page";
import { tRich } from "~/i18n/rich";
import { Named } from "~/kaeso/named";

export type ServersSort = "name" | "calls" | "used" | "on";

function sorted(list: ProjectMcpServerView[], sort: ServersSort): ProjectMcpServerView[] {
  const byName = (a: ProjectMcpServerView, b: ProjectMcpServerView) => compareNames(a.name, b.name);
  const by = {
    name: byName,
    calls: (a: ProjectMcpServerView, b: ProjectMcpServerView) => (b.calls_7d ?? -1) - (a.calls_7d ?? -1) || byName(a, b),
    used: (a: ProjectMcpServerView, b: ProjectMcpServerView) => (b.last_call_at ?? "").localeCompare(a.last_call_at ?? "") || byName(a, b),
    on: (a: ProjectMcpServerView, b: ProjectMcpServerView) => b.tools_on - a.tools_on || b.tools - a.tools || byName(a, b),
  }[sort];
  return [...list].sort(by);
}

export function ServersTab({
  org,
  project,
  search,
  setSearch,
  onTools,
}: {
  org: string;
  project: string;
  search: ToolsSearch;
  setSearch: (patch: SearchPatch<ToolsSearch>) => void;
  onTools: (server: string) => void;
}) {
  const rights = useProjectRights(org, project);
  const canManage = rights.has("tools.manage");
  const servers = useQuery(projectServersQuery(org, project));
  const [stopping, setStopping] = useState<ProjectMcpServerView | null>(null);
  const [stopOpen, setStopOpen] = useState(false);
  const sort = search.sort ?? "name";
  const tools = useQuery(projectToolsQuery(org, project));
  const list = (servers.data ?? []).map((s) => ({ ...s, tools_on: offeredOf(s, tools.data) }));
  return (
    <>
      <AppFrame.Body
        padding="list"
        top={
          servers.data?.length !== 0 && (
            <Toolbar aria-label={t("project.tools.serversToolbar", "Servers")}>
              <Select
                aria-label={t("project.tools.sort", "Sort")}
                size="sm"
                icon={icons.sort}
                value={sort}
                onValueChange={(v) => setSearch({ sort: v === "calls" || v === "used" || v === "on" ? v : undefined })}
                options={[
                  { value: "name", label: t("project.tools.sortName", "Name") },
                  { value: "calls", label: t("project.tools.sortCalls", "Calls in 7 days") },
                  { value: "used", label: t("project.tools.sortUsed", "Last used") },
                  { value: "on", label: t("project.tools.sortOn", "Tools on") },
                ]}
              />
            </Toolbar>
          )
        }
      >
        <Servers
          org={org}
          project={project}
          list={sorted(list, sort)}
          pending={servers.isPending}
          failed={servers.isError ? servers : undefined}
          canManage={canManage}
          onTools={onTools}
          onStop={(s) => {
            setStopping(s);
            setStopOpen(true);
          }}
        />
      </AppFrame.Body>
      {stopping && (
        <DialogScope open={stopOpen}>
          <StopUsing org={org} project={project} server={stopping} used={list} open={stopOpen} onOpenChange={setStopOpen} />
        </DialogScope>
      )}
    </>
  );
}

function Servers({
  org,
  project,
  list,
  pending,
  failed,
  canManage,
  onTools,
  onStop,
}: {
  org: string;
  project: string;
  list: ProjectMcpServerView[];
  pending: boolean;
  failed: Retryable | undefined;
  canManage: boolean;
  onTools: (server: string) => void;
  onStop: (s: ProjectMcpServerView) => void;
}) {
  const phone = usePhone();
  const counted = !phone && list.some((s) => s.calls_7d != null);
  if (failed) return <LoadFailed query={failed} title={t("project.tools.serversFailed", "The servers couldn't load")} />;
  return (
    <List
      density="comfortable"
      aria-label={t("project.tools.tabServers", "Servers")}
      loading={pending}
      headings={{
        title: t("project.tools.server", "Server"),
        date: t("project.tools.calls7dShort", "Calls, 7 days"),
        end: t("project.tools.sortOn", "Tools on"),
      }}
      ghost={{ leading: true, meta: 0, date: !phone, end: true }}
      empty={
        <Empty
          ref={handsOver}
          icon={icons.mcpServer}
          title={t("project.tools.noServers", "No servers yet")}
          description={t("project.tools.noServersHint", "Use one of your organization's MCP servers to offer its tools.")}
          actions={
            <>
              <UseServer org={org} project={project} />
              <Link variant="action" href={docsPage("/console/mcp-servers")} external>
                {t("project.tools.readAboutServers", "Read about MCP servers")}
              </Link>
            </>
          }
        />
      }
      onOpen={(item) => onTools(item.id)}
      items={list.map((s) => ({
        id: s.id,
        textValue: s.name,
        leading: <ServerMark name={s.name} size={32} />,
        title: (
          <Text truncate variant={phone ? "touch" : "body"} weight="medium">
            {s.name}
          </Text>
        ),
        subtitle: phone && needsOf(s).length > 0 ? undefined : usedAt(s),
        badges: phone && needsOf(s).length === 0 ? undefined : <ServerState org={org} server={s} first={phone} />,
        ...(counted ? { date: <Calls count={s.calls_7d} /> } : {}),
        end: (
          <Text variant="small" tone="secondary" tabular>
            {t("project.tools.onCount", "{on} of {total} on", { on: s.tools_on, total: s.tools })}
          </Text>
        ),
        ...(canManage
          ? {
              actions: (
                <Menu>
                  <Menu.Trigger>
                    <Button variant="ghost" icon={icons.more} size="xs" aria-label={t("project.tools.serverActions", "Actions for {name}", { name: s.name })} />
                  </Menu.Trigger>
                  <Menu.Content align="end">
                    <Menu.Item icon={icons.delete} variant="danger" onClick={() => onStop(s)}>
                      {t("project.tools.stopUsing", "Stop using")}
                    </Menu.Item>
                  </Menu.Content>
                </Menu>
              ),
            }
          : {}),
      }))}
    />
  );
}

/** Where a server answers and when it was last called, on one line; without request logs only the first is known. */
function usedAt(s: ProjectMcpServerView): string {
  const host = hostOf(s.url);
  if (s.last_call_at) return t("project.tools.hostUsed", "{host} · used {when}", { host, when: formatRelative(s.last_call_at) });
  return s.calls_7d == null ? host : t("project.tools.hostUnused", "{host} · not used in 7 days", { host });
}

function setServers(org: string, project: string, servers: string[]) {
  return api.PUT("/platform/v1/orgs/{org}/projects/{project}/mcp-servers", { params: { path: { org, project } }, body: { servers } });
}

/** Takes one of the organization's servers into the project: what the tab of servers is for, so its page's first button. */
export function UseServer({ org, project }: { org: string; project: string }) {
  const canManage = useProjectRights(org, project).has("tools.manage");
  const canPick = useOrgRights(org).has("mcp_servers.view");
  const needs = useNeedsRight(org);
  const servers = useQuery(projectServersQuery(org, project));
  const used = servers.data ?? [];
  const [open, setOpen] = useState(false);
  const all = useQuery({ ...mcpServersQuery(org), enabled: open });
  const others = (all.data ?? []).filter((s) => !used.some((u) => u.id === s.id));
  const add = useApiMutation({
    mutationFn: async (server: { id: string; name: string }) => data(await setServers(org, project, [...used.map((u) => u.id), server.id])),
    invalidates: [projectToolViews(org)],
    onSuccess: (_list, server) => {
      toast(t("project.tools.serverUsed", "{name} is in use; turn its tools on", { name: server.name }));
    },
  });
  const label = t("project.tools.useServer", "Use a server");
  if (!canManage) return null;
  if (!canPick)
    return (
      <Button size="sm" leadingIcon={icons.add} disabled disabledReason={needs("mcp_servers.view")}>
        {label}
      </Button>
    );
  return (
    <SearchMenu
      title={label}
      align="end"
      placeholder={t("project.tools.pickServer", "Find a server")}
      emptyText={t("project.tools.noOtherServers", "Every server of the organization is in use.")}
      loading={all.isPending}
      onOpenChange={setOpen}
      groups={[{ id: "servers", items: others.map((s) => ({ value: s.id, label: s.name, hint: hostOf(s.url) })) }]}
      onSelect={(id) => {
        const picked = others.find((s) => s.id === id);
        if (picked) add.mutate({ id: picked.id, name: picked.name });
      }}
      trigger={
        <Button size="sm" variant="primary" leadingIcon={icons.add} loading={add.isPending}>
          {label}
        </Button>
      }
    />
  );
}

function StopUsing({
  org,
  project,
  server,
  used,
  open,
  onOpenChange,
}: {
  org: string;
  project: string;
  server: ProjectMcpServerView;
  used: ProjectMcpServerView[];
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const stop = useApiMutation({
    mutationFn: async () =>
      data(
        await setServers(
          org,
          project,
          used.filter((u) => u.id !== server.id).map((u) => u.id),
        ),
      ),
    invalidates: [projectToolViews(org)],
    onSuccess: () => {
      onOpenChange(false);
      toast(t("project.tools.serverStopped", "{name} isn't used anymore", { name: server.name }));
    },
    onError: () => onOpenChange(false),
  });
  return (
    <AlertDialog
      open={open}
      onOpenChange={onOpenChange}
      tone="danger"
      title={t("project.tools.stopTitle", "Stop using server?")}
      description={tRich("project.tools.stopHint", "The tools of {name} leave this project's portal; used again, every tool starts off.", {
        name: <Named>{server.name}</Named>,
      })}
      confirmLabel={t("project.tools.stopUsing", "Stop using")}
      loading={stop.isPending}
      onConfirm={() => stop.mutateAsync()}
    />
  );
}
