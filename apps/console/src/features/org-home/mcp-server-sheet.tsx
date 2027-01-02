import { useMemo, useState, type ReactNode } from "react";
import { useQuery } from "@tanstack/react-query";
import {
  AlertDialog,
  Banner,
  Button,
  Checkbox,
  CheckboxGroup,
  Collapsible,
  Dialog,
  DialogScope,
  DiffView,
  Empty,
  Input,
  KeyValue,
  Link,
  List,
  Menu,
  Section,
  Sheet,
  Skeleton,
  Status,
  Text,
  icons,
} from "@logicplanes/kaeso-ui";
import { LoadFailed } from "~/features/org/load-failed";
import { formatDate, formatRelative } from "@logicplanes/kaeso-ui/format";
import { api, data, ifMatch } from "~/api/client";
import { isApiError } from "~/api/errors";
import type { McpServerView, McpToolChangeEntry, McpToolView, ProjectView } from "~/api/generated/types";
import { mcpServerQuery, mcpServerToolsQuery, mcpToolChangeQuery, mcpToolChangesQuery } from "~/api/queries/mcp-servers";
import { projectToolViews } from "~/api/queries/invalidation";
import { orgProjectsQuery } from "~/api/queries/projects";
import { useApiMutation } from "~/auth/mutation";
import { useNeedsRight } from "~/auth/needs-right";
import { useOrgRights } from "~/auth/session";
import { useOrgPartyName } from "~/features/org/party";
import type { PartyRef } from "~/kaeso/party";
import { t } from "~/i18n";
import { useEdited } from "~/kaeso/unsaved";
import { countOf, namesOf, usingServer } from "~/kaeso/server-projects";
import { HANDLE, MAX_HANDLE, type Word, toolPrefix, connectionWord, serverInfoText, statusWord, toolStateWord } from "~/kaeso/mcp-servers";
import { McpConnectionFacts } from "~/kaeso/mcp-connection-facts";
import { HeaderFields } from "~/kaeso/mcp-header-fields";
import { useMcpSignIn } from "~/kaeso/mcp-sign-in";
import { CopyToolName, DestructiveBadge, isDestructive, ServerMark, ToolLead, ToolName, ToolServer, ToolTitle } from "~/kaeso/tool-facts";
import { ToolDefinition } from "~/kaeso/tool-definition";
import { nameParts, whatItDoes } from "~/kaeso/tool-text";
import { SEARCHED, newAddresses, textsOf } from "~/kaeso/addresses";
import { valueHasUnseen, valueWithUnseen, withUnseen } from "~/kaeso/unseen";
import { opensInBrowser } from "~/shell/desktop";
import { toast } from "~/shell/toast";
import { usePhone } from "~/shell/use-phone";
import { SavedSwitch } from "~/kaeso/saved-switch";
import { tRich } from "~/i18n/rich";
import { Named } from "~/kaeso/named";

const SERVERS = (org: string) => ["orgs", org, "mcp-servers"];

export function McpServerSheet({ org, serverId, onClose }: { org: string; serverId: string | undefined; onClose: () => void }) {
  const server = useQuery({ ...mcpServerQuery(org, serverId ?? ""), enabled: !!serverId });
  return (
    <Sheet
      open={!!serverId}
      onOpenChange={(o) => !o && onClose()}
      modal={false}
      size="md"
      title={
        server.data ? (
          <span className="flex min-w-0 items-center gap-12">
            <ServerMark name={server.data.name} />
            <span className="min-w-0">{server.data.name}</span>
          </span>
        ) : (
          t("orgHome.mcp.server", "Server")
        )
      }
    >
      {serverId && <ServerBody key={serverId} org={org} serverId={serverId} onClose={onClose} />}
    </Sheet>
  );
}

