import { useCallback, useMemo } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { CommandPalette, icons, useTheme, type CommandGroup, type CommandItem, type IconData } from "@logicplanes/kaeso-ui";
import { copyText } from "@logicplanes/kaeso-ui/utils";
import type { KeyView } from "~/api/generated/types";
import { holdsKey, withoutSecret } from "~/format/key-secret";
import { useDebounced } from "./use-debounced";
import { firstKeysQuery, keySearchQuery } from "~/api/queries/keys";
import { projectMembersQuery, serviceAccountsQuery } from "~/api/queries/members";
import { catalogueQuery } from "~/api/queries/models";
import { orgProjectsQuery, projectQuery } from "~/api/queries/projects";
import { orgMembersQuery, platformKeysQuery } from "~/api/queries/orgs";
import { orgCredentialsQuery } from "~/api/queries/credentials";
import { providersQuery } from "~/api/queries/providers";
import { useMemberships, useOrgRights, useRequestLogs, useSession } from "~/auth/session";
import { openDocs } from "~/format/docs";
import { useViewAs } from "~/auth/view-as";
import { t } from "~/i18n";
import { useCreateAction } from "./create-action";
import { openFeedback } from "./feedback-host";
import { readLast, readRecentProjects } from "./last";
import { ORG_AREA_PAGES, orgPath, projectPath } from "./pages";
import { useProjectPages } from "./project-pages";
import { readRecent, recentHint, type RecentEntity, type RecentIcons } from "./recent";
import { samePage } from "./same-page";
import { settingsPath, useLastSettings, useSettingsGroups } from "./settings-groups";
import { openShortcutSheet } from "./shortcuts-store";
import { useProjectRights } from "~/auth/rights";
import { portalUrl } from "~/kaeso/mcp-servers";
import { providerCatalog } from "~/kaeso/providers";
import { toast } from "./toast";
import { useShellParams } from "./params";
import { pageWords } from "~/format/page-words";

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
  const { groups, elsewhere, orgContext, incomplete } = usePaletteGroups(close, open, query.trim());
  return (
    <CommandPalette
      open={open}
      onOpenChange={onOpenChange}
      query={query}
      onQueryChange={onQueryChange}
      hotkey={false}
      groups={groups}
      elsewhere={elsewhere}
      placeholder={
        orgContext ? t("shell.palette.orgPlaceholder", "Search pages, projects and members") : t("shell.palette.placeholder", "Search pages, keys and models")
      }
      emptyText={incomplete ? t("shell.palette.incomplete", "Not every key could be searched. Try again in a moment.") : undefined}
    />
  );
}

/** The project's keys, the first ones at once and, where there are more than those, what the server finds for the word. */
function useFoundKeys(org: string, project: string, query: string, enabled: boolean): { found: KeyView[]; more: boolean; loading: boolean; failed: boolean } {
  const word = withoutSecret(query.trim()).slice(0, 100);
  const typed = useDebounced(word, 200);
  const first = useQuery({ ...firstKeysQuery(org, project), enabled });
  const beyond = first.data?.has_more === true;
  const searched = useQuery({ ...keySearchQuery(org, project, typed), enabled: enabled && beyond && typed.length > 0 });
  const answer = typed === word && word ? searched.data : undefined;
  const held = first.data?.data;
  const found = useMemo(() => {
    const known = held ?? [];
    return [...known, ...(answer?.data ?? []).filter((k) => !known.some((h) => h.id === k.id))];
  }, [held, answer]);
  if (!beyond || !word) return { found, more: false, loading: enabled && first.isLoading, failed: false };
  return { found, more: answer?.has_more ?? false, loading: !answer && !searched.isError, failed: !answer && searched.isError };
}

// A request's id as the gateway gives it in `kaeso-request-id`: `req_` and 26 characters of
// Kaeso's base32 alphabet.
const REQUEST_ID = /^req_[0-9a-hjkmnp-tv-z]{26}$/;

