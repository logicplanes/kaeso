import { useState } from "react";
import { Badge, CopyButton, Field, Input, Segmented, Select, SettingsRow, Switch, Text, Textarea } from "@logicplanes/kaeso-ui";
import { formatDate, formatRelative } from "@logicplanes/kaeso-ui/format";
import type { SamlCertificate, SamlView, SsoView } from "~/api/generated/types";
import { t } from "~/i18n";

export type Protocol = "oidc" | "saml";
export type NameIdFormat = "email" | "persistent" | "unspecified";
type Source = "url" | "xml";

const DAY = 86_400_000;
// Within this many days of its expiry a certificate is flagged, unless another one outlives it.
const SOON_DAYS = 30;

export const protocolName = (protocol: string): string => (protocol === "saml" ? t("org.sso.saml", "SAML 2.0") : t("org.sso.oidc", "OpenID Connect"));

export function fingerprint(sha256: string): string {
  return (sha256.toUpperCase().match(/../g) ?? []).join(":");
}

type Health = "fine" | "soon" | "expired" | "unknown";

function health(cert: SamlCertificate, now: number): Health {
  if (!cert.not_after) return "unknown";
  const left = Date.parse(cert.not_after) - now;
  if (left <= 0) return "expired";
  return left <= SOON_DAYS * DAY ? "soon" : "fine";
}

function CertificateRow({ cert, spare, now }: { cert: SamlCertificate; spare: boolean; now: number }) {
  const state = health(cert, now);
  const badge =
    state === "expired" ? (
      <Badge tone={spare ? "neutral" : "danger"}>{t("org.sso.certExpired", "Expired")}</Badge>
    ) : state === "soon" ? (
      <Badge tone={spare ? "neutral" : "warning"}>{t("org.sso.certExpiresSoon", "Expires soon")}</Badge>
    ) : null;
  return (
    <SettingsRow
      title={
        <span className="flex min-w-0 items-center gap-8">
          <CopyButton display="inline" value={fingerprint(cert.sha256)} label={t("org.sso.copyFingerprint", "Copy SHA-256 fingerprint")} />
          {badge}
        </span>
      }
      description={
        !cert.not_after
          ? t("org.sso.certNoExpiry", "No expiry date given.")
          : state === "expired"
            ? t("org.sso.certExpiredOn", "Expired on {date}.", { date: formatDate(cert.not_after) })
            : t("org.sso.certExpiresOn", "Expires on {date}.", { date: formatDate(cert.not_after) })
      }
    />
  );
}

function nameIdSentence(format: string): string {
  if (format === "persistent") return t("org.sso.nameIdPersistent", "Asks for a persistent id that never changes.");
  if (format === "unspecified") return t("org.sso.nameIdUnspecified", "Takes the format the provider sends.");
  return t("org.sso.nameIdEmail", "Asks for the email address.");
}

export function SamlRows({ saml }: { saml: SamlView }) {
  const [now] = useState(() => Date.now());
  const fine = saml.certificates.filter((c) => health(c, now) === "fine" || health(c, now) === "unknown").length;
  return (
    <>
      <SettingsRow
        title={t("org.sso.signInAddress", "Sign-in address")}
        description={
          <Text truncate tone="secondary">
            {saml.sso_url}
          </Text>
        }
      />
      <SettingsRow
        title={t("org.sso.metadata", "Metadata")}
        description={
          saml.metadata_url
            ? saml.metadata_read_at
              ? t("org.sso.metadataRead", "Read from its address every six hours; last {when}.", { when: formatRelative(saml.metadata_read_at) })
              : t("org.sso.metadataAddress", "Read from its address every six hours.")
            : t("org.sso.metadataPasted", "Pasted; paste it again when the certificate changes.")
        }
        control={
          saml.metadata_url ? <CopyButton display="inline" value={saml.metadata_url} label={t("org.sso.copyMetadataUrl", "Copy metadata URL")} /> : undefined
        }
      />
      <SettingsRow
        title={t("org.sso.certificates", "Signing certificates")}
        description={t("org.sso.certificatesHint", "Answers must be signed with one of these.")}
      />
      {saml.certificates.map((cert) => (
        <CertificateRow key={cert.sha256} cert={cert} now={now} spare={fine > 0 && health(cert, now) !== "fine"} />
      ))}
      <SettingsRow title={t("org.sso.nameId", "Name id")} description={nameIdSentence(saml.name_id_format)} />
      <SettingsRow
        title={t("org.sso.emailFrom", "Email address")}
        description={
          saml.email_attribute
            ? t("org.sso.fromAttribute", "From the attribute {name}.", { name: saml.email_attribute })
            : t("org.sso.emailFromNameId", "The name id is the address.")
        }
      />
      <SettingsRow
        title={t("org.sso.nameFrom", "Name")}
        description={
          saml.name_attribute
            ? t("org.sso.fromAttribute", "From the attribute {name}.", { name: saml.name_attribute })
            : t("org.sso.nameNotRead", "Not read; people set their own name.")
        }
      />
      <SettingsRow
        title={t("org.sso.groupsFrom", "Groups")}
        description={
          saml.groups_attribute
            ? t("org.sso.fromAttribute", "From the attribute {name}.", { name: saml.groups_attribute })
            : t("org.sso.groupsFromClaim", "From the attribute named like the group rules' claim.")
        }
      />
      <SettingsRow
        title={t("org.sso.idpInitiated", "Sign-in from the provider")}
        description={
          saml.idp_initiated
            ? t("org.sso.idpInitiatedOn", "Allowed from its app launcher.")
            : t("org.sso.idpInitiatedOff", "Off; sign-in starts on Kaeso's sign-in page.")
        }
      />
    </>
  );
}

