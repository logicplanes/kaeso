import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import {
  AlertDialog,
  Banner,
  Button,
  Checkbox,
  CheckboxGroup,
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
import { HANDLE, MAX_HANDLE, type Word, toolPrefix, connectionWord, hostOf, serverInfoText, statusWord, toolStateWord } from "~/kaeso/mcp-servers";
import { McpConnectionFacts } from "~/kaeso/mcp-connection-facts";
import { HeaderFields } from "~/kaeso/mcp-header-fields";
import { useMcpSignIn } from "~/kaeso/mcp-sign-in";
import { toast } from "~/shell/toast";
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
      title={server.data?.name ?? t("orgHome.mcp.server", "Server")}
      {...(server.data ? { subtitle: hostOf(server.data.url) } : {})}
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
  const projects = useQuery(orgProjectsQuery(org));
  const partyName = useOrgPartyName(org);
  const [editing, setEditing] = useState(false);
  const [assigning, setAssigning] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const [replacing, setReplacing] = useState(false);
  const [reviewing, setReviewing] = useState<McpToolView | null>(null);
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
  const names = s.projects.map((id) => all.find((p) => p.id === id)?.name ?? id);
  const shared = s.auth_method !== "none" && s.credential_mode === "shared";
  const manage = (label: string, onClick: () => void, extra: { loading?: boolean } = {}) =>
    canManage ? (
      <Button size="sm" onClick={onClick} {...extra}>
        {label}
      </Button>
    ) : null;

  return (
    <div className="flex flex-col gap-32">
      <div data-line-end="" className="flex items-center justify-between gap-12">
        <Status tone={status.tone}>{status.label}</Status>
        {canManage && (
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
        )}
      </div>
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
          { label: t("orgHome.mcp.address", "Address"), value: s.url, copy: s.url },
          { label: t("orgHome.mcp.handle", "Handle"), value: s.handle, mono: true },
          ...(info ? [{ label: t("orgHome.mcp.serverInfo", "Says it is"), value: info }] : []),
          ...(s.protocol_version ? [{ label: t("orgHome.mcp.protocol", "MCP version"), value: s.protocol_version, mono: true }] : []),
          { label: t("orgHome.mcp.checked", "Checked"), value: s.last_checked_at ? formatRelative(s.last_checked_at) : t("common.never", "Never") },
          ...(s.last_error ? [{ label: t("orgHome.mcp.lastError", "Last error"), value: s.last_error }] : []),
          {
            label: t("orgHome.added", "Added"),
            value: t("orgHome.addedBy", "{name}, {date}", { name: partyName(s.created_by), date: formatDate(s.created_at) }),
          },
          { label: t("orgHome.mcp.id", "Id"), value: s.id, copy: s.id, mono: true },
        ]}
      />
      <Section
        title={t("orgHome.mcp.connection", "Connection")}
        spacing="none"
        actions={
          shared &&
          (s.auth_method === "oauth"
            ? manage(t("orgHome.mcp.signInAgain", "Sign in again"), () => signIn.start(async () => s.id), { loading: signIn.starting })
            : manage(t("orgHome.mcp.replaceSecret", "Replace secret"), () => setReplacing(true)))
        }
      >
        <div className="flex flex-col gap-12">
          <Status tone={connection.tone} wrap>
            {connection.label}
          </Status>
          {s.credential_mode === "per_user" && (
            <Text variant="small" tone="secondary">
              {t("orgHome.mcp.perUserHint", "Each person connects their own account under Account › Connections.")}
            </Text>
          )}
          {shared && s.connection && <McpConnectionFacts connection={s.connection} />}
          {signIn.waiting && (
            <Text variant="small" tone="secondary">
              {t("orgHome.mcp.finishInTab", "Finish the sign-in in the new tab.")}
            </Text>
          )}
          {signIn.link && (
            <Link href={signIn.link} external>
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
        <List
          aria-label={t("orgHome.mcp.tools", "Tools")}
          loading={tools.isPending}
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
          onOpen={(item) => {
            const tool = tools.data?.find((x) => x.id === item.id);
            if (tool?.state === "changed") setReviewing(tool);
          }}
          items={(tools.data ?? []).map((tool) => {
            const state = toolStateWord(tool.state);
            return {
              id: tool.id,
              title: <Text mono>{tool.exposed_name}</Text>,
              textValue: tool.exposed_name,
              subtitle: tool.title || tool.description || undefined,
              meta: (
                <Status tone={state.tone} size="sm">
                  {state.label}
                </Status>
              ),
              ...(tool.state === "changed"
                ? {
                    actions: (
                      <Button size="xs" onClick={() => setReviewing(tool)}>
                        {t("orgHome.mcp.review", "Review")}
                      </Button>
                    ),
                  }
                : {}),
            };
          })}
        />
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
          {names.length ? names.join(t("orgHome.listSeparator", ", ")) : t("orgHome.mcp.noProjects", "No project uses this server.")}
        </Text>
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
        <DeleteServerDialog org={org} server={s} open={deleting} onOpenChange={setDeleting} onDeleted={onClose} />
      </DialogScope>
      <ToolReviewSheet org={org} server={s} tool={reviewing} canManage={canManage} onClose={() => setReviewing(null)} />
      <AlertDialog
        open={confirmingAuto}
        onOpenChange={setConfirmingAuto}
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

const pretty = (v: unknown) => (v === undefined || v === null ? "" : JSON.stringify(v, null, 2));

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
      title={tool ? t("orgHome.mcp.reviewTitle", "Review {tool}", { tool: tool.exposed_name }) : ""}
      {...(tool ? { footer: <ReviewActions org={org} server={server} tool={tool} canManage={canManage} onDone={onClose} /> } : {})}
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
  const parts: { id: string; title: string; before: string; after: string; json: boolean }[] = [
    { id: "title", title: t("orgHome.mcp.part.title", "Title"), before: String(before.title ?? ""), after: String(after.title ?? ""), json: false },
    {
      id: "description",
      title: t("orgHome.mcp.part.description", "Description"),
      before: String(before.description ?? ""),
      after: String(after.description ?? ""),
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
      {tool.long_description && (
        <Banner tone="info">{t("orgHome.mcp.longDescription", "Its description is longer than 2,000 characters; read all of it before you approve.")}</Banner>
      )}
      {parts.map((p) => (
        <DiffView key={p.id} title={p.title} before={p.before} after={p.after} wrap {...(p.json ? { lang: "json" as const } : {})} />
      ))}
      <KeyValue
        items={[
          { label: t("orgHome.mcp.approvedHash", "Approved definition"), value: tool.approved_hash, mono: true },
          { label: t("orgHome.mcp.currentHash", "Current definition"), value: tool.hash, mono: true },
        ]}
      />
    </div>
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
  const approve = useApiMutation({
    mutationFn: async () => data(await api.POST("/platform/v1/orgs/{org}/mcp-servers/{server}/tools/{tool}/approve", { ...path, body: { hash: tool.hash } })),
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
      <Button variant="primary" loading={approve.isPending} onClick={() => approve.mutate()}>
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
      onSubmit={() => !blocked && save.mutate()}
      footer={
        <>
          <Dialog.Close>
            <Button>{t("common.cancel", "Cancel")}</Button>
          </Dialog.Close>
          <Button
            variant="primary"
            disabled={!!blocked}
            {...(blocked ? { disabledReason: blocked } : {})}
            loading={save.isPending}
            onClick={() => save.mutate()}
          >
            {t("common.save", "Save")}
          </Button>
        </>
      }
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
      toast(
        s.projects.length === 0
          ? t("orgHome.mcp.unassigned", "No project uses {name} now", { name: s.name })
          : t("orgHome.mcp.assigned", "{name} is in {count, plural, one {# project} other {# projects}}", { name: s.name, count: s.projects.length }),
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
      footer={
        <>
          <Dialog.Close>
            <Button>{t("common.cancel", "Cancel")}</Button>
          </Dialog.Close>
          <Button variant="primary" loading={save.isPending} onClick={() => save.mutate()}>
            {t("common.save", "Save")}
          </Button>
        </>
      }
    >
      <CheckboxGroup aria-label={t("common.projects", "Projects")} value={chosen} onValueChange={setChosen}>
        {projects.map((p) => (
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
      toast.success(t("orgHome.mcp.secretReplaced", "The secret of {name} was replaced", { name: answer.server.name }));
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
      title={t("orgHome.mcp.replaceTitle", "Replace secret")}
      description={tRich("orgHome.mcp.replaceHint", "Kaeso sends the new header with every call to {name} from now on.", {
        name: <Named>{server.name}</Named>,
      })}
      onSubmit={() => !blocked && save.mutate()}
      footer={
        <>
          <Dialog.Close>
            <Button>{t("common.cancel", "Cancel")}</Button>
          </Dialog.Close>
          <Button
            variant="primary"
            disabled={!!blocked}
            {...(blocked ? { disabledReason: blocked } : {})}
            loading={save.isPending}
            onClick={() => save.mutate()}
          >
            {t("orgHome.mcp.replaceSecret", "Replace secret")}
          </Button>
        </>
      }
    >
      <HeaderFields name={name} value={value} onName={setName} onValue={setValue} />
    </Dialog>
  );
}

function DeleteServerDialog({
  org,
  server,
  open,
  onOpenChange,
  onDeleted,
}: {
  org: string;
  server: McpServerView;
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
        { count: server.projects.length, name: <Named>{server.name}</Named> },
      )}
      confirmLabel={t("orgHome.mcp.delete", "Delete server")}
      loading={remove.isPending}
      onConfirm={() => remove.mutateAsync()}
    />
  );
}