interface Found {
  groups: CommandGroup[];
  incomplete: boolean;
  /** The request a pasted id names, which nothing else can be what was meant. */
  request?: CommandItem | undefined;
}
const NOTHING: Found = { groups: [], incomplete: false };

/** One kind of what a search looks through, once it is typed; a kind that loads keeps its place at the end meanwhile. */
const kind = (label: string, items: CommandItem[], loading: boolean): CommandGroup => ({ label, items, ...(loading ? { loading } : {}) });

// "GPT-5" says gpt-5 already; only an id that says something else stands beside the name.
const squeezed = (name: string) => name.toLowerCase().replace(/[^\p{L}\p{N}]/gu, "");

function useProjectFound(org: string, project: string, query: string, enabled: boolean, go: (href: string) => () => void): Found {
  const rights = useProjectRights(org, project);
  const requestLogs = useRequestLogs();
  const on = enabled && !!project;
  const providers = useQuery({ ...providersQuery(org), enabled: on && rights.has("models.view") });
  const catalog = useMemo(() => providerCatalog(providers.data ?? []), [providers.data]);
  const requestId = on && requestLogs && rights.has("logs.metadata.view") && REQUEST_ID.test(query) ? query : null;
  const named = useQuery({ ...projectQuery(org, project), enabled: !!requestId });
  const keys = useFoundKeys(org, project, query, on && rights.has("keys.all.view"));
  const models = useQuery({ ...catalogueQuery(org, project), enabled: on && rights.has("models.view") });
  const members = useQuery({ ...projectMembersQuery(org, project), enabled: on && rights.has("project.members.view") });
  const accounts = useQuery({ ...serviceAccountsQuery(org, project), enabled: on && rights.has("service_accounts.view") });
  const base = projectPath(org, project);
  const word = withoutSecret(query);
  const keyItems = useMemo(
    () =>
      keys.found.map((k) => ({
        id: `find:key:${k.id}`,
        label: k.name,
        icon: icons.key,
        // A key that was pasted whole is found by the start it shows.
        keywords: word !== query && k.redacted.startsWith(word) ? [k.redacted, query] : [k.redacted],
        onSelect: go(`${base}/keys?key=${k.id}`),
      })),
    [keys.found, base, go, word, query],
  );
  const modelItems = useMemo(
    () =>
      (models.data ?? []).map((m): CommandItem => {
        const name = m.effective.display_name || m.model_id;
        const provider = catalog.name(m.provider);
        return {
          id: `find:model:${m.id}`,
          label: name,
          icon: icons.model,
          hint: squeezed(name) === squeezed(m.model_id) ? provider : t("shell.palette.modelHint", "{provider} · {id}", { provider, id: m.model_id }),
          keywords: [m.model_id],
          onSelect: go(`${base}/models?model=${m.id}`),
        };
      }),
    [models.data, catalog, base, go],
  );
  const memberItems = useMemo(
    () =>
      (members.data ?? []).map((m) => ({
        id: `find:member:${m.user.id}`,
        label: m.user.name,
        icon: icons.member,
        hint: m.user.email ?? undefined,
        onSelect: go(`${base}/members?member=${m.user.id}`),
      })),
    [members.data, base, go],
  );
  const accountItems = useMemo(
    () =>
      (accounts.data ?? []).map((a) => ({
        id: `find:sa:${a.id}`,
        label: a.name,
        icon: icons.serviceAccount,
        onSelect: go(`${base}/service-accounts?account=${a.id}`),
      })),
    [accounts.data, base, go],
  );
  const requestIn = requestId ? (named.data?.name ?? project) : undefined;
  const asked = on && query !== "";
  return useMemo(() => {
    if (!asked) return NOTHING;
    const groups = [
      kind(keys.more ? t("shell.palette.moreKeys", "API keys; type more to see the rest") : t("shell.page.apiKeys", "API keys"), keyItems, keys.loading),
      kind(t("common.models", "Models"), modelItems, models.isLoading),
      kind(t("common.members", "Members"), memberItems, members.isLoading),
      kind(t("shell.page.serviceAccounts", "Service accounts"), accountItems, accounts.isLoading),
    ];
    if (!requestId || !requestIn) return { groups, incomplete: keys.failed };
    const request: CommandItem = {
      id: `find:request:${requestId}`,
      label: t("shell.palette.openRequest", "Open request {id}", { id: requestId }),
      icon: icons.requestLog,
      // The log is per project, so the hint says which project the id is looked up in.
      hint: t("shell.palette.inProject", "In {project}", { project: requestIn }),
      onSelect: go(`${base}/logs?log=${requestId}`),
    };
    return { groups, incomplete: keys.failed, request };
  }, [
    asked,
    keys.more,
    keys.loading,
    keys.failed,
    keyItems,
    modelItems,
    models.isLoading,
    memberItems,
    members.isLoading,
    accountItems,
    accounts.isLoading,
    requestId,
    requestIn,
    base,
    go,
  ]);
}

