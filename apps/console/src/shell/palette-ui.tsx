import { useCallback, useMemo } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { CommandPalette, icons, useTheme, type CommandGroup, type CommandItem } from "@logicplanes/kaeso-ui";
import { formatNumber } from "@logicplanes/kaeso-ui/format";
import type { KeyView } from "~/api/generated/types";
import { withoutSecret } from "~/format/key-secret";
import { useDebounced } from "./use-debounced";
import { firstKeysQuery, keySearchQuery } from "~/api/queries/keys";
import { projectMembersQuery, serviceAccountsQuery } from "~/api/queries/members";
import { catalogueQuery } from "~/api/queries/models";
import { orgProjectsQuery, projectQuery } from "~/api/queries/projects";
import { orgMembersQuery, platformKeysQuery } from "~/api/queries/orgs";
import { orgCredentialsQuery } from "~/api/queries/credentials";
import { useMemberships, useOrgRights, useRequestLogs, useSession } from "~/auth/session";
import { openDocs } from "~/format/docs";
import { t } from "~/i18n";
import { useCreateAction } from "./create-action";
import { openFeedback } from "./feedback-host";
import { readLast } from "./last";
import { ORG_AREA_PAGES, orgPath, projectPath } from "./pages";
import { useProjectPages } from "./project-pages";
import { readRecent, recentHint, type RecentIcons } from "./recent";
import { ABOUT_PAGES, INSTANCE_PAGES, ORG_SETTINGS_PAGES, accountPages } from "./settings-pages";
import { openShortcutSheet } from "./shortcuts-store";
import { useProjectRights } from "~/auth/rights";
import { portalUrl } from "~/kaeso/mcp-servers";
import { toast } from "./toast";
import { useShellParams } from "./params";

const orgKeywords = (id: string): string[] | undefined =>
  id === "overview"
    ? [t("shell.keyword.usage", "usage"), t("shell.keyword.cost", "cost"), t("shell.keyword.requests", "requests"), t("shell.keyword.tokens", "tokens")]
    : id === "providers"
      ? [t("shell.keyword.providerKeys", "provider keys"), t("shell.keyword.credentials", "credentials")]
      : id === "mcp-servers"
        ? [t("shell.keyword.tools", "tools"), t("shell.keyword.connectors", "connectors")]
        : undefined;

const RECENT_ICON: RecentIcons = {
  key: icons.key,
  model: icons.model,
  member: icons.member,
  "service-account": icons.serviceAccount,
  request: icons.requestLog,
};

export default function PaletteUI({
  open,
  onOpenChange,
  query,
  onQueryChange,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  query: string;
  onQueryChange: (query: string) => void;
}) {
  const close = useCallback(() => onOpenChange(false), [onOpenChange]);
  const { groups, orgContext, incomplete } = usePaletteGroups(close, open, query.trim());
  return (
    <CommandPalette
      open={open}
      onOpenChange={onOpenChange}
      query={query}
      onQueryChange={onQueryChange}
      hotkey={false}
      groups={groups}
      placeholder={
        orgContext ? t("shell.palette.orgPlaceholder", "Search pages, projects and members") : t("shell.palette.placeholder", "Search pages, keys and models")
      }
      emptyText={
        incomplete
          ? t("shell.palette.incomplete", "Not every key could be searched. Try again in a moment.")
          : t("shell.palette.empty", "Nothing matches. Try another word.")
      }
    />
  );
}

const FOUND = 20;

/**
 * The matches of every list in turn, so a word that many projects share doesn't push every key and model out. A list still loading
 * keeps its place free, or what it brings would push out a row someone has moved to.
 */