function ServerBody({ org, serverId, onClose }: { org: string; serverId: string; onClose: () => void }) {
  const rights = useOrgRights(org);
  const needs = useNeedsRight(org);
  const canManage = rights.has("mcp_servers.manage");
  const server = useQuery(mcpServerQuery(org, serverId));
  const tools = useQuery(mcpServerToolsQuery(org, serverId));
  const projects = useQuery(orgProjectsQuery(org, true));
  const partyName = useOrgPartyName(org);
  const [editing, setEditing] = useState(false);
  const [assigning, setAssigning] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const [replacing, setReplacing] = useState(false);
  const [reviewing, setReviewing] = useState<McpToolView | null>(null);
  const [opened, setOpened] = useState<McpToolView | null>(null);
  const [confirmingAuto, setConfirmingAuto] = useState(false);
  const changes = useQuery(mcpToolChangesQuery(org, serverId));
  const signIn = useMcpSignIn(org);
  const all = projects.data ?? [];
  const refresh = useApiMutation({
    mutationFn: async () => data(await api.POST("/platform/v1/orgs/{org}/mcp-servers/{server}/refresh", { params: { path: { org, server: serverId } } })),
    invalidates: [SERVERS(org), projectToolViews(org)],
    onSuccess: (found) =>
      toast(
        found.added.length + found.held.length + found.auto_approved.length === 0
          ? t("orgHome.mcp.refreshedNothing", "No new or changed tools")
          : t("orgHome.mcp.refreshed", "{added} new and {held} changed tools found", {
              added: found.added.length,
              held: found.held.length + found.auto_approved.length,
            }),
      ),
  });

  const setAutoApprove = useApiMutation({
    mutationFn: async ({ on, server: s }: { on: boolean; server: McpServerView }) =>
      data(
        await api.PATCH("/platform/v1/orgs/{org}/mcp-servers/{server}", {
          params: { path: { org, server: s.id }, header: ifMatch(s) },
          body: { auto_approve_tool_changes: on },
        }),
      ),
    answers: mcpServerQuery(org, serverId),
    invalidates: [SERVERS(org), projectToolViews(org)],
    onSuccess: (s) => {
      setConfirmingAuto(false);
      toast(
        s.auto_approve_tool_changes
          ? t("orgHome.mcp.autoApproveOn", "{name} auto-approves tool changes", { name: s.name })
          : t("orgHome.mcp.autoApproveOff", "{name} holds tool changes for review", { name: s.name }),
      );
    },
    onError: () => setConfirmingAuto(false),
  });

  if (server.isPending) return <Skeleton announce lines={4} />;
  if (server.isError)
    return isApiError(server.error) && server.error.type === "not_found" ? (
      <Empty
        size="md"
        icon={icons.mcpServer}
        title={t("orgHome.mcp.notFound", "This server doesn't exist or was deleted.")}
        actions={
          <Button size="sm" onClick={onClose}>
            {t("orgHome.mcp.backToServers", "Back to servers")}
          </Button>
        }
      />
    ) : (
      <LoadFailed size="md" query={server} title={t("orgHome.mcp.oneLoadFailed", "Couldn't load this server.")} />
    );
  const s = server.data;
  const status = statusWord(s.status);
  const connection = connectionWord(s);
  const held = (tools.data ?? []).filter((x) => x.state === "changed");
  const heldCount = tools.data ? held.length : s.tools.changed;
  const info = serverInfoText(s.server_info);
  const using = usingServer(s, all);
  const shared = s.auth_method !== "none" && s.credential_mode === "shared";
  const manage = (label: string, onClick: () => void, extra: { loading?: boolean } = {}) =>
    canManage ? (
      <Button size="sm" onClick={onClick} {...extra}>
        {label}
      </Button>
    ) : null;

  return (
    <div className="flex flex-col gap-32">
      {canManage && (
        <Sheet.Actions>
          <Menu>
            <Menu.Trigger>
              <Button variant="ghost" size="sm" icon={icons.more} aria-label={t("orgHome.mcp.actions", "Server actions")} />
            </Menu.Trigger>
            <Menu.Content align="end">
              <Menu.Item icon={icons.refresh} onClick={() => refresh.mutate()}>
                {t("orgHome.mcp.refresh", "Check for new tools")}
              </Menu.Item>
              <Menu.Item icon={icons.edit} onClick={() => setEditing(true)}>
                {t("orgHome.mcp.edit", "Edit")}
              </Menu.Item>
              <Menu.Item icon={icons.delete} variant="danger" onClick={() => setDeleting(true)}>
                {t("common.delete", "Delete")}
              </Menu.Item>
            </Menu.Content>
          </Menu>
        </Sheet.Actions>
      )}
      {held.length > 0 && (
        <Banner
          tone="warning"
          title={t("orgHome.mcp.heldTitle", "{count, plural, one {# tool waits} other {# tools wait}} for review", { count: held.length })}
        >
          {t("orgHome.mcp.heldHint", "Projects stop offering a changed tool until someone approves the change.")}
        </Banner>
      )}
      <KeyValue
        items={[
          // That it is signed out stands once, at the connection, beside what signs it in again.
          ...(s.status === "signed_out" && connection.tone === "warning"
            ? []
            : [
                { label: t("common.status", "Status"), value: <Status tone={status.tone}>{status.label}</Status> },
                ...(s.last_error ? [{ label: t("orgHome.mcp.lastError", "Last error"), value: withUnseen(s.last_error) }] : []),
              ]),
          { label: t("orgHome.mcp.checked", "Checked"), value: s.last_checked_at ? formatRelative(s.last_checked_at) : t("common.never", "Never") },
          { label: t("orgHome.mcp.address", "Address"), value: s.url, copy: s.url },
          { label: t("orgHome.mcp.toolNames", "Tool names"), value: t("orgHome.mcp.startWith", "Start with {prefix}", { prefix: toolPrefix(s.handle) }) },
        ]}
      />
      <Section
        title={t("orgHome.mcp.connection", "Connection")}
        spacing="none"
        actions={
          shared &&
          (s.auth_method === "oauth"
            ? manage(
                s.connection ? t("orgHome.mcp.signInAgain", "Sign in again") : t("orgHome.mcp.signInOnce", "Sign in"),
                () => signIn.start(async () => s.id),
                { loading: signIn.starting },
              )
            : manage(secretLabel(s), () => setReplacing(true)))
        }
      >
        <div className="flex flex-col gap-12">
          <Status tone={connection.tone} wrap>
            {connection.label}
          </Status>
          {s.credential_mode === "per_user" && (
            <Text variant="small" tone="secondary">
              {t("orgHome.mcp.perUserHint", "Each person connects their own account under Settings › Account › Connections.")}
            </Text>
          )}
          {s.status === "signed_out" && s.connection && s.last_error && (
            <Text variant="small" tone="secondary" className="wrap-anywhere">
              {withUnseen(s.last_error)}
            </Text>
          )}
          {shared && s.connection && <McpConnectionFacts connection={s.connection} />}
          {signIn.waiting && (
            <Text variant="small" tone="secondary">
              {opensInBrowser()
                ? t("orgHome.mcp.finishInBrowser", "Finish the sign-in in your browser.")
                : t("orgHome.mcp.finishInTab", "Finish the sign-in in the new tab.")}
            </Text>
          )}
          {signIn.link && (
            <Link variant="action" href={signIn.link} external>
              {t("orgHome.mcp.openSignIn", "Open the sign-in page")}
            </Link>
          )}
        </div>
      </Section>
      <Section
        title={t("orgHome.mcp.tools", "Tools")}
        spacing="none"
        actions={manage(t("orgHome.mcp.refresh", "Check for new tools"), () => refresh.mutate(), { loading: refresh.isPending })}
      >
        {tools.isError ? (
          <LoadFailed size="md" query={tools} title={t("orgHome.mcp.toolsFailed", "The tools couldn't load")} />
        ) : (
          <ServerTools
            handle={s.handle}
            tools={tools.data}
            onOpen={(tool) => (tool.state === "changed" ? setReviewing(tool) : setOpened(tool))}
            empty={
              <Empty
                size="compact"
                title={t("orgHome.mcp.noTools", "No tools listed yet")}
                description={
                  s.credential_mode === "per_user"
                    ? t("orgHome.mcp.noToolsPerUser", "Tools appear once someone connects an account.")
                    : t("orgHome.mcp.noToolsHint", "Tools appear once Kaeso can sign in and list them.")
                }
              />
            }
          />
        )}
      </Section>
      <Section title={t("orgHome.mcp.toolChanges", "Tool changes")} spacing="none">
        <div className="flex flex-col gap-16">
          <SavedSwitch
            label={t("orgHome.mcp.autoApprove", "Auto-approve tool changes")}
            description={t("orgHome.mcp.autoApproveHint", "Offers a changed tool at once; off holds it for review.")}
            checked={s.auto_approve_tool_changes}
            disabled={!canManage}
            {...(canManage ? {} : { disabledReason: needs("mcp_servers.manage") })}
            save={(on) => {
              if (!on || heldCount === 0) return setAutoApprove.mutateAsync({ on, server: s });
              setConfirmingAuto(true);
              return undefined;
            }}
          />
          <List
            aria-label={t("orgHome.mcp.toolChanges", "Tool changes")}
            loading={changes.isPending}
            empty={<Empty size="compact" title={t("orgHome.mcp.noChanges", "No tool has changed yet")} />}
            items={(changes.data ?? []).map((c) => {
              const word = changeWord(c, partyName);
              return {
                id: c.id,
                title: <Text mono>{c.exposed_name}</Text>,
                textValue: c.exposed_name,
                subtitle: word.detail,
                meta: (
                  <Status tone={word.tone} size="sm">
                    {word.label}
                  </Status>
                ),
                date: formatRelative(c.detected_at),
              };
            })}
          />
        </div>
      </Section>
      <Section
        title={t("common.projects", "Projects")}
        spacing="none"
        actions={manage(t("orgHome.mcp.chooseProjects", "Choose projects"), () => setAssigning(true))}
      >
        <Text variant="small" tone="secondary">
          {!projects.data ? (
            projects.isPending ? (
              <Skeleton shape="word" className="w-120" />
            ) : (
              "—"
            )
          ) : (
            (namesOf(using) ?? t("orgHome.mcp.noProjects", "No project uses this server."))
          )}
        </Text>
      </Section>
      <Section title={t("orgHome.mcp.details", "Details")} spacing="none">
        <KeyValue
          items={[
            { label: t("orgHome.mcp.handle", "Handle"), value: s.handle, mono: true },
            ...(info ? [{ label: t("orgHome.mcp.serverInfo", "Says it is"), value: info }] : []),
            ...(s.protocol_version ? [{ label: t("orgHome.mcp.protocol", "MCP version"), value: s.protocol_version, mono: true }] : []),
            {
              label: t("orgHome.added", "Added"),
              value: t("orgHome.addedBy", "{name}, {date}", { name: partyName(s.created_by), date: formatDate(s.created_at) }),
            },
            { label: t("orgHome.mcp.id", "Id"), value: s.id, copy: s.id, mono: true },
          ]}
        />
      </Section>
      <DialogScope open={editing}>
        <EditServerDialog org={org} server={s} open={editing} onClose={() => setEditing(false)} />
      </DialogScope>
      <DialogScope open={assigning}>
        <ServerProjectsDialog org={org} server={s} projects={all} open={assigning} onClose={() => setAssigning(false)} />
      </DialogScope>
      <DialogScope open={replacing}>
        <ReplaceSecretDialog org={org} server={s} open={replacing} onClose={() => setReplacing(false)} />
      </DialogScope>
      <DialogScope open={deleting}>
        <DeleteServerDialog org={org} server={s} count={countOf(using)} open={deleting} onOpenChange={setDeleting} onDeleted={onClose} />
      </DialogScope>
      <ToolDetailSheet server={s} tool={opened} onClose={() => setOpened(null)} />
      <ToolReviewSheet org={org} server={s} tool={reviewing} canManage={canManage} onClose={() => setReviewing(null)} />
      <AlertDialog
        open={confirmingAuto}
        onOpenChange={setConfirmingAuto}
        tone="warning"
        title={t("orgHome.mcp.autoApproveQuestion", "Auto-approve tool changes?")}
        description={t(
          "orgHome.mcp.autoApproveWaiting",
          "{count, plural, one {The # tool waiting for review is approved too} other {The # tools waiting for review are approved too}}; projects that have them on offer them again.",
          { count: heldCount },
        )}
        confirmLabel={t("orgHome.mcp.autoApproveConfirm", "Turn on and approve")}
        loading={setAutoApprove.isPending}
        onConfirm={() => setAutoApprove.mutateAsync({ on: true, server: s })}
      />
    </div>
  );
}

