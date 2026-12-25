import { useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import {
  AlertDialog,
  AppFrame,
  Button,
  CodeBlock,
  Dialog,
  DialogScope,
  Empty,
  Field,
  Input,
  KeyValue,
  Link,
  List,
  Section,
  Sheet,
  Switch,
  Text,
  Textarea,
  icons,
} from "@logicplanes/kaeso-ui";
import { api, data } from "~/api/client";
import { fieldError } from "~/api/field-error";
import type { ModelToken } from "~/api/generated/types";
import { modelTokensQuery } from "~/api/queries/model-tokens";
import { useModelApiOrigin } from "~/auth/addresses";
import { useApiMutation } from "~/auth/mutation";
import { useProjectRights } from "~/auth/rights";
import { useOrgRights } from "~/auth/session";
import { LoadFailed } from "~/features/org/load-failed";
import { docsPage } from "~/format/docs";
import { t } from "~/i18n";
import { leaveUnsaved, useEdited } from "~/kaeso/unsaved";
import { common } from "~/i18n/common";
import { AllowedNetworks } from "~/kaeso/allowed-networks";
import { LastUsed } from "~/kaeso/last-used";
import { LimitsSection } from "~/kaeso/limits-section";
import { ModelAccessSection } from "~/kaeso/model-access-section";
import { SheetLinks } from "~/kaeso/sheet-links";
import { usePageCreateAction } from "~/shell/create-action";
import { ProjectHeader } from "~/shell/project-header";
import { toast } from "~/shell/toast";
import { tRich } from "~/i18n/rich";
import { Named } from "~/kaeso/named";

type Project = { org: string; project: string };
const path = "/platform/v1/orgs/{org}/projects/{project}/identity-provider-tokens";
const tokenPath = "/platform/v1/orgs/{org}/projects/{project}/identity-provider-tokens/{token}";
const help = () => docsPage("/coding-agents/open-webui");
const PROJECT_HEADER = "x-kaeso-project";
const ENV_FILE = ".env";

// Open WebUI's environment for a connection that sends each person's token: https://docs.openwebui.com/reference/env-configuration
export const openWebUiEnv = (origin: string, project: string) =>
  [
    `OPENAI_API_BASE_URL=${origin}/v1`,
    "OPENAI_API_KEY=",
    `OPENAI_API_CONFIGS=${JSON.stringify({ "0": { enable: true, auth_type: "system_oauth", headers: { [PROJECT_HEADER]: project } } })}`,
    "OAUTH_SCOPES=openid email profile offline_access <kaeso-api-scope>",
    "BYPASS_MODEL_ACCESS_CONTROL=true",
  ].join("\n");
const MAX_CLIENTS = 20;
const clientLines = (text: string): string[] => [
  ...new Set(
    text
      .split(/[\n,]/)
      .map((line) => line.trim())
      .filter(Boolean),
  ),
];
const tokenState = (enabled: boolean, connected: boolean) =>
  !connected ? t("keys.tokenProviderDisconnected", "Provider disconnected") : enabled ? t("common.active", "Active") : t("keys.tokenInactive", "Disabled");

export function ModelTokensPage({ org, project, tokenId }: Project & { tokenId?: string | undefined }) {
  const navigate = useNavigate();
  const projectRights = useProjectRights(org, project);
  const orgRights = useOrgRights(org);
  const canView = projectRights.has("keys.all.view");
  const query = useQuery({ ...modelTokensQuery(org, project), enabled: canView });
  const [creating, setCreating] = useState(false);
  const open = (token?: string) =>
    void navigate({
      to: "/orgs/$org/projects/$project/keys",
      params: { org, project },
      search: { tokenEntry: token ?? "all" },
      replace: true,
    });
  const canManage = projectRights.has("keys.all.manage");
  const issuer = query.data?.issuer ?? null;
  const unavailable = t("keys.tokensNeedsOidc", "Connect an OIDC identity provider first");
  const reason = issuer ? undefined : unavailable;
  const items = (query.data?.items ?? []).filter((item) => !item.archived_at);
  const selected = items.find((item) => item.id === tokenId);
  const add = t("keys.addToken", "Add token entry");
  usePageCreateAction(canManage ? { label: add, run: () => setCreating(true), disabledReason: reason } : null);

  const addButton = (size: "sm" | "md") =>
    canManage && (
      <Button size={size} variant="primary" leadingIcon={icons.add} disabled={!!reason} disabledReason={reason} onClick={() => setCreating(true)}>
        {add}
      </Button>
    );
  return (
    <>
      <ProjectHeader
        org={org}
        project={project}
        page={t("keys.identityProviderTokens", "Identity provider tokens")}
        path="keys"
        actions={
          <>
            <Button size="sm" href={`/orgs/${org}/projects/${project}/keys`}>
              {t("keys.title", "API keys")}
            </Button>
            {items.length > 0 && addButton("sm")}
          </>
        }
      />
      <AppFrame.Body padding="list">
        {query.isError ? (
          <LoadFailed query={query} size="md" title={t("keys.tokensLoadFailed", "The token entries couldn't load")} />
        ) : (
          <List
            aria-label={t("keys.identityProviderTokens", "Identity provider tokens")}
            loading={query.isPending}
            items={items.map((item) => ({
              id: item.id,
              title: item.name,
              textValue: item.name,
              subtitle: (
                <Text variant="small" tone="secondary" truncate>
                  {item.audience}
                </Text>
              ),
              meta: (
                <Text variant="small" tone="secondary">
                  {tokenState(item.enabled, item.issuer === issuer)}
                </Text>
              ),
              date: <LastUsed at={item.last_used_at} />,
            }))}
            onOpen={(item) => open(item.id)}
            empty={
              issuer ? (
                <Empty
                  title={t("keys.noTokens", "No token entries yet")}
                  description={t("keys.noTokensHint", "Let apps like Open WebUI send each member's sign-in token.")}
                  actions={
                    <>
                      {addButton("md")}
                      <Link href={help()} variant="action" external>
                        {t("keys.tokenSetup", "Setup guide")}
                      </Link>
                    </>
                  }
                />
              ) : (
                <Empty
                  title={unavailable}
                  description={t("keys.tokensNeedsOidcHint", "Token entries use your organization's OpenID Connect provider.")}
                  actions={
                    orgRights.has("security.sso.manage") ? (
                      <Button href={`/settings/orgs/${org}/security`}>{t("keys.openOrgSecurity", "Open organization security")}</Button>
                    ) : (
                      <Link href={help()} variant="action" external>
                        {t("keys.tokenSetup", "Setup guide")}
                      </Link>
                    )
                  }
                />
              )
            }
          />
        )}
      </AppFrame.Body>
      <DialogScope open={creating}>
        {creating && issuer && <TokenDialog org={org} project={project} connected onClose={() => setCreating(false)} onSaved={(token) => open(token.id)} />}
      </DialogScope>
      <Sheet open={!!selected} onOpenChange={(value) => !value && open()} title={selected?.name ?? add} modal={false} size="md">
        {selected && (
          <TokenDetail key={selected.id} org={org} project={project} token={selected} connected={issuer === selected.issuer} onClose={() => open()} />
        )}
      </Sheet>
    </>
  );
}

function TokenDetail({ org, project, token, connected, onClose }: Project & { token: ModelToken; connected: boolean; onClose: () => void }) {
  const rights = useProjectRights(org, project);
  const modelApi = useModelApiOrigin();
  const [editing, setEditing] = useState(false);
  const [archiving, setArchiving] = useState(false);
  const manage = rights.has("keys.all.manage");
  const canEditLimits = manage && rights.has("limits.manage");
  const archive = useApiMutation({
    mutationFn: async () => {
      await api.DELETE(tokenPath, { params: { path: { org, project, token: token.id } } });
    },
    invalidates: [modelTokensQuery(org, project).queryKey],
    onSuccess: () => {
      setArchiving(false);
      leaveUnsaved(onClose);
      toast.success(t("keys.tokenArchived", "Token entry archived"));
    },
  });

  return (
    <div className="flex flex-col gap-24">
      <KeyValue
        layout="grid"
        items={[
          { label: t("keys.tokenAudience", "Audience"), value: token.audience, copy: token.audience, wrap: true },
          { label: t("keys.tokenIssuer", "Issuer"), value: token.issuer, copy: token.issuer, wrap: true },
          {
            label: t("keys.tokenClients", "Client apps"),
            value: token.clients.length > 0 ? token.clients.join(", ") : t("keys.tokenClientsAny", "Any app with this audience"),
            wrap: true,
          },
          { label: t("keys.tokenProjectHeader", "Project ID for {header}", { header: PROJECT_HEADER }), value: project, copy: project, wrap: true },
          { label: common.lastUsed(), value: <LastUsed at={token.last_used_at} /> },
          { label: common.status(), value: tokenState(token.enabled, connected) },
        ]}
      />
      {!connected && <Text tone="secondary">{t("keys.tokenRecreate", "Add an entry for the connected provider to restore access.")}</Text>}
      {connected && token.enabled && (
        <Section
          title={t("keys.tokenConnect", "Connect Open WebUI")}
          description={t("keys.tokenConnectHint", "Add this to Open WebUI's environment, with the audience's scope as {scope}.", {
            scope: "<kaeso-api-scope>",
          })}
          spacing="none"
        >
          <CodeBlock copy title={ENV_FILE} lang="dotenv" code={openWebUiEnv(modelApi, project)} collapseAfter={0} wrap />
        </Section>
      )}
      <SheetLinks
        org={org}
        project={project}
        requests={{ key: token.id }}
        target={token.id}
        more={
          <>
            <Button size="sm" variant="ghost" href={help()} target="_blank">
              {t("keys.tokenSetup", "Setup guide")}
            </Button>
            {manage && (
              <>
                <Button size="sm" variant="ghost" onClick={() => setEditing(true)}>
                  {t("keys.editToken", "Edit token entry")}
                </Button>
                <Button size="sm" variant="ghost" onClick={() => setArchiving(true)}>
                  {common.archive()}
                </Button>
              </>
            )}
          </>
        }
      />
      {rights.has("limits.view") && (
        <>
          <ModelAccessSection org={org} project={project} subject={{ kind: "key", id: token.id }} canEdit={canEditLimits} />
          <LimitsSection
            org={org}
            project={project}
            filter={{ key: token.id }}
            target={{ level: "key", key: token.id }}
            canEdit={canEditLimits}
            empty={t("keys.tokenNoLimits", "No limits specific to this entry. Member and project limits still apply.")}
          />
        </>
      )}
      <AllowedNetworks
        as="section"
        networks={token.allowed_networks}
        description={t("keys.tokenNetworks", "Where tokens are accepted from, such as the address of your app's server.")}
        empty={t("keys.networksEmpty", "No list of its own; the project's and the organization's networks apply.")}
        hint={t("keys.networksHint", "One network per line, inside the project's and the organization's lists; empty leaves just those.")}
        canEdit={manage && !token.archived_at}
        invalidates={[modelTokensQuery(org, project).queryKey]}
        save={async (allowed_networks) => data(await api.PATCH(tokenPath, { params: { path: { org, project, token: token.id } }, body: { allowed_networks } }))}
      />
      <DialogScope open={editing}>
        {editing && <TokenDialog org={org} project={project} token={token} connected={connected} onClose={() => setEditing(false)} />}
      </DialogScope>
      <DialogScope open={archiving}>
        <AlertDialog
          open={archiving}
          onOpenChange={setArchiving}
          tone="danger"
          title={t("keys.identityProvider.archiveTitle", "Archive token entry?")}
          description={tRich("keys.archiveTokenConfirm", "Apps that sign in through {name} stop at once; its history stays.", {
            name: <Named>{token.name}</Named>,
          })}
          confirmLabel={common.archive()}
          onConfirm={() => archive.mutateAsync()}
          loading={archive.isPending}
        />
      </DialogScope>
    </div>
  );
}

function TokenDialog({
  org,
  project,
  token,
  connected,
  onClose,
  onSaved,
}: Project & { token?: ModelToken; connected: boolean; onClose: () => void; onSaved?: (token: ModelToken) => void }) {
  const [name, setName] = useState(token?.name ?? "");
  const [audience, setAudience] = useState(token?.audience ?? "");
  const [clients, setClients] = useState((token?.clients ?? []).join("\n"));
  const [enabled, setEnabled] = useState(connected && (token?.enabled ?? false));
  const [original] = useState(token);
  const unsaved = useEdited([name, audience, clients, enabled]);
  const client = useQueryClient();
  const clientIds = clientLines(clients);
  const tooManyClients =
    clientIds.length > MAX_CLIENTS ? t("keys.tokenClientsTooMany", "A list takes at most {max} client IDs.", { max: MAX_CLIENTS }) : undefined;
  const changed = {
    ...(name.trim() !== original?.name ? { name: name.trim() } : {}),
    ...(audience.trim() !== original?.audience ? { audience: audience.trim() } : {}),
    ...(clientIds.join("\n") !== (original?.clients ?? []).join("\n") ? { clients: clientIds } : {}),
    ...(enabled !== original?.enabled ? { enabled } : {}),
  };
  const save = useApiMutation({
    mutationFn: async () =>
      original
        ? data(await api.PATCH(tokenPath, { params: { path: { org, project, token: original.id } }, body: changed }))
        : data(
            await api.POST(path, { params: { path: { org, project } }, body: { name: name.trim(), audience: audience.trim(), clients: clientIds, enabled } }),
          ),
    invalidates: [modelTokensQuery(org, project).queryKey],
    onSuccess: (saved) => {
      client.setQueryData(
        modelTokensQuery(org, project).queryKey,
        (list) => list && { ...list, items: [...list.items.filter((item) => item.id !== saved.id), saved].sort((a, b) => a.name.localeCompare(b.name)) },
      );
      onClose();
      onSaved?.(saved);
      toast.success(t("keys.tokenSaved", "Token entry saved"));
    },
  });
  const ready = !!name.trim() && !!audience.trim() && !tooManyClients && Object.keys(changed).length > 0;
  return (
    <Dialog
      open
      busy={save.isPending}
      onOpenChange={(value) => !value && onClose()}
      unsaved={unsaved}
      size="sm"
      title={token ? t("keys.editToken", "Edit token entry") : t("keys.addToken", "Add token entry")}
      onSubmit={() => ready && save.mutate()}
      footer={
        <>
          <Dialog.Close>
            <Button>{common.cancel()}</Button>
          </Dialog.Close>
          <Button variant="primary" loading={save.isPending} disabled={!ready} onClick={() => save.mutate()}>
            {token ? common.save() : t("keys.addToken", "Add token entry")}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-16">
        <Field label={common.name()} error={fieldError(save.error, "name")}>
          <Input
            value={name}
            onChange={(event) => setName(event.target.value)}
            maxLength={100}
            placeholder={t("keys.tokenNameExample", "open-webui")}
            required
          />
        </Field>
        <Field
          label={t("keys.tokenAudience", "Audience")}
          description={t("keys.tokenAudienceHint", "The API audience set by your identity provider.")}
          error={fieldError(save.error, "audience")}
        >
          <Input value={audience} onChange={(event) => setAudience(event.target.value)} maxLength={512} disabled={!connected} required />
        </Field>
        <Textarea
          label={t("keys.tokenClientIds", "Client IDs")}
          description={t("keys.tokenClientIdsHint", "One per line: only tokens issued to these apps are accepted. Empty accepts any app's.")}
          mono
          rows={2}
          value={clients}
          error={tooManyClients ?? fieldError(save.error, "clients")}
          onChange={(event) => setClients(event.target.value)}
        />
        <Switch
          label={t("keys.tokenEnabled", "Accept tokens")}
          description={t("keys.tokenEnabledHint", "Allow members to call models with this entry.")}
          checked={enabled}
          onCheckedChange={setEnabled}
          disabled={!connected}
        />
      </div>
    </Dialog>
  );
}