function fairly(lists: CommandItem[][], loading: number[] = []): { items: CommandItem[]; total: number } {
  const total = lists.reduce((n, list) => n + list.length, 0);
  const sizes = lists.map((list, i) => (loading.includes(i) ? FOUND : list.length));
  let room = Math.min(
    FOUND,
    sizes.reduce((n, size) => n + size, 0),
  );
  const taken = lists.map(() => 0);
  while (room > 0)
    sizes.forEach((size, i) => {
      if (room > 0 && (taken[i] ?? 0) < size) {
        taken[i] = (taken[i] ?? 0) + 1;
        room -= 1;
      }
    });
  return { items: lists.flatMap((list, i) => list.slice(0, taken[i])), total };
}

const foundLabel = (shown: number, total: number, more = false): string =>
  shown < total || more
    ? t("shell.palette.foundSome", "Find ({shown} of {total}; type more to narrow them down)", {
        shown,
        total: more ? `${formatNumber(total)}+` : formatNumber(total),
      })
    : t("shell.palette.find", "Find");

/** The project's keys a word finds: among the first ones at once, and from the server where there are more than those. */
function useFoundKeys(org: string, project: string, query: string, enabled: boolean): { found: KeyView[]; more: boolean; loading: boolean; failed: boolean } {
  const word = withoutSecret(query.trim()).slice(0, 100);
  const typed = useDebounced(word, 200);
  const first = useQuery({ ...firstKeysQuery(org, project), enabled });
  const beyond = first.data?.has_more === true;
  const searched = useQuery({ ...keySearchQuery(org, project, typed), enabled: enabled && beyond && typed.length > 0 });
  const held = (first.data?.data ?? []).filter((k) => [k.name, k.redacted].some((text) => text.toLowerCase().includes(word.toLowerCase())));
  if (!beyond) return { found: held, more: false, loading: first.isFetching, failed: false };
  const answer = typed === word ? searched.data : undefined;
  return { found: answer?.data ?? held, more: answer?.has_more ?? false, loading: !answer && !searched.isError, failed: !answer && searched.isError };
}

// A request's id as the gateway gives it in `kaeso-request-id`: `req_` and 26 characters of
// Kaeso's base32 alphabet.
const REQUEST_ID = /^req_[0-9a-hjkmnp-tv-z]{26}$/;