// Beyond this a search is quicker than scrolling.
const SEARCHED_FROM = 12;

/** A server's tools in its sheet: the same row as on a project's page, two lines high, and what isn't as it should be beside it. */
function ServerTools({
  handle,
  tools,
  onOpen,
  empty,
}: {
  handle: string;
  tools: McpToolView[] | undefined;
  onOpen: (tool: McpToolView) => void;
  empty: ReactNode;
}) {
  const [query, setQuery] = useState("");
  const phone = usePhone();
  const words = query.toLocaleLowerCase().split(/\s+/).filter(Boolean);
  // What waits for a decision comes first, however long the list is.
  const all = [...(tools ?? [])].sort((a, b) => Number(b.state === "changed") - Number(a.state === "changed"));
  const shown = all.filter((x) => words.every((w) => [x.exposed_name, x.name, x.title ?? "", x.description].some((f) => f.toLocaleLowerCase().includes(w))));
  return (
    <div className="flex flex-col gap-8">
      {all.length >= SEARCHED_FROM && (
        <Input
          type="search"
          size="sm"
          aria-label={t("project.tools.search", "Search tools")}
          placeholder={t("project.tools.searchPlaceholder", "Tool or description")}
          value={query}
          onChange={(e) => setQuery(e.target.value)}
        />
      )}
      <List
        aria-label={t("orgHome.mcp.tools", "Tools")}
        wrapTitle
        loading={tools === undefined}
        ghost={{ date: false }}
        empty={query ? <Empty size="compact" title={t("project.tools.noMatches", "No tools match these filters")} /> : empty}
        onOpen={(item) => {
          const tool = all.find((x) => x.id === item.id);
          if (tool) onOpen(tool);
        }}
        items={shown.map((tool) => {
          const { name } = nameParts(tool.exposed_name, handle);
          const does = whatItDoes(tool);
          const state = toolStateWord(tool.state);
          return {
            id: tool.id,
            textValue: tool.exposed_name,
            title: <ToolTitle does={does} name={name} off={tool.state === "removed"} phone={phone} />,
            badges: isDestructive(tool.annotations) ? <DestructiveBadge annotations={tool.annotations} /> : undefined,
            column: does ? (
              <Text mono variant="small" tone="secondary">
                {name}
              </Text>
            ) : (
              ""
            ),
            ...(tool.state === "active"
              ? {}
              : {
                  end:
                    tool.state === "changed" ? (
                      <Button size="xs" onClick={() => onOpen(tool)}>
                        {t("orgHome.mcp.review", "Review")}
                      </Button>
                    ) : (
                      <Status tone={state.tone} size="sm">
                        {state.label}
                      </Status>
                    ),
                }),
          };
        })}
      />
    </div>
  );
}