function useOrgFound(org: string, query: string, enabled: boolean, go: (href: string) => () => void): Found {
  const rights = useOrgRights(org);
  const on = enabled && !!org;
  const members = useQuery({ ...orgMembersQuery(org), enabled: on && rights.has("members.view") });
  const platformKeys = useQuery({ ...platformKeysQuery(org, false), enabled: on && rights.has("platform_keys.view") });
  const providerKeys = useQuery({ ...orgCredentialsQuery(org), enabled: on && rights.has("provider_credentials.view") });
  const memberItems = useMemo(
    () =>
      (members.data ?? []).map((m) => ({
        id: `find:org-member:${m.user.id}`,
        label: m.user.name,
        icon: icons.member,
        hint: m.user.email ?? undefined,
        onSelect: go(`/settings/orgs/${org}/members?member=${m.user.id}`),
      })),
    [members.data, org, go],
  );
  const platformKeyItems = useMemo(
    () =>
      (platformKeys.data ?? []).map((k) => ({
        id: `find:platform-key:${k.id}`,
        label: k.name,
        icon: icons.key,
        onSelect: go(`/settings/orgs/${org}/platform-keys`),
      })),
    [platformKeys.data, org, go],
  );
  const providerKeyItems = useMemo(
    () =>
      (providerKeys.data ?? []).map((c) => ({
        id: `find:provider-key:${c.id}`,
        label: c.name,
        icon: icons.providerKey,
        onSelect: go(`/orgs/${org}/providers`),
      })),
    [providerKeys.data, org, go],
  );
  const asked = on && query !== "";
  return useMemo(() => {
    if (!asked) return NOTHING;
    return {
      groups: [
        kind(t("common.members", "Members"), memberItems, members.isLoading),
        kind(t("shell.settings.platformKeys", "Platform keys"), platformKeyItems, platformKeys.isLoading),
        kind(t("shell.palette.providerKeys", "Provider keys"), providerKeyItems, providerKeys.isLoading),
      ],
      incomplete: false,
    };
  }, [asked, memberItems, members.isLoading, platformKeyItems, platformKeys.isLoading, providerKeyItems, providerKeys.isLoading]);
}

/** How the lists of a project name what was opened lately. */
const FOUND_AS: Record<RecentEntity["kind"], string> = {
  key: "find:key:",
  model: "find:model:",
  member: "find:member:",
  "service-account": "find:sa:",
  request: "find:request:",
};

/** How many of the places opened last, and of what can be created, stand there before anything is typed. */
const RECENT = 4;
const CREATE = 3;
const FIRST_PAGES = 5;
/** What someone types to look something up in the documentation is shorter; anything longer was pasted. */
const LONGEST_WORDS = 80;

export interface PaletteGroups {
  groups: CommandGroup[];
  /** Where a search goes on from what it found, or from nothing. */
  elsewhere: CommandItem[];
  orgContext: boolean;
  incomplete: boolean;
}