function useFindGroup(org: string, project: string, query: string, enabled: boolean, close: () => void): (CommandGroup & { incomplete: boolean }) | null {
  const navigate = useNavigate();
  const rights = useProjectRights(org, project);
  const requestLogs = useRequestLogs();
  const on = enabled && !!project && query.length > 0;
  const requestId = on && requestLogs && rights.has("logs.metadata.view") && REQUEST_ID.test(query.trim()) ? query.trim() : null;
  const named = useQuery({ ...projectQuery(org, project), enabled: !!requestId });
  const projects = useQuery({ ...orgProjectsQuery(org), enabled: on });
  const keys = useFoundKeys(org, project, query, on && rights.has("keys.all.view"));
  const models = useQuery({ ...catalogueQuery(org, project), enabled: on && rights.has("models.view") });
  const members = useQuery({ ...projectMembersQuery(org, project), enabled: on && rights.has("project.members.view") });
  const accounts = useQuery({ ...serviceAccountsQuery(org, project), enabled: on && rights.has("service_accounts.view") });
  if (!on) return null;
  const q = query.toLowerCase();
  const has = (...texts: (string | null | undefined)[]) => texts.some((text) => text?.toLowerCase().includes(q));
  const base = projectPath(org, project);
  const go = (href: string) => () => {
    close();
    void navigate({ href });
  };
  // The log is per project, so the hint says which project the id is looked up in.
  const opened: CommandItem[] = requestId
    ? [
        {
          id: `find:request:${requestId}`,
          label: t("shell.palette.openRequest", "Open request {id}", { id: requestId }),
          icon: icons.requestLog,
          hint: t("shell.palette.inProject", "In {project}", { project: named.data?.name ?? project }),
          keywords: [query],
          onSelect: go(`${base}/logs?log=${requestId}`),
        },
      ]
    : [];
  const { items, total } = fairly(
    [
      opened,
      (projects.data ?? [])
        .filter((p) => p.id !== project && has(p.name))
        .map((p) => ({
          id: `find:project:${p.id}`,
          label: p.name,
          icon: icons.project,
          hint: t("common.project", "Project"),
          keywords: [query],
          onSelect: go(projectPath(org, p.id)),
        })),
      keys.found.map((k) => ({
        id: `find:key:${k.id}`,
        label: k.name,
        icon: icons.key,
        hint: recentHint("key"),
        keywords: [query],
        onSelect: go(`${base}/keys?key=${k.id}`),
      })),
      (models.data ?? [])
        .filter((m) => has(m.model_id, m.effective.display_name))
        .map((m) => ({
          id: `find:model:${m.id}`,
          label: m.model_id,
          icon: icons.model,
          hint: recentHint("model"),
          keywords: [query],
          onSelect: go(`${base}/models?model=${m.id}`),
        })),
      (members.data ?? [])
        .filter((m) => has(m.user.name, m.user.email))
        .map((m) => ({
          id: `find:member:${m.user.id}`,
          label: m.user.name,
          icon: icons.member,
          hint: recentHint("member"),
          keywords: [query],
          onSelect: go(`${base}/members?member=${m.user.id}`),
        })),
      (accounts.data ?? [])
        .filter((a) => has(a.name))
        .map((a) => ({
          id: `find:sa:${a.id}`,
          label: a.name,
          icon: icons.serviceAccount,
          hint: recentHint("service-account"),
          keywords: [query],
          onSelect: go(`${base}/service-accounts?account=${a.id}`),
        })),
    ],
    [projects.isLoading, keys.loading, models.isLoading, members.isLoading, accounts.isLoading].flatMap((loads, i) => (loads ? [i + 1] : [])),
  );
  return {
    label: foundLabel(items.length, total, keys.more || keys.failed),
    items,
    incomplete: keys.failed,
    loading: projects.isFetching || keys.loading || models.isFetching || members.isFetching || accounts.isFetching,
  };
}

function useOrgFindGroup(org: string, query: string, enabled: boolean, close: () => void): CommandGroup | null {
  const navigate = useNavigate();
  const rights = useOrgRights(org);
  const on = enabled && !!org && query.length > 0;
  const projects = useQuery({ ...orgProjectsQuery(org), enabled: on });
  const members = useQuery({ ...orgMembersQuery(org), enabled: on && rights.has("members.view") });
  const platformKeys = useQuery({ ...platformKeysQuery(org, false), enabled: on && rights.has("platform_keys.view") });
  const providerKeys = useQuery({ ...orgCredentialsQuery(org), enabled: on && rights.has("provider_credentials.view") });
  if (!on) return null;
  const q = query.toLowerCase();
  const has = (...texts: (string | null | undefined)[]) => texts.some((text) => text?.toLowerCase().includes(q));
  const go = (href: string) => () => {
    close();
    void navigate({ href });
  };
  const { items, total } = fairly([
    (projects.data ?? [])
      .filter((p) => has(p.name))
      .map((p) => ({
        id: `find:project:${p.id}`,
        label: p.name,
        icon: icons.project,
        hint: t("common.project", "Project"),
        keywords: [query],
        onSelect: go(projectPath(org, p.id)),
      })),
    (members.data ?? [])
      .filter((m) => has(m.user.name, m.user.email))
      .map((m) => ({
        id: `find:org-member:${m.user.id}`,
        label: m.user.name,
        icon: icons.member,
        hint: recentHint("member"),
        keywords: [query],
        onSelect: go(`/settings/orgs/${org}/members?member=${m.user.id}`),
      })),
    (platformKeys.data ?? [])
      .filter((k) => has(k.name))
      .map((k) => ({
        id: `find:platform-key:${k.id}`,
        label: k.name,
        icon: icons.key,
        hint: t("shell.kind.platformKey", "Platform key"),
        keywords: [query],
        onSelect: go(`/settings/orgs/${org}/platform-keys`),
      })),
    (providerKeys.data ?? [])
      .filter((c) => has(c.name))
      .map((c) => ({
        id: `find:provider-key:${c.id}`,
        label: c.name,
        icon: icons.key,
        hint: t("shell.kind.providerKey", "Provider key"),
        keywords: [query],
        onSelect: go(`/orgs/${org}/providers`),
      })),
  ]);
  return {
    label: foundLabel(items.length, total),
    items,
    loading: projects.isFetching || members.isFetching || platformKeys.isFetching || providerKeys.isFetching,
  };
}