function ToolDetailSheet({ server, tool, onClose }: { server: McpServerView; tool: McpToolView | null; onClose: () => void }) {
  return (
    <Sheet
      open={!!tool}
      onOpenChange={(o) => !o && onClose()}
      size="md"
      title={tool ? <ToolName exposed={tool.exposed_name} handle={server.handle} /> : ""}
      {...(tool ? { subtitle: <ToolServer name={server.name} annotations={tool.annotations} />, actions: <CopyToolName exposed={tool.exposed_name} /> } : {})}
    >
      {tool && (
        <div key={tool.id} className="flex flex-col gap-32">
          <ToolLead tool={tool} />
          <ToolDefinition tool={tool} output={tool.output_schema} />
        </div>
      )}
    </Sheet>
  );
}

function changeWord(c: McpToolChangeEntry, partyName: (p: PartyRef) => string): Word & { detail: string | undefined } {
  const by = c.decided_by && c.decided_by.kind !== "system" ? partyName(c.decided_by) : undefined;
  switch (c.outcome) {
    case "auto_approved":
      return { tone: "neutral", label: t("orgHome.mcp.change.autoApproved", "Auto-approved"), detail: undefined };
    case "approved":
      return {
        tone: "neutral",
        label: t("orgHome.mcp.change.approved", "Approved"),
        detail: by ? t("orgHome.mcp.change.approvedBy", "Approved by {name}", { name: by }) : undefined,
      };
    case "kept_off":
      return {
        tone: "neutral",
        label: t("orgHome.mcp.change.keptOff", "Kept off"),
        detail: by ? t("orgHome.mcp.change.keptOffBy", "Kept off by {name}", { name: by }) : undefined,
      };
    case "superseded":
      return { tone: "neutral", label: t("orgHome.mcp.change.superseded", "Changed again"), detail: undefined };
    case "restored":
      return { tone: "neutral", label: t("orgHome.mcp.change.restored", "Changed back"), detail: undefined };
    default:
      return { tone: "warning", label: t("orgHome.mcp.change.waiting", "Waiting for review"), detail: undefined };
  }
}

