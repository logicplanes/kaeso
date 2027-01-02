import { useEffect, useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { AlertDialog, Button, Dialog, DialogScope, Section, SettingsGroup, SettingsRow, Status, icons } from "@logicplanes/kaeso-ui";
import { formatRelative } from "@logicplanes/kaeso-ui/format";
import { api, data } from "~/api/client";
import type { PersonConnectionView } from "~/api/generated/types";
import { myConnectionsQuery } from "~/api/queries/connections";
import { useApiMutation } from "~/auth/mutation";
import { useSession } from "~/auth/session";
import { LoadFailed } from "~/features/org/load-failed";
import { signInToast, type SignInResult } from "~/features/org-home/mcp-servers-page";
import { t } from "~/i18n";
import { McpConnectionFacts } from "~/kaeso/mcp-connection-facts";
import { HeaderFields } from "~/kaeso/mcp-header-fields";
import { POLL_MS, SIGN_IN_MS, signedInSince, signInPage } from "~/kaeso/mcp-sign-in";
import type { Word } from "~/kaeso/mcp-servers";
import { openInBrowser, opensInBrowser } from "~/shell/desktop";
import { PageEmpty, SettingsLoading, SettingsPage } from "~/shell/settings-page";
import { toast } from "~/shell/toast";
import { tRich } from "~/i18n/rich";
import { Named } from "~/kaeso/named";
import { useEdited } from "~/kaeso/unsaved";

export interface ConnectionsSearch {
  server?: string;
  result?: SignInResult;
}

const KEY = myConnectionsQuery.queryKey;

function wordOf(c: PersonConnectionView): Word {
  const own = c.connection;
  if (!own) return { tone: "neutral", label: t("account.connections.notConnected", "Not connected") };
  if (own.signed_out) return { tone: "warning", label: t("orgHome.mcp.connection.signedOut", "Signed out") };
  if (own.account) return { tone: "neutral", label: t("orgHome.mcp.connection.account", "Connected as {account}", { account: own.account }) };
  return { tone: "neutral", label: t("orgHome.mcp.connection.connected", "Connected") };
}

export function ConnectionsPage({ search = {} }: { search?: ConnectionsSearch }) {
  const navigate = useNavigate();
  const session = useSession();
  const [waiting, setWaiting] = useState<{ server: string; since: string | null } | null>(null);
  const [signedIn, setSignedIn] = useState<PersonConnectionView | null>(null);
  const connections = useQuery({ ...myConnectionsQuery, refetchInterval: waiting ? POLL_MS : false });
  const [header, setHeader] = useState<PersonConnectionView | null>(null);
  const [details, setDetails] = useState<PersonConnectionView | null>(null);
  const [leaving, setLeaving] = useState<PersonConnectionView | null>(null);
  const [leaveOpen, setLeaveOpen] = useState(false);
  const list = useMemo(() => connections.data ?? [], [connections.data]);
  const orgName = (org: string) => session.memberships.find((m) => m.org_id === org)?.org_name ?? org;
  const result = search.result;
  const loaded = !connections.isPending;
  useEffect(() => {
    if (!result || !loaded) return;
    signInToast(result, list.find((c) => c.server === search.server)?.server_name);
    void navigate({ to: "/settings/account/connections", search: {}, replace: true });
  }, [result, loaded, list, search.server, navigate]);
  const awaited = waiting && list.find((c) => c.server === waiting.server);
  if (awaited && signedInSince(awaited.connection, waiting.since)) {
    setSignedIn(awaited);
    setWaiting(null);
  }
  useEffect(() => {
    if (signedIn) signInToast("connected", signedIn.server_name);
  }, [signedIn]);
  useEffect(() => {
    if (!waiting) return;
    const end = window.setTimeout(() => {
      signInToast("expired", undefined);
      setWaiting(null);
    }, SIGN_IN_MS);
    return () => window.clearTimeout(end);
  }, [waiting]);
  const signIn = useApiMutation({
    mutationFn: async (c: PersonConnectionView) =>
      data(await api.POST("/platform/v1/me/mcp-connections/{server}", { params: { path: { server: c.server } }, body: { oauth: true } })),
    onSuccess: (answer) => {
      const page = answer.redirect_url ? signInPage(answer.redirect_url) : null;
      if (!page) return;
      if (!opensInBrowser()) return window.location.assign(page);
      openInBrowser(page);
      setWaiting({ server: answer.connection.server, since: answer.connection.connection?.updated_at ?? null });
    },
  });
  const connect = (c: PersonConnectionView) => (c.auth_method === "header" ? setHeader(c) : signIn.mutate(c));
  return (
    <SettingsPage title={t("account.connections.title", "Connections")} context={t("account.title", "Account")}>
      {connections.isError ? (
        <LoadFailed query={connections} title={t("account.connections.failed", "Your connections couldn't load")} />
      ) : connections.isPending ? (
        <SettingsLoading sections={[{ title: t("account.connections.servers", "MCP servers"), rows: 2 }]} />
      ) : list.length === 0 ? (
        <Section spacing="settings" title={t("account.connections.servers", "MCP servers")}>
          <PageEmpty
            icon={icons.provider}
            title={t("account.connections.none", "No connections yet")}
            description={t("account.connections.noneHint", "MCP servers where you sign in with your own account appear here.")}
          />
        </Section>
      ) : (
        <Section spacing="settings" title={t("account.connections.servers", "MCP servers")}>
          <SettingsGroup>
            {list.map((c) => {
              const word: Word =
                waiting?.server === c.server
                  ? { tone: "neutral", label: t("orgHome.mcp.waitingForBrowser", "Waiting for the sign-in in your browser…") }
                  : wordOf(c);
              const own = c.connection;
              return (
                <SettingsRow
                  key={c.server}
                  title={
                    <span className="flex flex-wrap items-center gap-8">
                      {c.server_name}
                      <Status tone={word.tone} wrap>
                        {word.label}
                      </Status>
                    </span>
                  }
                  description={
                    own
                      ? own.last_used_at
                        ? t("account.connections.lastUsed", "{org} · last used {when}", { org: orgName(c.org), when: formatRelative(own.last_used_at) })
                        : t("account.connections.neverUsed", "{org} · never used", { org: orgName(c.org) })
                      : orgName(c.org)
                  }
                  control={
                    <span className="flex gap-8">
                      {(!own || own.signed_out || c.auth_method === "header") && (
                        <Button size="sm" loading={signIn.isPending && signIn.variables?.server === c.server} onClick={() => connect(c)}>
                          {!own
                            ? t("account.connections.connect", "Connect")
                            : c.auth_method === "header"
                              ? t("orgHome.mcp.replaceSecret", "Replace secret")
                              : t("orgHome.mcp.signInAgain", "Sign in again")}
                        </Button>
                      )}
                      {own && (
                        <Button size="sm" variant="ghost" onClick={() => setDetails(c)}>
                          {t("account.connections.details", "Details")}
                        </Button>
                      )}
                      {own && (
                        <Button
                          size="sm"
                          variant="ghost"
                          onClick={() => {
                            setLeaving(c);
                            setLeaveOpen(true);
                          }}
                        >
                          {t("account.connections.disconnect", "Disconnect")}
                        </Button>
                      )}
                    </span>
                  }
                />
              );
            })}
          </SettingsGroup>
        </Section>
      )}
      <DialogScope open={!!details}>{details && <DetailsDialog connection={details} onClose={() => setDetails(null)} />}</DialogScope>
      <DialogScope open={!!header}>{header && <HeaderDialog connection={header} onClose={() => setHeader(null)} />}</DialogScope>
      {leaving && (
        <DialogScope open={leaveOpen}>
          <DisconnectDialog connection={leaving} open={leaveOpen} onOpenChange={setLeaveOpen} />
        </DialogScope>
      )}
    </SettingsPage>
  );
}

function DetailsDialog({ connection, onClose }: { connection: PersonConnectionView; onClose: () => void }) {
  return (
    <Dialog open onOpenChange={(o) => !o && onClose()} size="sm" title={connection.server_name}>
      {connection.connection && <McpConnectionFacts connection={connection.connection} />}
    </Dialog>
  );
}

function HeaderDialog({ connection, onClose }: { connection: PersonConnectionView; onClose: () => void }) {
  const [name, setName] = useState(connection.connection?.header_name ?? "Authorization");
  const [value, setValue] = useState("");
  const unsaved = useEdited([name, value]);
  const save = useApiMutation({
    mutationFn: async () =>
      data(
        await api.POST("/platform/v1/me/mcp-connections/{server}", {
          params: { path: { server: connection.server } },
          body: { header: { name: name.trim(), value: value.trim() } },
        }),
      ),
    invalidates: [KEY],
    onSuccess: () => {
      setValue("");
      toast.success(t("account.connections.connected", "Connected to {name}", { name: connection.server_name }));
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
      open
      unsaved={unsaved}
      onOpenChange={(o) => !o && onClose()}
      size="sm"
      title={t("account.connections.headerTitle", "Connect to {name}", { name: connection.server_name })}
      description={t("account.connections.headerHint", "Kaeso sends this header with your calls to the server and never shows it again.")}
      onSubmit={() => save.mutate()}
      submitLabel={t("account.connections.connect", "Connect")}
      blockedReason={blocked}
    >
      <HeaderFields name={name} value={value} onName={setName} onValue={setValue} />
    </Dialog>
  );
}

function DisconnectDialog({ connection, open, onOpenChange }: { connection: PersonConnectionView; open: boolean; onOpenChange: (open: boolean) => void }) {
  const remove = useApiMutation({
    mutationFn: async () => {
      await api.DELETE("/platform/v1/me/mcp-connections/{server}", { params: { path: { server: connection.server } } });
    },
    invalidates: [KEY],
    onSuccess: () => {
      onOpenChange(false);
      toast(t("account.connections.disconnected", "Disconnected from {name}", { name: connection.server_name }));
    },
    onError: () => onOpenChange(false),
  });
  return (
    <AlertDialog
      open={open}
      onOpenChange={onOpenChange}
      tone="danger"
      title={t("account.connections.disconnectTitle", "Disconnect server?")}
      description={tRich("account.connections.disconnectHint", "{name}'s tools stop working for you until you connect again.", {
        name: <Named>{connection.server_name}</Named>,
      })}
      confirmLabel={t("account.connections.disconnect", "Disconnect")}
      loading={remove.isPending}
      onConfirm={() => remove.mutateAsync()}
    />
  );
}