const PERIOD = ["period", "from", "to", "by", "metric"];

function samePage(org: string, from: string, to: string, at: { pathname: string; search: string }): string {
  const tail = at.pathname.slice(projectPath(org, from).length);
  const section = tail.split("/")[1] ?? "";
  if (section !== "analytics") return `${projectPath(org, to)}${section ? `/${section}` : ""}`;
  const kept = new URLSearchParams([...new URLSearchParams(at.search)].filter(([k]) => PERIOD.includes(k))).toString();
  return `${projectPath(org, to)}${tail}${kept ? `?${kept}` : ""}`;
}

function usePaletteGroups(close: () => void, open: boolean, query: string): { groups: CommandGroup[]; orgContext: boolean; incomplete: boolean } {
  const navigate = useNavigate();
  const params = useShellParams();
  const session = useSession();
  const memberships = useMemberships();
  const last = readLast();
  const org = params.org ?? last?.org ?? memberships[0]?.org_id ?? "";
  const project = params.project ?? (org === last?.org ? last?.project : undefined) ?? "";
  const projectRights = useProjectRights(org, project);
  const orgRights = useOrgRights(org);
  const projectPages = useProjectPages(org, project);
  const projects = useQuery({ ...orgProjectsQuery(org), enabled: !!org });
  const create = useCreateAction();
  const { setTheme } = useTheme();
  const orgContext = !!params.org && !params.project;
  const projectFind = useFindGroup(org, project, query, open && !orgContext, close);
  const orgFind = useOrgFindGroup(org, query, open && orgContext, close);

  const groups = useMemo(() => {
    const find = orgFind ?? projectFind;
    const go = (to: string) => () => {
      close();
      void navigate({ to });
    };
    const switchTo = (next: string) => () => {
      close();
      void navigate({ href: params.project ? samePage(org, params.project, next, window.location) : projectPath(org, next) });
    };
    const goto: CommandItem[] = [
      ...projectPages
        .filter(() => project && !orgContext)
        .map((p) => ({
          id: `page:${p.id}`,
          label: p.label(),
          icon: p.icon,
          hint: t("common.project", "Project"),
          shortcut: [["g"], [p.key]],
          onSelect: go(p.path ? `${projectPath(org, project)}/${p.path}` : projectPath(org, project)),
        })),
      ...ORG_AREA_PAGES.filter((p) => org && orgRights.has(p.right)).map((p) => ({
        id: `org:${p.id}`,
        label: p.label(),
        icon: p.icon,
        hint: t("common.organization", "Organization"),
        ...(orgKeywords(p.id) ? { keywords: orgKeywords(p.id) } : {}),
        onSelect: go(p.path ? `${orgPath(org)}/${p.path}` : orgPath(org)),
      })),
      ...ORG_SETTINGS_PAGES.filter((p) => org && (!p.right || orgRights.has(p.right))).map((p) => ({
        id: `org-settings:${p.id}`,
        label: p.label(),
        icon: p.icon,
        hint: t("shell.orgSettings", "Organization settings"),
        onSelect: go(`/settings/orgs/${org}/${p.path}`),
      })),
      ...accountPages().map((p) => ({
        id: `account:${p.id}`,
        label: p.label(),
        icon: p.icon,
        hint: t("shell.account", "Account"),
        onSelect: go(`/settings/account/${p.path}`),
      })),
      ...(session.user.is_instance_admin
        ? INSTANCE_PAGES.map((p) => ({
            id: `instance:${p.id}`,
            label: p.label(),
            icon: p.icon,
            hint: t("shell.instance", "Instance"),
            onSelect: go(`/settings/instance/${p.path}`),
          }))
        : []),
      ...ABOUT_PAGES.map((p) => ({
        id: `settings:${p.id}`,
        label: p.label(),
        icon: p.icon,
        hint: t("common.settings", "Settings"),
        keywords: [t("shell.keyword.version", "version"), t("shell.keyword.whatsNew", "what's new"), t("shell.keyword.license", "license")],
        onSelect: go(`/settings/${p.path}`),
      })),
    ];
    const groups: CommandGroup[] = [];
    const recent = open ? readRecent() : [];
    if (find) groups.push(find);
    if (recent.length)
      groups.push({
        label: t("shell.palette.recent", "Recent"),
        items: recent.map((r) => ({
          id: `recent:${r.kind}:${r.id}`,
          label: r.label,
          icon: RECENT_ICON[r.kind],
          hint: r.detail ? t("shell.palette.recentDetail", "{kind} · {detail}", { kind: recentHint(r.kind), detail: r.detail }) : recentHint(r.kind),
          onSelect: go(r.href),
        })),
      });
    groups.push({ label: t("shell.palette.goTo", "Go to"), items: goto });
    const base = project ? projectPath(org, project) : "";
    const label = {
      key: t("shell.create.key", "Create key"),
      models: t("shell.create.models", "Add models"),
      alias: t("shell.create.alias", "Create alias"),
      serviceAccount: t("shell.create.serviceAccount", "Create service account"),
      limit: t("shell.create.limit", "Add limit"),
      project: t("shell.create.project", "Create project"),
      invite: t("shell.create.invite", "Invite member"),
      mcpServer: t("shell.create.mcpServer", "Add MCP server"),
    };
    const creates: CommandItem[] = [
      ...(create && !create.disabledReason
        ? [{ id: "create:page", label: create.label, icon: icons.add, shortcut: ["c"], onSelect: () => (close(), create.run()) }]
        : []),
      ...(base && (projectRights.has("keys.own.create") || projectRights.has("keys.all.create")) && create?.label !== label.key
        ? [{ id: "create:key", label: label.key, icon: icons.key, onSelect: go(`${base}/keys?create=true`) }]
        : []),
      ...(base && projectRights.has("models.manage") && create?.label !== label.models
        ? [{ id: "create:model", label: label.models, icon: icons.model, onSelect: go(`${base}/models?add=true`) }]
        : []),
      ...(base && projectRights.has("models.manage") && create?.label !== label.alias
        ? [{ id: "create:alias", label: label.alias, icon: icons.alias, onSelect: go(`${base}/models/aliases/new`) }]
        : []),
      ...(base && projectRights.has("service_accounts.create") && create?.label !== label.serviceAccount
        ? [{ id: "create:sa", label: label.serviceAccount, icon: icons.serviceAccount, onSelect: go(`${base}/service-accounts?create=true`) }]
        : []),
      ...(base && projectRights.has("limits.manage") && create?.label !== label.limit
        ? [{ id: "create:limit", label: label.limit, icon: icons.limit, onSelect: go(`${base}/limits?add=true`) }]
        : []),
      ...(org && orgRights.has("projects.create") && create?.label !== label.project
        ? [{ id: "create:project", label: label.project, icon: icons.project, onSelect: go(`${orgPath(org)}/projects?create=true`) }]
        : []),
      ...(org && orgRights.has("members.invite") && create?.label !== label.invite
        ? [{ id: "create:invite", label: label.invite, icon: icons.mail, onSelect: go(`/settings/orgs/${org}/members?tab=invites&invite=true`) }]
        : []),
      ...(org && orgRights.has("mcp_servers.manage") && create?.label !== t("orgHome.mcp.add", "Add server")
        ? [{ id: "create:mcp-server", label: label.mcpServer, icon: icons.instance, onSelect: go(`${orgPath(org)}/mcp-servers?add=true`) }]
        : []),
    ];
    if (creates.length) groups.push({ label: t("common.create", "Create"), items: creates });
    if (base && projectRights.has("tools.view"))
      groups.push({
        label: t("shell.palette.actions", "Actions"),
        items: [
          {
            id: "copy:portal",
            label: t("shell.palette.copyPortal", "Copy portal address"),
            icon: icons.copy,
            keywords: [t("shell.keyword.mcp", "MCP"), t("shell.keyword.tools", "tools")],
            onSelect: () => {
              close();
              void navigator.clipboard.writeText(portalUrl(project)).then(() => toast(t("shell.palette.portalCopied", "Portal address copied")));
            },
          },
        ],
      });
    const switchItems: CommandItem[] = [];
    if (memberships.length > 1) {
      switchItems.push({
        id: "switch:org",
        label: t("shell.palette.switchOrg", "Switch organization"),
        icon: icons.organization,
        children: [
          {
            label: t("shell.organizations", "Organizations"),
            items: memberships.map((m) => ({
              id: `switch:org:${m.org_id}`,
              label: m.org_name,
              icon: icons.organization,
              onSelect: go(orgPath(m.org_id)),
            })),
          },
        ],
      });
    }
    const projectList = projects.data ?? [];
    if (projectList.length > 1 || (params.project && projectList.some((p) => p.id !== params.project))) {
      switchItems.push({
        id: "switch:project",
        label: t("shell.switchProject", "Switch project"),
        icon: icons.project,
        children: [
          {
            label: t("common.projects", "Projects"),
            items: projectList.map((p) => ({ id: `project:${p.id}`, label: p.name, icon: icons.project, onSelect: switchTo(p.id) })),
          },
        ],
      });
    }
    if (switchItems.length) groups.push({ label: t("shell.palette.switch", "Switch"), items: switchItems });
    groups.push({
      label: t("shell.palette.theme", "Theme"),
      items: [
        {
          id: "theme:system",
          label: t("shell.palette.systemTheme", "Use the system theme"),
          icon: icons.themeSystem,
          onSelect: () => (close(), setTheme("system")),
        },
        {
          id: "theme:light",
          label: t("shell.palette.lightTheme", "Use the light theme"),
          icon: icons.themeLight,
          onSelect: () => (close(), setTheme("light")),
        },
        { id: "theme:dark", label: t("shell.palette.darkTheme", "Use the dark theme"), icon: icons.themeDark, onSelect: () => (close(), setTheme("dark")) },
      ],
    });
    groups.push({
      label: t("shell.palette.help", "Help"),
      items: [
        {
          id: "help:shortcuts",
          label: t("shell.shortcuts.title", "Keyboard shortcuts"),
          icon: icons.keyboard,
          shortcut: ["?"],
          onSelect: () => (close(), openShortcutSheet()),
        },
        {
          id: "help:docs",
          label: t("account.about.docs", "Documentation"),
          icon: icons.externalLink,
          keywords: [t("shell.palette.help", "Help")],
          onSelect: () => (close(), openDocs("/")),
        },
        ...(session.feedback
          ? [{ id: "help:feedback", label: t("shell.feedback", "Send feedback"), icon: icons.mail, onSelect: () => (close(), openFeedback()) }]
          : []),
      ],
    });
    return groups;
  }, [
    close,
    params.project,
    create,
    orgFind,
    projectFind,
    memberships,
    navigate,
    open,
    org,
    orgContext,
    orgRights,
    project,
    projectPages,
    projectRights,
    projects.data,
    session.feedback,
    session.user.is_instance_admin,
    setTheme,
  ]);
  return { groups, orgContext, incomplete: projectFind?.incomplete ?? false };
}