/** What the button at the connection does: there is nothing to replace until there is a secret. */
const secretLabel = (s: McpServerView): string => (s.connection ? t("orgHome.mcp.replaceSecret", "Replace secret") : t("orgHome.mcp.addSecret", "Add secret"));

const ADDRESSES = 6;

const pretty = (v: unknown) => (v === undefined || v === null ? "" : JSON.stringify(valueWithUnseen(v), null, 2));

type Definition = { title?: unknown; description?: unknown; inputSchema?: unknown; outputSchema?: unknown; annotations?: unknown };

function ToolReviewSheet({
  org,
  server,
  tool,
  canManage,
  onClose,
}: {
  org: string;
  server: McpServerView;
  tool: McpToolView | null;
  canManage: boolean;
  onClose: () => void;
}) {
  return (
    <Sheet
      open={!!tool}
      onOpenChange={(o) => !o && onClose()}
      size="lg"
      title={tool ? <ToolName exposed={tool.exposed_name} handle={server.handle} /> : ""}
      {...(tool
        ? {
            subtitle: <ToolServer name={server.name} annotations={tool.annotations} />,
            footer: <ReviewActions org={org} server={server} tool={tool} canManage={canManage} onDone={onClose} />,
          }
        : {})}
    >
      {tool && <ReviewBody key={tool.id} org={org} server={server} tool={tool} />}
    </Sheet>
  );
}