export function SamlAddresses({ acsUrl, entityId }: { acsUrl: string; entityId: string }) {
  return (
    <>
      <SettingsRow
        title={t("org.sso.acsUrl", "ACS URL")}
        description={t("org.sso.acsUrlHint", "Register it at the provider as the reply address.")}
        control={<CopyButton display="inline" value={acsUrl} label={t("org.sso.copyAcsUrl", "Copy ACS URL")} />}
      />
      <SettingsRow
        title={t("org.sso.entityId", "Entity id")}
        description={t("org.sso.entityIdHint", "Register it as the audience; it serves Kaeso's metadata.")}
        control={<CopyButton display="inline" value={entityId} label={t("org.sso.copyEntityId", "Copy entity id")} />}
      />
    </>
  );
}

export function ProtocolChoice({ value, onChange }: { value: Protocol; onChange: (p: Protocol) => void }) {
  return (
    <Segmented
      aria-label={t("org.sso.protocol", "Protocol")}
      fullWidth
      value={value}
      onValueChange={(v) => onChange(v === "saml" ? "saml" : "oidc")}
      options={[
        { value: "oidc", label: protocolName("oidc") },
        { value: "saml", label: protocolName("saml") },
      ]}
    />
  );
}

export interface SamlDraft {
  source: Source;
  metadataUrl: string;
  metadataXml: string;
  nameIdFormat: NameIdFormat;
  emailAttribute: string;
  nameAttribute: string;
  groupsAttribute: string;
  idpInitiated: boolean;
}

const asFormat = (value: string | undefined): NameIdFormat => (value === "persistent" || value === "unspecified" ? value : "email");

export function samlDraft(saml: SamlView | null | undefined): SamlDraft {
  return {
    source: saml && !saml.metadata_url ? "xml" : "url",
    metadataUrl: saml?.metadata_url ?? "",
    metadataXml: "",
    nameIdFormat: asFormat(saml?.name_id_format),
    emailAttribute: saml?.email_attribute ?? "",
    nameAttribute: saml?.name_attribute ?? "",
    groupsAttribute: saml?.groups_attribute ?? "",
    idpInitiated: saml?.idp_initiated ?? false,
  };
}

export function samlBody(draft: SamlDraft) {
  const url = draft.metadataUrl.trim();
  const xml = draft.metadataXml.trim();
  return {
    ...(draft.source === "url" && url ? { metadata_url: url } : {}),
    ...(draft.source === "xml" && xml ? { metadata_xml: draft.metadataXml } : {}),
    name_id_format: draft.nameIdFormat,
    email_attribute: draft.emailAttribute.trim(),
    name_attribute: draft.nameAttribute.trim(),
    groups_attribute: draft.groupsAttribute.trim(),
    idp_initiated: draft.idpInitiated,
  };
}

export function metadataReason(draft: SamlDraft, stored: boolean): string | undefined {
  if (draft.source === "url") {
    const url = draft.metadataUrl.trim();
    if (!url) return stored ? undefined : t("org.sso.enterMetadataUrl", "Enter the metadata URL");
    return /^https?:\/\/\S+$/.test(url) ? undefined : t("org.sso.metadataUrlIsUrl", "The metadata URL is a URL, like https://idp.example.com/metadata");
  }
  if (draft.metadataXml.trim()) return undefined;
  return stored ? undefined : t("org.sso.pasteMetadata", "Paste the provider's metadata XML");
}

export function attributesReason(draft: SamlDraft): string | undefined {
  return draft.nameIdFormat === "persistent" && !draft.emailAttribute.trim()
    ? t("org.sso.emailAttributeNeeded", "A persistent id isn't an address; name the email attribute")
    : undefined;
}