export function usePaletteGroups(close: () => void, open: boolean, query: string): PaletteGroups {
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
  // What one opened oneself isn't what the person or role would find.
  const viewAs = !!useViewAs();
  const run = useCallback(
    (action: () => void) => () => {
      close();
      action();
    },
    [close],
  );
  const go = useCallback((href: string) => run(() => void navigate({ href })), [run, navigate]);
  const inProject = useProjectFound(org, project, query, open && !orgContext, go);
  const inOrg = useOrgFound(org, query, open && orgContext, go);
  const found = orgContext ? inOrg : inProject;
  const searching = query !== "";
  const { data: projectList, isLoading: projectsLoading } = projects;
  const orgName = memberships.find((m) => m.org_id === org)?.org_name;
  const settings = useSettingsGroups(org);
  const lastSettings = useLastSettings(org);

  const places = useMemo((): CommandItem[] => {
    const projectName = projectList?.find((p) => p.id === project)?.name ?? t("common.project", "Project");
    const words = pageWords();
    const settingsName = t("common.settings", "Settings");
    const page = (id: string, p: { id: string; label: () => string; icon: IconData }, hint: string, href: string): CommandItem => ({
      id: `${id}:${p.id}`,
      label: p.label(),
      icon: p.icon,
      hint,
      keywords: words[p.id],
      onSelect: go(href),
    });
    return [
      ...projectPages
        .filter(() => project && !orgContext)
        .map((p) => ({
          ...page("page", p, projectName, p.path ? `${projectPath(org, project)}/${p.path}` : projectPath(org, project)),
          shortcut: [["g"], [p.key]],
        })),
      ...ORG_AREA_PAGES.filter((p) => org && orgRights.has(p.right)).map((p) =>
        page("org", p, orgName ?? t("common.organization", "Organization"), p.path ? `${orgPath(org)}/${p.path}` : orgPath(org)),
      ),
      {
        id: "settings:all",
        label: settingsName,
        // A project has settings, too.
        hint: t("shell.allSettings", "All settings"),
        icon: icons.settings,
        keywords: words["settings"],
        shortcut: [["g"], ["s"]],
        onSelect: go(lastSettings),
      },
      ...settings.flatMap((g) =>
        g.pages.map((p) => ({
          ...page(g.id === "org" ? "org-settings" : g.id, p, g.owner ?? settingsName, settingsPath(g, p)),
          // Found by what they are, too: their hint says only whose.
          keywords: [...(words[p.id] ?? []), settingsName, ...(g.id === "org" ? [t("common.organization", "Organization")] : [])],
        })),
      ),
    ];
  }, [projectList, project, org, orgName, orgContext, projectPages, orgRights, settings, lastSettings, go]);

  const otherProjects = useMemo((): CommandItem[] => {
    const lately = readRecentProjects();
    const since = (id: string) => (lately.includes(id) ? lately.indexOf(id) : lately.length);
    return (projectList ?? [])
      .filter((p) => p.id !== params.project)
      .sort((a, b) => since(a.id) - since(b.id))
      .map((p) => ({
        id: `project:${p.id}`,
        label: p.name,
        icon: icons.project,
        action: params.project ? t("shell.palette.switch", "Switch") : t("shell.palette.open", "Open"),
        onSelect: run(() => void navigate({ href: params.project ? samePage(org, params.project, p.id, window.location) : projectPath(org, p.id) })),
      }));
  }, [projectList, params.project, org, navigate, run]);

  const groups = useMemo(() => {
    const groups: CommandGroup[] = [];
    if (found.request) groups.push({ label: t("shell.kind.request", "Request"), items: [found.request] });
    const recent = open && !viewAs ? readRecent().slice(0, searching ? undefined : RECENT) : [];
    // What was opened lately stands there from the first letter, so its list leaves it out when it arrives; but it is found by what the list knows, too.
    const listed = new Map(found.groups.flatMap((g) => g.items.map((i) => [i.id, i] as const)));
    const again = new Set(recent.map((r) => FOUND_AS[r.kind] + r.id));
    if (recent.length)
      groups.push({
        label: t("shell.palette.recent", "Recent"),
        items: recent.map((r) => {
          const elsewhere = projectList?.find((p) => p.id !== project && r.href.startsWith(`${projectPath(org, p.id)}/`));
          const detail = r.detail ?? elsewhere?.name;
          const same = listed.get(FOUND_AS[r.kind] + r.id);
          return {
            id: `recent:${r.kind}:${r.id}`,
            label: r.label,
            icon: RECENT_ICON[r.kind],
            hint: detail ? t("shell.palette.recentDetail", "{kind} · {detail}", { kind: recentHint(r.kind), detail }) : recentHint(r.kind),
            ...(same ? { keywords: [same.label, same.hint ?? "", ...(same.keywords ?? [])] } : {}),
            onSelect: go(r.href),
          };
        }),
      });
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
      ...(create && !create.disabledReason ? [{ id: "create:page", label: create.label, shortcut: ["c"], onSelect: run(create.run) }] : []),
      ...(base && (projectRights.has("keys.own.create") || projectRights.has("keys.all.create")) && create?.label !== label.key
        ? [{ id: "create:key", label: label.key, onSelect: go(`${base}/keys?create=true`) }]
        : []),
      ...(base && projectRights.has("models.manage") && create?.label !== label.models
        ? [{ id: "create:model", label: label.models, onSelect: go(`${base}/models?add=true`) }]
        : []),
      ...(base && projectRights.has("models.manage") && create?.label !== label.alias
        ? [{ id: "create:alias", label: label.alias, onSelect: go(`${base}/models/aliases/new`) }]
        : []),
      ...(base && projectRights.has("service_accounts.create") && create?.label !== label.serviceAccount
        ? [{ id: "create:sa", label: label.serviceAccount, onSelect: go(`${base}/service-accounts?create=true`) }]
        : []),
      ...(base && projectRights.has("limits.manage") && create?.label !== label.limit
        ? [{ id: "create:limit", label: label.limit, keywords: pageWords().limits, onSelect: go(`${base}/limits?add=true`) }]
        : []),
      ...(org && orgRights.has("projects.create") && create?.label !== label.project
        ? [{ id: "create:project", label: label.project, onSelect: go(`${orgPath(org)}/projects?create=true`) }]
        : []),
      ...(org && orgRights.has("members.invite") && create?.label !== label.invite
        ? [{ id: "create:invite", label: label.invite, keywords: pageWords().members, onSelect: go(`/settings/orgs/${org}/members?tab=invites&invite=true`) }]
        : []),
      ...(org && orgRights.has("mcp_servers.manage") && create?.label !== t("orgHome.mcp.add", "Add server")
        ? [{ id: "create:mcp-server", label: label.mcpServer, onSelect: go(`${orgPath(org)}/mcp-servers?add=true`) }]
        : []),
    ].map((item) => ({ ...item, icon: icons.add }));
    if (creates.length && !searching) groups.push({ label: t("common.create", "Create"), items: creates.slice(0, CREATE) });
    const nowhere = !recent.length && !searching;
    groups.push({
      label: t("shell.palette.goTo", "Go to"),
      items: [
        // Someone who hasn't opened anything yet starts with the pages themselves.
        ...(nowhere ? places.slice(0, FIRST_PAGES) : []),
        {
          id: "go:pages",
          label: t("shell.palette.allPages", "All pages"),
          icon: icons.overview,
          children: [{ label: t("shell.palette.pages", "Pages"), items: places }],
        },
        ...(otherProjects.length || (org && projectsLoading)
          ? [
              {
                id: "switch:project",
                label: params.project ? t("shell.switchProject", "Switch project") : t("shell.palette.openProject", "Open project"),
                icon: icons.project,
                children: [{ label: t("common.projects", "Projects"), items: otherProjects, loading: projectsLoading }],
              },
            ]
          : []),
        ...(memberships.length > 1
          ? [
              {
                id: "switch:org",
                label: t("shell.palette.switchOrg", "Switch organization"),
                icon: icons.organization,
                children: [
                  {
                    label: t("shell.organizations", "Organizations"),
                    items: memberships
                      .filter((m) => m.org_id !== params.org)
                      .map((m) => ({
                        id: `switch:org:${m.org_id}`,
                        label: m.org_name,
                        icon: icons.organization,
                        action: t("shell.palette.switch", "Switch"),
                        onSelect: go(orgPath(m.org_id)),
                      })),
                  },
                ],
              },
            ]
          : []),
        {
          id: "go:theme",
          label: t("shell.palette.theme", "Theme"),
          icon: icons.themeSystem,
          children: [
            {
              label: t("shell.palette.theme", "Theme"),
              items: [
                {
                  id: "theme:system",
                  label: t("shell.palette.systemTheme", "Use the system theme"),
                  icon: icons.themeSystem,
                  onSelect: run(() => setTheme("system")),
                },
                {
                  id: "theme:light",
                  label: t("shell.palette.lightTheme", "Use the light theme"),
                  icon: icons.themeLight,
                  onSelect: run(() => setTheme("light")),
                },
                { id: "theme:dark", label: t("shell.palette.darkTheme", "Use the dark theme"), icon: icons.themeDark, onSelect: run(() => setTheme("dark")) },
              ].map((item) => ({ ...item, keywords: pageWords().appearance, action: t("shell.palette.use", "Use") })),
            },
          ],
        },
      ],
    });
    groups.push(...found.groups.map((g) => ({ ...g, items: g.items.filter((i) => !again.has(i.id)) })));
    // Who searches wants to go to a thing before creating one.
    if (creates.length && searching) groups.push({ label: t("common.create", "Create"), items: creates });
    groups.push({
      label: t("shell.palette.help", "Help"),
      items: [
        ...(base && projectRights.has("tools.view")
          ? [
              {
                id: "copy:portal",
                label: t("shell.palette.copyPortal", "Copy portal address"),
                icon: icons.copy,
                action: t("shell.palette.copy", "Copy"),
                keywords: pageWords().tools,
                onSelect: run(
                  () => void copyText(portalUrl(project)).then((copied) => copied && toast(t("shell.palette.portalCopied", "Portal address copied"))),
                ),
              },
            ]
          : []),
        {
          id: "help:shortcuts",
          label: t("shell.shortcuts.title", "Keyboard shortcuts"),
          icon: icons.keyboard,
          shortcut: ["?"],
          onSelect: run(openShortcutSheet),
        },
        {
          id: "help:docs",
          label: t("account.about.docs", "Documentation"),
          icon: icons.externalLink,
          keywords: [t("shell.palette.help", "Help")],
          onSelect: run(() => openDocs("/")),
        },
        ...(session.feedback ? [{ id: "help:feedback", label: t("shell.feedback", "Send feedback"), icon: icons.mail, onSelect: run(openFeedback) }] : []),
      ],
    });
    return groups;
  }, [
    create,
    found,
    go,
    memberships,
    open,
    org,
    orgRights,
    otherProjects,
    params.org,
    params.project,
    places,
    project,
    projectList,
    projectRights,
    projectsLoading,
    run,
    searching,
    session.feedback,
    setTheme,
    viewAs,
  ]);

  const elsewhere = useMemo((): CommandItem[] => {
    // What was pasted may be a secret or an id, which has no business in an address of another site.
    if (!query || query.length > LONGEST_WORDS || holdsKey(query) || withoutSecret(query) !== query || REQUEST_ID.test(query)) return [];
    return [
      {
        id: "elsewhere:docs",
        label: t("shell.palette.searchDocs", "Search the documentation for “{query}”", { query }),
        icon: icons.externalLink,
        action: t("shell.palette.open", "Open"),
        onSelect: run(() => openDocs(`/?search=${encodeURIComponent(query)}`)),
      },
    ];
  }, [query, run]);
  return { groups, elsewhere, orgContext, incomplete: found.incomplete };
}