function ReviewBody({ org, server, tool }: { org: string; server: McpServerView; tool: McpToolView }) {
  const change = useQuery(mcpToolChangeQuery(org, server.id, tool.id));
  if (change.isPending) return <Skeleton announce lines={6} />;
  if (change.isError) return <LoadFailed size="md" query={change} title={t("orgHome.mcp.changeFailed", "This change couldn't load")} />;
  const before = (change.data.approved ?? {}) as Definition;
  const after = change.data.current as Definition;
  const written = (v: unknown) => withUnseen(typeof v === "string" ? v : "");
  const description = written(after.description);
  const hides = valueHasUnseen([after.title, after.description, after.inputSchema, after.outputSchema, after.annotations]);
  const parts: { id: string; title: string; before: string; after: string; json: boolean }[] = [
    { id: "title", title: t("orgHome.mcp.part.title", "Title"), before: written(before.title), after: written(after.title), json: false },
    {
      id: "description",
      title: t("orgHome.mcp.part.description", "Description"),
      before: written(before.description),
      after: description,
      json: false,
    },
    { id: "input", title: t("orgHome.mcp.part.input", "Input schema"), before: pretty(before.inputSchema), after: pretty(after.inputSchema), json: true },
    { id: "output", title: t("orgHome.mcp.part.output", "Output schema"), before: pretty(before.outputSchema), after: pretty(after.outputSchema), json: true },
    { id: "hints", title: t("orgHome.mcp.part.hints", "Hints"), before: pretty(before.annotations), after: pretty(after.annotations), json: true },
  ].filter((p) => p.before !== p.after);
  return (
    <div className="flex flex-col gap-24">
      <Banner tone="warning" title={t("orgHome.mcp.heldBecause", "{server} changed this tool", { server: server.name })}>
        {t("orgHome.mcp.heldBecauseHint", "Projects stop offering it until someone approves the change.")}
      </Banner>
      <NewAddresses before={before} after={after} />
      {hides && (
        <Banner tone="danger" title={t("orgHome.mcp.unseen", "Its definition has characters nobody can see")}>
          {t("orgHome.mcp.unseenHint", "A model reads them all the same; they are written out here as [U+…].")}
        </Banner>
      )}
      {tool.long_description && (
        <Banner tone="info">{t("orgHome.mcp.longDescription", "Its description is longer than 2,000 characters; read all of it before you approve.")}</Banner>
      )}
      {parts.map((p) => (
        // Nothing of a text is folded away: what stands between two changes may be what the reader has to see.
        <DiffView key={p.id} title={p.title} before={p.before} after={p.after} wrap {...(p.json ? { lang: "json" as const } : { context: Infinity })} />
      ))}
      {description && !parts.some((p) => p.id === "description") && (
        <Section title={t("orgHome.mcp.sameDescription", "Description, unchanged")} spacing="none">
          <Text as="div" variant="small" className="whitespace-pre-wrap wrap-anywhere">
            <bdi>{description}</bdi>
          </Text>
        </Section>
      )}
      <Collapsible title={t("orgHome.mcp.fingerprints", "Fingerprints")} keepMounted={false}>
        <KeyValue
          items={[
            {
              label: t("orgHome.mcp.approvedHash", "Approved definition"),
              value: change.data.tool.approved_hash,
              mono: true,
              ...(change.data.tool.approved_hash ? { copy: change.data.tool.approved_hash } : {}),
            },
            { label: t("orgHome.mcp.currentHash", "Current definition"), value: change.data.tool.hash, mono: true, copy: change.data.tool.hash },
          ]}
        />
      </Collapsible>
    </div>
  );
}

/** Points out the addresses a change brings in: the first few at once, the others behind a button that says how many they are. */
function NewAddresses({ before, after }: { before: Definition; after: Definition }) {
  const [open, setOpen] = useState(false);
  const { named, long } = useMemo(() => {
    const text = (d: Definition) => textsOf(valueWithUnseen([d.title, d.description, d.inputSchema, d.outputSchema, d.annotations]));
    const now = text(after);
    return { named: newAddresses(text(before), now), long: now.length > SEARCHED };
  }, [before, after]);
  const more = named.length - ADDRESSES;
  return (
    <>
      {named.length > 0 && (
        <Banner
          tone="warning"
          title={t("orgHome.mcp.newAddresses", "It names {count, plural, one {an address} other {addresses}} it didn't name before", { count: named.length })}
        >
          <ul className="flex flex-col">
            {named.slice(0, open ? undefined : ADDRESSES).map((address) => (
              <li key={address}>
                <Text mono variant="small" className="wrap-anywhere">
                  <bdi>{address}</bdi>
                </Text>
              </li>
            ))}
          </ul>
          {more > 0 && (
            <Button variant="link" size="sm" aria-expanded={open} onClick={() => setOpen(!open)}>
              {open ? t("kaeso.share.fewer", "Show fewer") : t("orgHome.mcp.moreAddresses", "and {count} more", { count: more })}
            </Button>
          )}
        </Banner>
      )}
      {long && (
        <Banner tone="info">
          {t("orgHome.mcp.longDefinition", "Its definition is too long to search all of it for addresses; look through the rest yourself before you approve.")}
        </Banner>
      )}
    </>
  );
}