export function SamlRegister({ acsUrl, entityId }: { acsUrl: string; entityId: string }) {
  return (
    <>
      <Field label={t("org.sso.acsUrl", "ACS URL")} description={t("org.sso.acsUrlField", "Also called the reply URL or single sign-on URL.")}>
        <CopyButton display="inline" value={acsUrl} label={t("org.sso.copyAcsUrl", "Copy ACS URL")} />
      </Field>
      <Field label={t("org.sso.entityId", "Entity id")} description={t("org.sso.entityIdField", "Also called the audience or identifier.")}>
        <CopyButton display="inline" value={entityId} label={t("org.sso.copyEntityId", "Copy entity id")} />
      </Field>
    </>
  );
}

export function SamlMetadata({ draft, onChange }: { draft: SamlDraft; onChange: (d: SamlDraft) => void }) {
  return (
    <div className="flex flex-col gap-16">
      <Segmented
        aria-label={t("org.sso.metadataSource", "Metadata from")}
        fullWidth
        value={draft.source}
        onValueChange={(v) => onChange({ ...draft, source: v === "xml" ? "xml" : "url" })}
        options={[
          { value: "url", label: t("org.sso.metadataFromUrl", "An address") },
          { value: "xml", label: t("org.sso.metadataFromXml", "Pasted XML") },
        ]}
      />
      {draft.source === "url" ? (
        <Input
          label={t("org.sso.metadataUrl", "Metadata URL")}
          placeholder={t("org.sso.metadataUrlExample", "https://idp.example.com/saml/metadata")}
          value={draft.metadataUrl}
          onChange={(e) => onChange({ ...draft, metadataUrl: e.target.value })}
          autoFocus
        />
      ) : (
        <Textarea
          label={t("org.sso.metadataXml", "Metadata XML")}
          placeholder={t("org.sso.metadataXmlExample", "<md:EntityDescriptor …>")}
          value={draft.metadataXml}
          onChange={(e) => onChange({ ...draft, metadataXml: e.target.value })}
          rows={6}
          spellCheck={false}
        />
      )}
    </div>
  );
}

export function SamlAttributes({ draft, onChange }: { draft: SamlDraft; onChange: (d: SamlDraft) => void }) {
  return (
    <div className="flex flex-col gap-16">
      <Select
        label={t("org.sso.nameIdFormat", "Name id format")}
        value={draft.nameIdFormat}
        onValueChange={(v) => onChange({ ...draft, nameIdFormat: asFormat(v) })}
        options={[
          { value: "email", label: t("org.sso.formatEmail", "Email address"), description: t("org.sso.formatEmailHint", "The provider sends the address") },
          {
            value: "persistent",
            label: t("org.sso.formatPersistent", "Persistent id"),
            description: t("org.sso.formatPersistentHint", "Stays when an address changes"),
          },
          {
            value: "unspecified",
            label: t("org.sso.formatUnspecified", "Unspecified"),
            description: t("org.sso.formatUnspecifiedHint", "Whatever the provider sends"),
          },
        ]}
      />
      <Input
        label={t("org.sso.emailAttribute", "Email attribute")}
        description={t("org.sso.emailAttributeHint", "Leave it empty when the name id is the address.")}
        placeholder={t("org.sso.emailAttributeExample", "email")}
        value={draft.emailAttribute}
        onChange={(e) => onChange({ ...draft, emailAttribute: e.target.value })}
        maxLength={200}
      />
      <Input
        label={t("org.sso.nameAttribute", "Name attribute")}
        description={t("org.sso.nameAttributeHint", "Optional; the person's display name.")}
        placeholder={t("org.sso.nameAttributeExample", "displayName")}
        value={draft.nameAttribute}
        onChange={(e) => onChange({ ...draft, nameAttribute: e.target.value })}
        maxLength={200}
      />
      <Input
        label={t("org.sso.groupsAttribute", "Groups attribute")}
        description={t("org.sso.groupsAttributeHint", "Optional; empty reads the group rules' claim name.")}
        placeholder={t("org.sso.groupsAttributeExample", "groups")}
        value={draft.groupsAttribute}
        onChange={(e) => onChange({ ...draft, groupsAttribute: e.target.value })}
        maxLength={200}
      />
    </div>
  );
}

export function IdpInitiatedSwitch({ draft, onChange }: { draft: SamlDraft; onChange: (d: SamlDraft) => void }) {
  return (
    <Switch
      label={t("org.sso.idpInitiatedSwitch", "Allow sign-in from the provider's app launcher")}
      description={t("org.sso.idpInitiatedSwitchHint", "Such answers name no request, so one could sign another browser in; turn on only if needed.")}
      checked={draft.idpInitiated}
      onCheckedChange={(on) => onChange({ ...draft, idpInitiated: on })}
    />
  );
}

export const isSaml = (sso: SsoView | null | undefined): sso is SsoView & { saml: SamlView } => sso?.protocol === "saml" && !!sso.saml;
