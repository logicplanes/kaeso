import { useEffect, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import {
  AlertDialog,
  Badge,
  Button,
  Code,
  Combobox,
  DialogScope,
  Field,
  CopyButton,
  Input,
  NumberInput,
  RolePicker,
  SettingsGroup,
  SettingsRow,
  Section,
  StepDialog,
  Switch,
  Text,
} from "@logicplanes/kaeso-ui";
import { SettingsLoading } from "~/shell/settings-page";
import { api, data } from "~/api/client";
import type { SecurityView, SsoView } from "~/api/generated/types";
import { membersWithout2faQuery, orgViewKey, securityQuery } from "~/api/queries/orgs";
import { awaitingFirst } from "~/api/first-answer";
import { takeFragment } from "~/auth/fragment";
import { useApiMutation } from "~/auth/mutation";
import { useOrgRights, useSession } from "~/auth/session";
import { t } from "~/i18n";
import { useEdited } from "~/kaeso/unsaved";
import { CopyRow, CopyValue, HintAndReason, SavedField, refusal, useDraft } from "~/kaeso/setting-controls";
import { tRich } from "~/i18n/rich";
import { common } from "~/i18n/common";
import { useCatalogue } from "~/kaeso/catalogue";
import { listOf } from "~/kaeso/agent-grant";
import { roleOptions, rolesOfScope, useRoles } from "~/kaeso/roles";
import { toast } from "~/shell/toast";
import { LoadFailed } from "./load-failed";
import { OrgPage } from "./org-page";
import { OrgAgents } from "./agents-section";
import { Provisioning, scimQuery } from "./provisioning-section";
import { SsoGroups } from "./sso-groups-section";
import { SharedLinksPolicy } from "./shared-links-policy";
import { lazyReady } from "~/shell/lazy-ready";
import { useOrgGiver } from "~/auth/givers";
import { useNeedsRight } from "~/auth/needs-right";
import {
  IdpInitiatedSwitch,
  ProtocolChoice,
  SamlAddresses,
  SamlAttributes,
  SamlMetadata,
  SamlRegister,
  SamlRows,
  attributesReason,
  isSaml,
  metadataReason,
  protocolName,
  samlBody,
  samlDraft,
  type Protocol,
} from "./sso-saml";
import { SavedSwitch } from "~/kaeso/saved-switch";

// Its code loads with the pages that show it, so its chunk isn't named in every page's first load (scripts/budget.mjs);
// the route starts it with the page's data, and this page's copy draws in the page's own frame once it's in.
const AllowedNetworks = lazyReady(() => import("~/kaeso/allowed-networks").then((m) => m.AllowedNetworks));
void Promise.allSettled([AllowedNetworks.preload()]);

const INVITE_ONLY = "invite-only";
const looksLikeDomain = (s: string) => /^[a-z0-9-]+(\.[a-z0-9-]+)+$/.test(s);

export function OrgSecurityPage({ org }: { org: string }) {
  const security = useQuery(securityQuery(org));
  // Provisioning's base URL is a row only once the SCIM status is in, so drawn without it everything under it dropped when
  // it came. The page waits for both; they load side by side.
  const scim = useQuery(scimQuery(org));
  const s = security.data;
  return (
    <OrgPage
      org={org}
      title={t("org.security.title", "Security")}
      hidden={t("org.security.hidden", "You can't see the security settings here")}
      right="org.view"
    >
      {/* A failed reload keeps what is here: a new SCIM token may be on the screen, and it is shown only once. */}
      {security.isError && !s ? (
        <LoadFailed query={security} title={t("org.security.loadFailed", "The security settings couldn't load")} />
      ) : !s || awaitingFirst(scim) ? (
        <SettingsLoading
          sections={[
            {
              title: t("org.sso.title", "Single sign-on"),
              rows: [
                {
                  title: t("org.sso.provider", "Identity provider"),
                  hint: t("org.sso.notConnected", "Not connected; OpenID Connect and SAML work."),
                  control: "button",
                },
              ],
            },
            {
              title: t("org.scim.title", "Provisioning"),
              rows: [
                { title: t("org.scim.token", "Token"), hint: t("org.scim.noToken", "No token: the identity provider can't provision."), control: "button" },
              ],
            },
            {
              title: t("org.security.requirements", "Requirements"),
              rows: [
                {
                  title: t("org.sso.require", "Require single sign-on"),
                  hint: t("org.sso.connectFirstHint", "Connect an identity provider first."),
                  control: "switch",
                },
                {
                  title: t("org.twoFactor.require", "Require two-factor authentication"),
                  hint: t("org.twoFactor.requireHint", "Needs a code at sign-in; single sign-on counts as one."),
                  control: "switch",
                },
              ],
            },
            {
              title: t("shell.page.apiKeys", "API keys"),
              rows: [
                {
                  title: t("org.keyLifetime.noLimit", "Unlimited key lifetime"),
                  hint: t("org.keyLifetime.never", "Keys may never expire."),
                  control: "switch",
                },
                {
                  title: t("kaeso.networks.title", "Allowed networks"),
                  hint: t("org.networks.empty", "API keys work from every address; sign-ins aren't checked."),
                  control: "button",
                },
              ],
            },
            {
              title: t("org.sharedPolicy.title", "Shared links"),
              description: t("org.sharedPolicy.description", "Read-only links to usage, member stats and budgets; never to request logs."),
              rows: [
                {
                  title: t("org.sharedPolicy.allow", "Allow shared links"),
                  hint: t("org.sharedPolicy.allowHint", "Tightening it applies to links made before, too."),
                  control: "select",
                },
                {
                  title: t("org.sharedPolicy.maxExpiry", "Longest expiry"),
                  hint: t("org.sharedPolicy.maxExpiryHint", "Links made before keep their expiry."),
                  control: "select",
                },
              ],
            },
          ]}
        />
      ) : (
        <>
          <SingleSignOn org={org} security={s} />
          <Provisioning org={org} connected={!!s.sso} />
          {s.sso && <SsoGroups org={org} />}
          <Requirements org={org} security={s} />
          <Section spacing="settings" title={t("shell.page.apiKeys", "API keys")}>
            <SettingsGroup>
              <KeyPolicy org={org} days={s.max_key_lifetime_days ?? null} />
              <OrgNetworks org={org} networks={s.allowed_networks} />
            </SettingsGroup>
          </Section>
          <SharedLinksPolicy org={org} policy={s.shared_links} />
          <OrgAgents org={org} />
        </>
      )}
    </OrgPage>
  );
}

function SingleSignOn({ org, security }: { org: string; security: SecurityView }) {
  const rights = useOrgRights(org);
  const canManage = rights.has("security.sso.manage");
  const [editing, setEditing] = useState(false);
  const [disconnecting, setDisconnecting] = useState(false);
  const sso = security.sso;
  useMovedToOwnRedirect();
  const verify = useApiMutation({
    mutationFn: async () => data(await api.POST("/platform/v1/orgs/{org}/security/sso/verify", { params: { path: { org } } })),
    invalidates: [["orgs", org, "security"]],
    onSuccess: (s) => {
      if (s.sso?.domains.every((d) => d.verified)) toast.success(t("org.sso.domainsVerified", "Domains verified"));
      else toast.warning(t("org.sso.recordMissing", "No TXT record found yet; DNS changes can take a while"));
    },
  });
  return (
    <Section spacing="settings" title={t("org.sso.title", "Single sign-on")}>
      <SettingsGroup>
        {!sso ? (
          <SettingsRow
            title={t("org.sso.provider", "Identity provider")}
            description={t("org.sso.notConnected", "Not connected; OpenID Connect and SAML work.")}
            control={
              canManage ? (
                <Button size="sm" aria-label={t("org.sso.connect", "Connect an identity provider")} onClick={() => setEditing(true)}>
                  {t("org.sso.connectShort", "Connect")}
                </Button>
              ) : null
            }
          />
        ) : (
          <>
            <SettingsRow
              title={
                <span className="flex min-w-0 items-center gap-8">
                  <span className="truncate">{t("org.sso.provider", "Identity provider")}</span>
                  <Badge>{protocolName(sso.protocol)}</Badge>
                </span>
              }
              description={sso.issuer}
              control={
                <div className="flex gap-8">
                  {canManage && (
                    <Button size="sm" onClick={() => setEditing(true)}>
                      {common.edit()}
                    </Button>
                  )}
                  {canManage && (
                    <Button size="sm" variant="danger-secondary" onClick={() => setDisconnecting(true)}>
                      {t("org.sso.disconnect", "Disconnect")}
                    </Button>
                  )}
                </div>
              }
            />
            {isSaml(sso) ? (
              <SamlRows saml={sso.saml} />
            ) : (
              <SettingsRow
                title={t("org.sso.clientId", "Client id")}
                control={<CopyValue value={sso.client_id} label={t("org.sso.copyClientId", "Copy client id")} />}
              />
            )}
            <SettingsRow
              title={t("org.sso.domains", "Email domains")}
              description={t("org.sso.domainsHint", "Verified domains' addresses sign in through the provider.")}
            />
            {sso.domains.map((d) => {
              const domain = (
                <span className="flex min-w-0 items-center gap-8">
                  <span className="truncate">{d.domain}</span>
                  <Badge tone={d.verified ? "success" : "warning"}>
                    {d.verified ? t("org.sso.verified", "Verified") : t("org.sso.unverified", "Unverified")}
                  </Badge>
                </span>
              );
              if (d.verified)
                return <SettingsRow key={d.domain} title={domain} description={t("org.sso.domainVerified", "Its addresses sign in through the provider.")} />;
              return (
                <CopyRow
                  key={d.domain}
                  title={domain}
                  hint={tRich("org.sso.domainUnverified", "Add this TXT record at {name}, then verify.", {
                    name: <Code className="text-nowrap">{d.record_name}</Code>,
                  })}
                  value={d.record_value}
                  label={t("org.sso.copyRecord", "Copy TXT value")}
                >
                  {canManage && (
                    <Button size="sm" loading={verify.isPending} onClick={() => verify.mutate()}>
                      {t("org.sso.verify", "Verify")}
                    </Button>
                  )}
                </CopyRow>
              );
            })}
            <SettingsRow
              title={t("org.sso.newMembers", "New members from SSO")}
              description={
                security.sso_default_role
                  ? t("org.sso.joinAsHint", "People without an invitation join as {role}.", { role: security.sso_default_role.name })
                  : t("org.sso.inviteOnlyHint", "Only invited people can join through the provider.")
              }
            />
            {!isSaml(sso) && (
              <SettingsRow
                title={t("org.sso.addresses", "Email addresses")}
                description={
                  sso.require_email_verified
                    ? t("org.sso.addressesVerified", "Only addresses the provider marks verified sign in.")
                    : t("org.sso.addressesAny", "The provider's unverified addresses sign in too.")
                }
              />
            )}
            {sso.confirms_sign_in === false && (
              <SettingsRow
                title={t("org.sso.recentSignIn", "Recent sign-in")}
                description={
                  security.require_sso
                    ? t("org.sso.recentSignInImpossible", "SSO can't confirm one and is required, so members can't.")
                    : t("org.sso.recentSignInElsewhere", "SSO can't confirm one; members use a password or a link.")
                }
              />
            )}
            <SettingsRow title={t("org.sso.button", "Sign-in button")} description={buttonSentence(sso)} />
            {isSaml(sso) ? (
              <SamlAddresses acsUrl={security.saml_acs_url} entityId={security.saml_entity_id} />
            ) : (
              <>
                <CopyRow
                  title={t("org.sso.redirectUrl", "Redirect URL")}
                  hint={
                    sso.own_redirect
                      ? t("org.sso.registerRedirect", "Register it at the provider as the sign-in callback.")
                      : t("org.sso.sharedRedirect", "Every organization shares it; switch to your own.")
                  }
                  value={sso.redirect_url}
                  label={t("org.sso.copyRedirect", "Copy redirect URL")}
                />
                {!sso.own_redirect && <OwnRedirect org={org} url={security.sso_redirect_url} canManage={canManage} />}
                <SettingsRow
                  title={t("org.sso.keyId", "Key id")}
                  description={t("org.sso.keyIdHint", "The master key that encrypts the client secret.")}
                  control={
                    <Text mono variant="caption" weight="regular" tone="secondary">
                      {sso.key_id}
                    </Text>
                  }
                />
              </>
            )}
          </>
        )}
      </SettingsGroup>
      {editing && (
        <SsoDialog
          org={org}
          current={sso ?? null}
          defaultRole={security.sso_default_role?.id ?? null}
          ownRedirectUrl={security.sso_redirect_url}
          acsUrl={security.saml_acs_url}
          entityId={security.saml_entity_id}
          onClose={() => setEditing(false)}
        />
      )}
      <DialogScope open={disconnecting}>
        <DisconnectDialog org={org} required={security.require_sso} open={disconnecting} onOpenChange={setDisconnecting} />
      </DialogScope>
    </Section>
  );
}

function OwnRedirect({ org, url, canManage }: { org: string; url: string; canManage: boolean }) {
  const move = useApiMutation({
    mutationFn: async () =>
      data(
        await api.POST("/platform/v1/orgs/{org}/security/sso/own-redirect", {
          params: { path: { org } },
          body: { next: window.location.pathname },
        }),
      ),
    onSuccess: (r) => window.location.assign(r.authorization_url),
  });
  return (
    <CopyRow
      title={t("org.sso.ownRedirect", "Your own redirect URL")}
      hint={t("org.sso.ownRedirectHint", "Add it at the provider, then switch to it.")}
      value={url}
      label={t("org.sso.copyOwnRedirect", "Copy your own redirect URL")}
    >
      {canManage && (
        <Button size="sm" loading={move.isPending} onClick={() => move.mutate()}>
          {t("org.sso.switchRedirect", "Switch")}
        </Button>
      )}
    </CopyRow>
  );
}

// An address people copy into their identity provider is shown whole, so it can be checked there character by character.
function Address({ value, label }: { value: string; label: string }) {
  return (
    <div className="flex min-w-0 items-center gap-8">
      <Code>{value}</Code>
      <CopyButton value={value} label={label} size="xs" />
    </div>
  );
}

function useMovedToOwnRedirect() {
  useEffect(() => {
    if (takeFragment("sso_redirect") === "own")
      toast.success(t("org.sso.movedToOwnRedirect", "Single sign-on now uses your own redirect URL"), { id: "sso-redirect" });
  }, []);
}

function DisconnectDialog({ org, required, open, onOpenChange }: { org: string; required: boolean; open: boolean; onOpenChange: (open: boolean) => void }) {
  const disconnect = useApiMutation({
    mutationFn: async () => {
      await api.DELETE("/platform/v1/orgs/{org}/security/sso", { params: { path: { org } } });
    },
    invalidates: [securityQuery(org).queryKey, orgViewKey(org)],
    onSuccess: () => {
      onOpenChange(false);
      toast(t("org.sso.disconnected", "Identity provider disconnected"));
    },
    onError: () => onOpenChange(false),
  });
  return (
    <AlertDialog
      open={open}
      onOpenChange={onOpenChange}
      tone="danger"
      title={t("org.sso.disconnectConfirm", "Disconnect identity provider?")}
      description={
        required
          ? t("org.sso.disconnectRequiredHint", "Required single sign-on turns off too; members sign in with a password or a sign-in link again.")
          : t("org.sso.disconnectHint", "Members sign in with a password or a sign-in link again.")
      }
      confirmLabel={t("org.sso.disconnect", "Disconnect")}
      loading={disconnect.isPending}
      onConfirm={() => disconnect.mutateAsync()}
    />
  );
}

const sameApp = (current: SsoView, issuer: string, clientId: string) =>
  current.issuer === issuer.trim().replace(/\/+$/, "") && current.client_id === clientId.trim();

function buttonSentence(sso: SsoView): string {
  if (sso.name)
    return sso.auto_redirect
      ? t("org.sso.buttonNamedAuto", "Says Continue with {name} and starts on its own.", { name: sso.name })
      : t("org.sso.buttonNamed", "Says Continue with {name}.", { name: sso.name });
  return sso.auto_redirect
    ? t("org.sso.buttonPlainAuto", "Says Continue with SSO and starts on its own.")
    : t("org.sso.buttonPlain", "Says Continue with SSO.");
}

function SsoDialog({
  org,
  current,
  defaultRole,
  ownRedirectUrl,
  acsUrl,
  entityId,
  onClose,
}: {
  org: string;
  current: SsoView | null;
  defaultRole: string | null;
  ownRedirectUrl: string;
  acsUrl: string;
  entityId: string;
  onClose: () => void;
}) {
  const stored: Protocol | null = current ? (isSaml(current) ? "saml" : "oidc") : null;
  const [protocol, setProtocol] = useState<Protocol>(stored ?? "oidc");
  const [saml, setSaml] = useState(() => samlDraft(isSaml(current) ? current.saml : null));
  const oidcCurrent = stored === "oidc" ? current : null;
  const oidcStored = oidcCurrent !== null;
  const [issuer, setIssuer] = useState(oidcCurrent?.issuer ?? "");
  const [clientId, setClientId] = useState(oidcCurrent?.client_id ?? "");
  const [secret, setSecret] = useState("");
  const [domains, setDomains] = useState<string[]>(current?.domains.map((d) => d.domain) ?? []);
  const [role, setRole] = useState(defaultRole ?? INVITE_ONLY);
  const [buttonName, setButtonName] = useState(current?.name ?? "");
  const [autoRedirect, setAutoRedirect] = useState(current?.auto_redirect ?? false);
  const [requireVerified, setRequireVerified] = useState(current?.require_email_verified ?? true);
  const unsaved = useEdited([protocol, saml, issuer, clientId, secret, domains, role, buttonName, autoRedirect, requireVerified]);
  const cat = useCatalogue(org);
  const giver = useOrgGiver(org);
  const roles = rolesOfScope(useRoles(org), "org").filter((r) => r.id !== "owner");
  const chosen = roles.find((r) => r.id === role);
  const save = useApiMutation({
    mutationFn: async () =>
      data(
        await api.PUT("/platform/v1/orgs/{org}/security/sso", {
          params: { path: { org } },
          body: {
            protocol,
            domains,
            default_role: role === INVITE_ONLY ? null : role,
            name: buttonName.trim(),
            auto_redirect: autoRedirect,
            ...(protocol === "saml"
              ? { saml: samlBody(saml) }
              : {
                  issuer: issuer.trim(),
                  client_id: clientId.trim(),
                  require_email_verified: requireVerified,
                  ...(secret ? { client_secret: secret } : {}),
                }),
          },
        }),
      ),
    invalidates: [securityQuery(org).queryKey, orgViewKey(org)],
    onSuccess: () => {
      toast.success(current ? t("org.sso.saved", "Single sign-on saved") : t("org.sso.connected", "Identity provider connected"));
      onClose();
    },
  });
  const addDomain = (raw: string) => {
    const found = raw
      .toLowerCase()
      .split(/[\s,;]+/)
      .filter(Boolean);
    const bad = found.filter((d) => !looksLikeDomain(d));
    if (bad.length)
      toast.warning(
        t("org.sso.notDomains", "{count, plural, one {{domains} isn't a domain, like example.com} other {{domains} aren't domains, like example.com}}", {
          count: bad.length,
          domains: bad.join(", "),
        }),
      );
    const good = found.filter(looksLikeDomain);
    if (good.length) setDomains((list) => [...new Set([...list, ...good])]);
  };
  const providerReason = !issuer.trim()
    ? t("org.sso.enterIssuer", "Enter the issuer URL")
    : !/^https?:\/\/\S+$/.test(issuer.trim())
      ? t("org.sso.issuerIsUrl", "The issuer is a URL, like https://login.example.com")
      : undefined;
  const clientReason = !clientId.trim()
    ? t("org.sso.enterClientId", "Enter the client id")
    : !secret && (!oidcCurrent || !sameApp(oidcCurrent, issuer, clientId))
      ? t("org.sso.enterSecret", "Enter the client secret")
      : undefined;
  const samlStored = stored === "saml";
  const blocked = protocol === "saml" ? (metadataReason(saml, samlStored) ?? attributesReason(saml)) : (providerReason ?? clientReason);
  // The server keeps the shared address only for the same issuer and client id; another app is registered anew.
  const keepsShared = !!oidcCurrent && !oidcCurrent.own_redirect && sameApp(oidcCurrent, issuer, clientId);
  const redirectUrl = keepsShared ? oidcCurrent.redirect_url : ownRedirectUrl;
  const movesToOwn = !!oidcCurrent && !oidcCurrent.own_redirect && !keepsShared;
  const redirectField = (
    <Field
      label={t("org.sso.redirectUrl", "Redirect URL")}
      description={movesToOwn ? t("org.sso.newAppOwnRedirect", "Another issuer or client id uses your own redirect URL; register this one.") : undefined}
    >
      <Address value={redirectUrl} label={t("org.sso.copyRedirect", "Copy redirect URL")} />
    </Field>
  );
  const switching = stored !== null && stored !== protocol;
  const switchHint = t("org.sso.switchHint", "Saving replaces the connection and ends the sessions it signed in.");
  const oidcSteps = [
    {
      id: "issuer",
      title: t("org.sso.issuerStep", "Where is your identity provider?"),
      description: switching
        ? switchHint
        : t("org.sso.issuerStepHint", "Create an OpenID Connect app at your provider with this redirect URL, then enter its issuer URL."),
      blockedReason: providerReason,
      content: (
        <div className="flex flex-col gap-16">
          <ProtocolChoice value={protocol} onChange={setProtocol} />
          {redirectField}
          <Input
            label={t("org.sso.issuerUrl", "Issuer URL")}
            placeholder={t("org.sso.issuerExample", "https://login.example.com")}
            value={issuer}
            onChange={(e) => setIssuer(e.target.value)}
            autoFocus
          />
        </div>
      ),
    },
    {
      id: "client",
      title: t("org.sso.clientStep", "Which app signs people in?"),
      description: oidcStored
        ? t("org.sso.clientStepEditHint", "The app's client id; an empty secret keeps the stored one for the same issuer and app.")
        : t("org.sso.clientStepHint", "The app's client id and secret."),
      blockedReason: clientReason,
      content: (
        <div className="flex flex-col gap-12">
          <Input
            aria-label={t("org.sso.clientId", "Client id")}
            placeholder={t("org.sso.clientId", "Client id")}
            value={clientId}
            onChange={(e) => setClientId(e.target.value)}
          />
          <Input
            secret
            aria-label={t("org.sso.clientSecret", "Client secret")}
            placeholder={t("org.sso.clientSecret", "Client secret")}
            value={secret}
            onChange={(e) => setSecret(e.target.value)}
            autoComplete="off"
          />
          {movesToOwn && redirectField}
        </div>
      ),
    },
  ];
  const samlSteps = [
    {
      id: "issuer",
      title: t("org.sso.issuerStep", "Where is your identity provider?"),
      description: switching
        ? switchHint
        : t("org.sso.samlRegisterStepHint", "Create a SAML app at your provider with these two addresses, then copy its metadata."),
      content: (
        <div className="flex flex-col gap-16">
          <ProtocolChoice value={protocol} onChange={setProtocol} />
          <SamlRegister acsUrl={acsUrl} entityId={entityId} />
        </div>
      ),
    },
    {
      id: "saml-metadata",
      title: t("org.sso.samlMetadataStep", "Where is the provider's metadata?"),
      description: samlStored
        ? t("org.sso.samlMetadataStepEditHint", "Leave it empty to keep the stored metadata; an address is read again on save.")
        : t("org.sso.samlMetadataStepHint", "From an address, Kaeso follows certificate changes; pasted XML stays as it is."),
      blockedReason: metadataReason(saml, samlStored),
      content: <SamlMetadata draft={saml} onChange={setSaml} />,
    },
    {
      id: "saml-attributes",
      title: t("org.sso.samlAttributesStep", "Which values name the person?"),
      description: t("org.sso.samlAttributesStepHint", "The name id links the account; the address comes from it unless you name an attribute."),
      blockedReason: attributesReason(saml),
      content: <SamlAttributes draft={saml} onChange={setSaml} />,
    },
  ];
  return (
    <StepDialog
      open
      onOpenChange={(o) => !o && onClose()}
      unsaved={unsaved}
      title={current ? t("org.sso.edit", "Edit single sign-on") : t("org.sso.connect", "Connect an identity provider")}
      submitLabel={current ? common.save() : t("org.sso.connectShort", "Connect")}
      submitting={save.isPending}
      onSubmit={() => !blocked && domains.length > 0 && save.mutate()}
      steps={[
        ...(protocol === "saml" ? samlSteps : oidcSteps),
        {
          id: "domains",
          title: t("org.sso.domainsStep", "Which email domains sign in with it?"),
          description: t("org.sso.domainsStepHint", "Your organization's own domains, not public mail; type one and press Enter."),
          blockedReason: domains.length === 0 ? t("org.sso.addDomain", "Add at least one email domain") : undefined,
          content: (
            <Combobox
              multiple
              aria-label={t("org.sso.domains", "Email domains")}
              placeholder={t("org.sso.domainExample", "example.com")}
              options={domains.map((d) => ({ value: d, label: d }))}
              value={domains}
              onValueChange={setDomains}
              onCreate={addDomain}
              emptyText={t("org.sso.typeDomain", "Type a domain")}
            />
          ),
        },
        {
          id: "join",
          title: t("org.sso.joinStep", "Can people join without an invitation?"),
          description: role === INVITE_ONLY ? t("org.sso.inviteOnlyHint", "Only invited people can join through the provider.") : (chosen?.description ?? ""),
          content: (
            <RolePicker
              appearance="select"
              aria-label={t("org.sso.uninvited", "People without an invitation")}
              fullWidth
              value={role}
              onValueChange={setRole}
              roles={[
                {
                  value: INVITE_ONLY,
                  label: t("org.sso.inviteOnly", "Invite only"),
                  description: t("org.sso.inviteOnlyShort", "Only invited people can join"),
                },
                ...roleOptions(cat, roles, giver).map((o) => ({ ...o, label: t("org.sso.joinAs", "Join as {role}", { role: o.label }) })),
              ]}
            />
          ),
        },
        {
          id: "sign-in",
          title: t("org.sso.signInStep", "How does the sign-in page offer it?"),
          description: t("org.sso.signInStepHint", "The name on its button, and whether sign-in starts at the provider without a click."),
          content: (
            <div className="flex flex-col gap-16">
              <Input
                label={t("org.sso.buttonName", "Name on the button")}
                placeholder={t("org.sso.buttonNameExample", "Acme ID")}
                description={t("org.sso.buttonNameHint", "Leave it empty to say SSO.")}
                value={buttonName}
                onChange={(e) => setButtonName(e.target.value)}
                maxLength={50}
              />
              <Switch
                label={t("org.sso.autoRedirect", "Start without a click")}
                description={t("org.sso.autoRedirectHint", "After the email, sign-in goes straight to the provider when it's the only way in.")}
                checked={autoRedirect}
                onCheckedChange={setAutoRedirect}
              />
              {protocol === "saml" ? (
                <IdpInitiatedSwitch draft={saml} onChange={setSaml} />
              ) : (
                <Switch
                  label={t("org.sso.requireVerified", "Require verified addresses")}
                  description={t(
                    "org.sso.requireVerifiedHint",
                    "Refuses tokens that don't mark the address as verified; turn off only for a provider that never does.",
                  )}
                  checked={requireVerified}
                  onCheckedChange={setRequireVerified}
                />
              )}
            </div>
          ),
        },
      ]}
    />
  );
}

function Requirements({ org, security }: { org: string; security: SecurityView }) {
  const needs = useNeedsRight(org);
  const rights = useOrgRights(org);
  const [confirming, setConfirming] = useState<"sso" | "2fa" | null>(null);
  const requireSso = useRequireSso(org);
  const require2fa = useRequire2fa(org);
  const ssoReason = !rights.has("security.sso.require")
    ? needs("security.sso.require")
    : !security.sso
      ? t("org.sso.connectFirst", "Connect an identity provider first")
      : undefined;
  const tfaReason = rights.has("security.2fa.require") ? undefined : needs("security.2fa.require");
  return (
    <Section spacing="settings" title={t("org.security.requirements", "Requirements")}>
      <SettingsGroup>
        <SettingsRow
          title={t("org.sso.require", "Require single sign-on")}
          description={
            security.sso
              ? t("org.sso.requireHint", "Accounts at its domains use only SSO; guests keep their own.")
              : t("org.sso.connectFirstHint", "Connect an identity provider first.")
          }
          control={
            <SavedSwitch
              aria-label={t("org.sso.require", "Require single sign-on")}
              checked={security.require_sso}
              disabled={!!ssoReason}
              {...(ssoReason ? { disabledReason: ssoReason } : {})}
              save={(on) => {
                if (!on) return requireSso.mutateAsync(false);
                setConfirming("sso");
                return undefined;
              }}
            />
          }
        />
        <SettingsRow
          title={t("org.twoFactor.require", "Require two-factor authentication")}
          description={t("org.twoFactor.requireHint", "Needs a code at sign-in; single sign-on counts as one.")}
          control={
            <SavedSwitch
              aria-label={t("org.twoFactor.require", "Require two-factor authentication")}
              checked={security.require_2fa}
              disabled={!!tfaReason}
              {...(tfaReason ? { disabledReason: tfaReason } : {})}
              save={(on) => {
                if (!on) return require2fa.mutateAsync(false);
                setConfirming("2fa");
                return undefined;
              }}
            />
          }
        />
      </SettingsGroup>
      <DialogScope open={confirming === "sso"}>
        <RequireSsoDialog org={org} open={confirming === "sso"} onOpenChange={(o) => !o && setConfirming(null)} />
      </DialogScope>
      <DialogScope open={confirming === "2fa"}>
        <Require2faDialog org={org} open={confirming === "2fa"} onOpenChange={(o) => !o && setConfirming(null)} />
      </DialogScope>
    </Section>
  );
}

function useRequireSso(org: string, onDone?: () => void) {
  return useApiMutation({
    mutationFn: async (on: boolean) =>
      data(await api.PUT("/platform/v1/orgs/{org}/security/require-sso", { params: { path: { org } }, body: { enabled: on } })),
    answers: securityQuery(org),
    invalidates: [securityQuery(org).queryKey, orgViewKey(org), ["session"]],
    onSuccess: (s) => {
      onDone?.();
      toast.success(s.require_sso ? t("org.sso.requiredOn", "Single sign-on is required") : t("org.sso.requiredOff", "Single sign-on is no longer required"));
    },
    onError: onDone,
  });
}

function useRequire2fa(org: string, onDone?: () => void) {
  return useApiMutation({
    mutationFn: async (on: boolean) =>
      data(await api.PUT("/platform/v1/orgs/{org}/security/require-2fa", { params: { path: { org } }, body: { enabled: on } })),
    answers: securityQuery(org),
    invalidates: [securityQuery(org).queryKey, orgViewKey(org), ["session"]],
    onSuccess: (s) => {
      onDone?.();
      toast.success(
        s.require_2fa
          ? t("org.twoFactor.requiredOn", "Two-factor authentication is required")
          : t("org.twoFactor.requiredOff", "Two-factor authentication is no longer required"),
      );
    },
    onError: onDone,
  });
}

function RequireSsoDialog({ org, open, onOpenChange }: { org: string; open: boolean; onOpenChange: (open: boolean) => void }) {
  const requireSso = useRequireSso(org, () => onOpenChange(false));
  return (
    <AlertDialog
      open={open}
      onOpenChange={onOpenChange}
      tone="warning"
      title={t("org.sso.requireConfirm", "Require single sign-on?")}
      description={t("org.sso.requireConfirmHint", "Accounts at its verified domains then sign in only through SSO, and their other sessions end.")}
      confirmLabel={t("org.sso.require", "Require single sign-on")}
      loading={requireSso.isPending}
      onConfirm={() => requireSso.mutateAsync(true)}
    />
  );
}

// The members named in the confirmation; the rest are counted.
const NAMED = 3;

function Require2faDialog({ org, open, onOpenChange }: { org: string; open: boolean; onOpenChange: (open: boolean) => void }) {
  const require2fa = useRequire2fa(org, () => onOpenChange(false));
  const session = useSession();
  const locked = useQuery({ ...membersWithout2faQuery(org), enabled: open });
  const description = () => {
    if (locked.isPending) return t("org.twoFactor.checking", "Checking who would be locked out…");
    if (locked.isError) return t("org.twoFactor.checkFailed", "Kaeso couldn't check who would be locked out; members without it can't open the organization.");
    const others = locked.data.filter((m) => m.id !== session.user.id);
    const self = others.length < locked.data.length;
    if (others.length === 0)
      return self
        ? t("org.twoFactor.onlyYou", "Only you don't use it yet: the organization closes to you until you set it up.")
        : t("org.twoFactor.nobodyLockedOut", "Every active member has it or signs in through single sign-on.");
    const named = others.slice(0, NAMED).map((m) => m.name);
    const rest = others.length - named.length;
    const names = rest > 0 ? listOf([...named, t("org.twoFactor.andMore", "{count, plural, other {# more}}", { count: rest })]) : listOf(named);
    return self
      ? t(
          "org.twoFactor.lockedOutAndYou",
          "You and {count, plural, one {# member} other {# members}} can't open the organization until you set it up: {names}.",
          { count: others.length, names },
        )
      : t("org.twoFactor.lockedOut", "{count, plural, one {# member} other {# members}} can't open the organization until they set it up: {names}.", {
          count: others.length,
          names,
        });
  };
  return (
    <AlertDialog
      open={open}
      onOpenChange={onOpenChange}
      tone="warning"
      title={t("org.twoFactor.requireConfirm", "Require two-factor authentication?")}
      description={description()}
      confirmLabel={t("org.twoFactor.require", "Require two-factor authentication")}
      loading={require2fa.isPending}
      onConfirm={() => require2fa.mutateAsync(true)}
    />
  );
}

function OrgNetworks({ org, networks }: { org: string; networks: string[] }) {
  const rights = useOrgRights(org);
  return (
    <AllowedNetworks
      as="row"
      networks={networks}
      note={t("org.networks.note", "For API keys; sign-ins aren't checked.")}
      empty={t("org.networks.empty", "API keys work from every address; sign-ins aren't checked.")}
      hint={t("org.networks.hint", "One IPv4 or IPv6 network per line, such as 203.0.113.0/24; empty allows every address.")}
      canEdit={rights.has("security.allowed_networks.manage")}
      warnsOwnAddress
      invalidates={[securityQuery(org).queryKey, orgViewKey(org)]}
      save={async (allowed_networks) =>
        data(await api.PUT("/platform/v1/orgs/{org}/security/allowed-networks", { params: { path: { org } }, body: { allowed_networks } }))
      }
    />
  );
}

function KeyPolicy({ org, days }: { org: string; days: number | null }) {
  const needs = useNeedsRight(org);
  const rights = useOrgRights(org);
  const canManage = rights.has("security.key_policy.manage");
  const draft = useDraft(String(days ?? ""));
  const save = useApiMutation({
    mutationFn: async (next: number | null) =>
      data(await api.PUT("/platform/v1/orgs/{org}/security/key-policy", { params: { path: { org } }, body: { max_key_lifetime_days: next } })),
    answers: securityQuery(org),
    invalidates: [securityQuery(org).queryKey, orgViewKey(org)],
    onSuccess: () => toast.success(t("org.keyLifetime.saved", "Key lifetime saved")),
  });
  const value = Number(draft.value);
  const problem = !draft.value
    ? t("org.keyLifetime.enterDays", "Enter a number of days")
    : !Number.isInteger(value) || value < 1
      ? t("org.wholeDays", "Enter whole days, at least 1")
      : undefined;
  return (
    <>
      <SettingsRow
        title={t("org.keyLifetime.noLimit", "Unlimited key lifetime")}
        description={
          days === null
            ? t("org.keyLifetime.never", "Keys may never expire.")
            : t("org.keyLifetime.within", "New keys expire within {days}; projects can set less.", {
                days: t("org.days", "{count, plural, one {# day} other {# days}}", { count: days }),
              })
        }
        control={
          <SavedSwitch
            aria-label={t("org.keyLifetime.noLimit", "Unlimited key lifetime")}
            checked={days === null}
            disabled={!canManage}
            {...(canManage ? {} : { disabledReason: needs("security.key_policy.manage") })}
            save={(on) => {
              draft.reset();
              return save.mutateAsync(on ? null : 90);
            }}
          />
        }
      />
      {days !== null && (
        <SettingsRow
          title={t("org.keyLifetime.max", "Maximum lifetime")}
          description={
            <HintAndReason
              hint={t("org.keyLifetime.maxHint", "New keys only; existing keys keep their expiry.")}
              reason={canManage ? undefined : needs("security.key_policy.manage")}
            />
          }
          control={
            <SavedField
              number
              changed={draft.changed}
              reason={problem}
              error={save.variables === value ? refusal(save.error) : undefined}
              saving={save.isPending && draft.changed}
              onSave={() => {
                draft.edit(String(value));
                if (value !== days) save.mutate(value);
              }}
              onReset={draft.reset}
            >
              <NumberInput
                aria-label={t("org.keyLifetime.title", "Maximum key lifetime")}
                size="sm"
                integer
                value={draft.value}
                onValueChange={draft.edit}
                min="1"
                step="1"
                unit={t("org.daysUnit", "days")}
                disabled={!canManage}
              />
            </SavedField>
          }
        />
      )}
    </>
  );
}