function ReviewActions({
  org,
  server,
  tool,
  canManage,
  onDone,
}: {
  org: string;
  server: McpServerView;
  tool: McpToolView;
  canManage: boolean;
  onDone: () => void;
}) {
  const path = { params: { path: { org, server: server.id, tool: tool.id } } };
  // What is approved is what the review shows, never a definition that came after it.
  const change = useQuery(mcpToolChangeQuery(org, server.id, tool.id));
  const shown = change.isError ? undefined : change.data?.tool.hash;
  const approve = useApiMutation({
    mutationFn: async (hash: string) => data(await api.POST("/platform/v1/orgs/{org}/mcp-servers/{server}/tools/{tool}/approve", { ...path, body: { hash } })),
    invalidates: [SERVERS(org), projectToolViews(org)],
    onSuccess: (x) => {
      toast.success(t("orgHome.mcp.approved", "{tool} approved", { tool: x.exposed_name }));
      onDone();
    },
  });
  const reject = useApiMutation({
    mutationFn: async () => data(await api.POST("/platform/v1/orgs/{org}/mcp-servers/{server}/tools/{tool}/reject", path)),
    invalidates: [SERVERS(org), projectToolViews(org)],
    onSuccess: (x) => {
      toast(t("orgHome.mcp.keptOff", "{tool} stays off", { tool: x.exposed_name }));
      onDone();
    },
  });
  if (!canManage) return null;
  return (
    <>
      <Button loading={reject.isPending} onClick={() => reject.mutate()}>
        {t("orgHome.mcp.keepOff", "Keep off")}
      </Button>
      {/* No louder than keeping it off: which of the two is right is what the reader is here to find out. */}
      <Button loading={approve.isPending} {...(shown ? { onClick: () => approve.mutate(shown) } : { disabled: true })}>
        {t("orgHome.mcp.approve", "Approve change")}
      </Button>
    </>
  );
}

function EditServerDialog({ org, server, open, onClose }: { org: string; server: McpServerView; open: boolean; onClose: () => void }) {
  const [name, setName] = useState(server.name);
  const [handle, setHandle] = useState(server.handle);
  const unsaved = useEdited([name, handle]);
  const save = useApiMutation({
    mutationFn: async () =>
      data(
        await api.PATCH("/platform/v1/orgs/{org}/mcp-servers/{server}", {
          params: { path: { org, server: server.id }, header: ifMatch(server) },
          body: {
            ...(name.trim() !== server.name ? { name: name.trim() } : {}),
            ...(handle !== server.handle ? { handle } : {}),
          },
        }),
      ),
    invalidates: [SERVERS(org), projectToolViews(org)],
    onSuccess: (s) => {
      toast(t("orgHome.mcp.saved", "{name} saved", { name: s.name }));
      onClose();
    },
  });
  const blocked = !name.trim()
    ? t("orgHome.mcp.nameNeeded", "Give the server a name")
    : !HANDLE.test(handle) || handle.length > MAX_HANDLE
      ? t("orgHome.mcp.handleNeeded", "Use 1 to 24 lowercase letters, digits and hyphens")
      : undefined;
  return (
    <Dialog
      busy={save.isPending}
      open={open}
      onOpenChange={(o) => !o && onClose()}
      unsaved={unsaved}
      size="sm"
      title={t("orgHome.mcp.editTitle", "Edit MCP server")}
      onSubmit={() => save.mutate()}
      submitLabel={t("common.save", "Save")}
      blockedReason={blocked}
    >
      <div className="flex flex-col gap-16">
        <Input label={t("common.name", "Name")} value={name} onChange={(e) => setName(e.target.value)} maxLength={100} autoFocus />
        <Input
          label={t("orgHome.mcp.handle", "Handle")}
          description={t("orgHome.mcp.handleHint", "Its tools are named {prefix}tool outside Kaeso.", { prefix: toolPrefix(handle) })}
          value={handle}
          onChange={(e) => setHandle(e.target.value.toLowerCase())}
          maxLength={MAX_HANDLE}
          spellCheck={false}
        />
      </div>
    </Dialog>
  );
}

