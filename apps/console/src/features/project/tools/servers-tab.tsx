import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import {
  AlertDialog,
  AppFrame,
  Button,
  Combobox,
  DialogScope,
  Empty,
  Link,
  List,
  Menu,
  Meter,
  Popover,
  Select,
  Status,
  Text,
  Toolbar,
  icons,
} from "@logicplanes/kaeso-ui";
import { docsPage } from "~/format/docs";
import { api, data } from "~/api/client";
import type { ProjectMcpServerView } from "~/api/generated/types";
import { projectToolViews } from "~/api/queries/invalidation";
import { mcpServersQuery } from "~/api/queries/mcp-servers";
import { projectServersQuery } from "~/api/queries/tools";
import { useApiMutation } from "~/auth/mutation";
import { useNeedsRight } from "~/auth/needs-right";
import { useProjectRights } from "~/auth/rights";
import { useOrgRights } from "~/auth/session";
import { LoadFailed, type Retryable } from "~/features/org/load-failed";
import { compareNames } from "~/format/collate";
import { t } from "~/i18n";
import { LastUsed } from "~/kaeso/last-used";
import { hostOf, projectServerWord } from "~/kaeso/mcp-servers";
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
  onTools: () => void;
}) {
  const rights = useProjectRights(org, project);
  const phone = usePhone();
  const canManage = rights.has("tools.manage");
  const servers = useQuery(projectServersQuery(org, project));
  const [stopping, setStopping] = useState<ProjectMcpServerView | null>(null);
  const [stopOpen, setStopOpen] = useState(false);
  const sort = search.sort ?? "name";
  const list = servers.data ?? [];
  return (
    <>
      <AppFrame.Body
        padding="list"
        top={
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
            {!phone && (
              <>
                <Toolbar.Spacer />
                <UseServer org={org} project={project} />
              </>
            )}
          </Toolbar>
        }
      >
        <Servers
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
  list,
  pending,
  failed,
  canManage,
  onTools,
  onStop,
}: {
  list: ProjectMcpServerView[];
  pending: boolean;
  failed: Retryable | undefined;
  canManage: boolean;
  onTools: () => void;
  onStop: (s: ProjectMcpServerView) => void;
}) {
  if (failed) return <LoadFailed query={failed} title={t("project.tools.serversFailed", "The servers couldn't load")} />;
  return (
    <List
      density="comfortable"
      wrapSubtitle
      aria-label={t("project.tools.tabServers", "Servers")}
      loading={pending}
      ghost={{ meta: 2 }}
      empty={
        <Empty
          title={t("project.tools.noServers", "No servers yet")}
          description={t("project.tools.noServersHint", "Use one of your organization's MCP servers to offer its tools.")}
          actions={
            <Link variant="action" href={docsPage("/console/mcp-servers")} external>
              {t("project.tools.readAboutServers", "Read about MCP servers")}
            </Link>
          }
        />
      }
      onOpen={onTools}
      items={list.map((s) => {
        const word = projectServerWord(s);
        return {
          id: s.id,
          textValue: s.name,
          title: s.name,
          subtitle: hostOf(s.url),
          meta: (
            <span className="flex flex-wrap items-center gap-x-16 gap-y-4">
              <Status tone={word.tone} className="shrink-0 text-nowrap">
                {word.label}
              </Status>
              <span className="flex shrink-0 items-center gap-8">
                <Text variant="small" tone="secondary" tabular className="text-nowrap">
                  {t("project.tools.onCount", "{on} of {total} on", { on: s.tools_on, total: s.tools })}
                </Text>
                <Meter
                  tone="neutral"
                  value={s.tools ? s.tools_on / s.tools : 0}
                  aria-label={t("project.tools.onCount", "{on} of {total} on", { on: s.tools_on, total: s.tools })}
                  className="hidden w-80 md:flex"
                />
              </span>
              {s.calls_7d != null && (
                <Text variant="small" tone="secondary" tabular className="shrink-0 text-nowrap sm:max-md:hidden">
                  {t("project.tools.calls7dCount", "{count, plural, one {# call} other {# calls}} in 7 days", { count: s.calls_7d })}
                </Text>
              )}
            </span>
          ),
          date: <LastUsed at={s.last_call_at} />,
          ...(canManage
            ? {
                actions: (
                  <Menu>
                    <Menu.Trigger>
                      <Button
                        variant="ghost"
                        icon={icons.more}
                        size="xs"
                        aria-label={t("project.tools.serverActions", "Actions for {name}", { name: s.name })}
                      />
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
        };
      })}
    />
  );
}

function setServers(org: string, project: string, servers: string[]) {
  return api.PUT("/platform/v1/orgs/{org}/projects/{project}/mcp-servers", { params: { path: { org, project } }, body: { servers } });
}

/** Takes one of the organization's servers into the project: in the tab's toolbar, or as a phone's `primary` button beside the title. */
export function UseServer({ org, project, primary = false }: { org: string; project: string; primary?: boolean }) {
  const canManage = useProjectRights(org, project).has("tools.manage");
  const canPick = useOrgRights(org).has("mcp_servers.view");
  const needs = useNeedsRight(org);
  const servers = useQuery(projectServersQuery(org, project));
  const used = servers.data ?? [];
  const [open, setOpen] = useState(false);
  const all = useQuery({ ...mcpServersQuery(org), enabled: open });
  const options = (all.data ?? []).filter((s) => !used.some((u) => u.id === s.id)).map((s) => ({ value: s.id, label: s.name, description: hostOf(s.url) }));
  const add = useApiMutation({
    mutationFn: async (server: { id: string; name: string }) => data(await setServers(org, project, [...used.map((u) => u.id), server.id])),
    invalidates: [projectToolViews(org)],
    onSuccess: (_list, server) => {
      setOpen(false);
      toast(t("project.tools.serverUsed", "{name} is in use; turn its tools on", { name: server.name }));
    },
  });
  const label = t("project.tools.useServer", "Use a server");
  if (!canManage || (primary && !canPick)) return null;
  if (!canPick)
    return (
      <Button size="sm" leadingIcon={icons.add} disabled disabledReason={needs("mcp_servers.view")}>
        {label}
      </Button>
    );
  return (
    <Popover open={open} onOpenChange={setOpen}>
      <Popover.Trigger>
        <Button size="sm" {...(primary ? { variant: "primary" as const } : {})} leadingIcon={icons.add} loading={add.isPending}>
          {label}
        </Button>
      </Popover.Trigger>
      <Popover.Content aria-label={label} align="end">
        <div className="w-320 max-w-full max-sm:w-full">
          <Combobox
            aria-label={t("project.tools.server", "Server")}
            placeholder={t("project.tools.pickServer", "Find a server")}
            options={options}
            loading={all.isPending}
            emptyText={t("project.tools.noOtherServers", "Every server of the organization is in use.")}
            value={null}
            onValueChange={(v) => {
              const picked = options.find((o) => o.value === v);
              if (picked) add.mutate({ id: picked.value, name: picked.label });
            }}
          />
        </div>
      </Popover.Content>
    </Popover>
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