function ServerProjectsDialog({
  org,
  server,
  projects,
  open,
  onClose,
}: {
  org: string;
  server: McpServerView;
  projects: ProjectView[];
  open: boolean;
  onClose: () => void;
}) {
  const [chosen, setChosen] = useState<string[]>(server.projects);
  const unsaved = useEdited([chosen]);
  const save = useApiMutation({
    mutationFn: async () =>
      data(
        await api.PATCH("/platform/v1/orgs/{org}/mcp-servers/{server}", {
          params: { path: { org, server: server.id }, header: ifMatch(server) },
          body: { projects: chosen },
        }),
      ),
    invalidates: [SERVERS(org), projectToolViews(org)],
    onSuccess: (s) => {
      const count = countOf(usingServer(s, projects));
      toast(
        count === 0
          ? t("orgHome.mcp.unassigned", "No project uses {name} now", { name: s.name })
          : t("orgHome.mcp.assigned", "{name} is in {count, plural, one {# project} other {# projects}}", { name: s.name, count }),
      );
      onClose();
    },
  });
  return (
    <Dialog
      busy={save.isPending}
      open={open}
      unsaved={unsaved}
      onOpenChange={(o) => !o && onClose()}
      size="sm"
      title={t("orgHome.mcp.projectsTitle", "Projects that use it")}
      description={tRich("orgHome.mcp.projectsHint", "Each project still chooses which tools of {name} it offers.", { name: <Named>{server.name}</Named> })}
      onSubmit={() => save.mutate()}
      submitLabel={t("common.save", "Save")}
    >
      <CheckboxGroup aria-label={t("common.projects", "Projects")} value={chosen} onValueChange={setChosen}>
        {projects
          .filter((p) => !p.archived_at)
          .map((p) => (
            <Checkbox key={p.id} value={p.id} label={p.name} />
          ))}
      </CheckboxGroup>
    </Dialog>
  );
}

function ReplaceSecretDialog({ org, server, open, onClose }: { org: string; server: McpServerView; open: boolean; onClose: () => void }) {
  const [name, setName] = useState(server.connection?.header_name ?? "Authorization");
  const [value, setValue] = useState("");
  const unsaved = useEdited([name, value]);
  const save = useApiMutation({
    mutationFn: async () =>
      data(
        await api.POST("/platform/v1/orgs/{org}/mcp-servers/{server}/connection", {
          params: { path: { org, server: server.id } },
          body: { header: { name: name.trim(), value: value.trim() } },
        }),
      ),
    invalidates: [SERVERS(org), projectToolViews(org)],
    onSuccess: (answer) => {
      setValue("");
      toast.success(
        server.connection
          ? t("orgHome.mcp.secretReplaced", "The secret of {name} was replaced", { name: answer.server.name })
          : t("orgHome.mcp.secretAdded", "{name} has its secret", { name: answer.server.name }),
      );
      onClose();
    },
  });
  const blocked = !name.trim()
    ? t("orgHome.mcp.headerNameNeeded", "Name the header")
    : !value.trim()
      ? t("orgHome.mcp.headerValueNeeded", "Paste the header's value")
      : undefined;
  return (
    <Dialog
      busy={save.isPending}
      open={open}
      onOpenChange={(o) => !o && onClose()}
      unsaved={unsaved}
      size="sm"
      title={secretLabel(server)}
      description={tRich("orgHome.mcp.replaceHint", "Kaeso sends the new header with every call to {name} from now on.", {
        name: <Named>{server.name}</Named>,
      })}
      onSubmit={() => save.mutate()}
      submitLabel={secretLabel(server)}
      blockedReason={blocked}
    >
      <HeaderFields name={name} value={value} onName={setName} onValue={setValue} />
    </Dialog>
  );
}

function DeleteServerDialog({
  org,
  server,
  count,
  open,
  onOpenChange,
  onDeleted,
}: {
  org: string;
  server: McpServerView;
  /** How many projects lose its tools. */
  count: number;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onDeleted: () => void;
}) {
  const remove = useApiMutation({
    mutationFn: async () => {
      await api.DELETE("/platform/v1/orgs/{org}/mcp-servers/{server}", { params: { path: { org, server: server.id }, header: ifMatch(server) } });
    },
    invalidates: [SERVERS(org), projectToolViews(org)],
    onSuccess: () => {
      onOpenChange(false);
      toast(t("orgHome.mcp.deleted", "{name} deleted", { name: server.name }));
      onDeleted();
    },
    onError: () => onOpenChange(false),
  });
  return (
    <AlertDialog
      open={open}
      onOpenChange={onOpenChange}
      tone="danger"
      title={t("orgHome.mcp.deleteQuestion", "Delete MCP server?")}
      description={tRich(
        "orgHome.mcp.deleteHint",
        "{count, plural, =0 {No project uses {name}} one {# project stops offering the tools of {name}} other {# projects stop offering the tools of {name}}}; its sign-ins are removed.",
        { count, name: <Named>{server.name}</Named> },
      )}
      confirmLabel={t("orgHome.mcp.delete", "Delete server")}
      loading={remove.isPending}
      onConfirm={() => remove.mutateAsync()}
    />
  );
}
