import { useState } from "react";
import { Banner, Button, KeyValue, Section, Text } from "@logicplanes/kaeso-ui";
import { formatDate } from "@logicplanes/kaeso-ui/format";
import type { CredentialView } from "~/api/generated/types";
import type { Money } from "~/format/currency";
import { t } from "~/i18n";
import { ProjectPicture } from "~/kaeso/project-picture";
import type { Providers } from "~/kaeso/providers";
import { stopped } from "./key-state";
import { endpointHost, signsIn, type Usage } from "./provider-key-facts";
import { KeyCost, repairIcon, repairWord } from "./provider-key-list";

const FIRST = 5;

const signedAs = (k: CredentialView): string =>
  k.auth_method === "aws_access_key"
    ? t("orgHome.awsAccessKey", "Access key")
    : k.auth_method === "aws_role"
      ? t("orgHome.awsRole", "AWS role")
      : k.auth_method === "azure_service_principal"
        ? t("orgHome.tenant", "Tenant")
        : t("orgHome.serviceAccount", "Service account");

function whatHappened(k: CredentialView, provider: string, product: string): { title: string; text: string } {
  if (k.auth_error === "signed_out" && !signsIn(k))
    return {
      title: t("orgHome.refusesTitle", "{provider} refuses this key", { provider }),
      text: t("orgHome.replaceHint", "Requests with it fail until it is replaced."),
    };
  if (k.auth_error === "signed_out")
    return {
      title: t("orgHome.signedOutTitle", "{provider} ended this sign-in", { provider }),
      text: t("orgHome.signedOutHint", "Requests with it fail until its owner signs in again."),
    };
  if (k.auth_error)
    return { title: t("orgHome.noApiAccess", "No API access"), text: t("orgHome.noApiAccessHint", "This {product} plan has no API access.", { product }) };
  return {
    title: t("orgHome.refusesTitle", "{provider} refuses this key", { provider }),
    text: t("orgHome.refusesHint", "Since {date}. Requests with it fail until it is replaced.", { date: formatDate(String(k.refused_at), { time: true }) }),
  };
}

export interface ProviderKeyBodyProps {
  org: string;
  credential: CredentialView;
  others: readonly CredentialView[];
  providers: Providers;
  usage: Usage | null | undefined;
  money: Money;
  addedBy: string;
  onRepair: (() => void) | undefined;
  onTest: (() => void) | undefined;
  testing: boolean;
  onAssign: (() => void) | undefined;
  whoRepairs: string;
  onClose: () => void;
}

export function ProviderKeyBody({
  org,
  credential: k,
  others,
  providers,
  usage,
  money,
  addedBy,
  onRepair,
  onTest,
  testing,
  onAssign,
  whoRepairs,
}: ProviderKeyBodyProps) {
  const provider = providers.name(k.provider);
  const account = signsIn(k) ? providers.get(k.provider)?.account : undefined;
  const why = stopped(k) && whatHappened(k, provider, providers.product(k.provider));
  const test = onTest && (
    <Button size="sm" loading={testing} onClick={onTest}>
      {why ? t("orgHome.testAgain", "Test again") : signsIn(k) ? t("orgHome.test", "Test") : t("orgHome.testKey", "Test key")}
    </Button>
  );
  return (
    <div className="flex flex-col gap-32">
      {why ? (
        <Banner
          tone="warning"
          title={why.title}
          actions={
            onRepair && (
              <>
                <Button size="sm" variant="primary" leadingIcon={repairIcon(k)} onClick={onRepair}>
                  {repairWord(k)}
                </Button>
                {test}
              </>
            )
          }
        >
          {why.text}
          {!onRepair && <span className="mt-4 block">{whoRepairs}</span>}
        </Banner>
      ) : (
        (onRepair || account?.usage_url) && (
          <div className="flex flex-wrap gap-8">
            {test}
            {onRepair && (
              <Button size="sm" onClick={onRepair}>
                {repairWord(k)}
              </Button>
            )}
            {account?.usage_url && (
              <Button size="sm" href={account.usage_url} target="_blank" rel="noopener noreferrer">
                {t("orgHome.manageUsage", "Manage usage")}
              </Button>
            )}
          </div>
        )
      )}
      <Section
        title={t("orgHome.whoUses", "Who uses it")}
        spacing="none"
        actions={
          onAssign && (
            <Button size="sm" onClick={onAssign}>
              {t("orgHome.change", "Change")}
            </Button>
          )
        }
      >
        <WhoUses org={org} credential={k} others={others} provider={provider} />
      </Section>
      <Section title={t("orgHome.use", "Use")} spacing="none">
        <KeyValue
          items={[
            ...(usage ? [{ label: t("orgHome.cost30Days", "Cost, 30 days"), value: <KeyCost keys={[k]} usage={usage} money={money} /> }] : []),
            { label: t("common.lastUsed", "Last used"), value: k.last_used_at ? formatDate(k.last_used_at, { time: true }) : t("common.never", "Never") },
          ]}
        />
      </Section>
      <Section title={signsIn(k) ? t("orgHome.aboutPlan", "About the plan") : t("orgHome.aboutKey", "About the key")} spacing="none">
        <KeyValue
          items={[
            ...(account?.experimental ? [{ label: t("orgHome.stage", "Stage"), value: t("orgHome.experimental", "Experimental") }] : []),
            ...(k.account ? [{ label: signsIn(k) ? t("orgHome.account", "Account") : signedAs(k), value: k.account }] : []),
            ...(k.project ? [{ label: t("orgHome.project", "Project"), value: k.project }] : []),
            ...(k.location
              ? [
                  {
                    label: k.auth_method === "google_service_account" ? t("orgHome.location", "Location") : t("orgHome.region", "Region"),
                    value: k.location,
                  },
                ]
              : []),
            ...(k.endpoint ? [{ label: t("orgHome.endpoint", "Endpoint"), value: endpointHost(k.endpoint) }] : []),
            ...(k.account_id
              ? [
                  { label: t("orgHome.accountId", "Account ID"), value: k.account_id, copy: k.account_id },
                  { label: t("orgHome.gateway", "Gateway"), value: k.gateway_id ?? t("orgHome.defaultGateway", "default") },
                ]
              : []),
            { label: t("orgHome.added", "Added"), value: addedBy },
            ...(k.updated_at === k.created_at ? [] : [{ label: t("orgHome.changed", "Last changed"), value: formatDate(k.updated_at) }]),
            { label: t("orgHome.encryptedWith", "Encrypted with"), value: t("orgHome.masterKey", "Master key {id}", { id: k.key_id }) },
          ]}
        />
      </Section>
    </div>
  );
}

function WhoUses({ org, credential: k, others, provider }: { org: string; credential: CredentialView; others: readonly CredentialView[]; provider: string }) {
  const [all, setAll] = useState(false);
  const pooled = new Set(others.flatMap((o) => o.projects.map((p) => p.id)));
  const shown = all || k.projects.length <= FIRST + 1 ? k.projects : k.projects.slice(0, FIRST);
  const more = k.projects.length - shown.length;
  return (
    <div className="flex flex-col gap-12">
      {k.projects.length > 0 && (
        <ul className="flex flex-col gap-8">
          {shown.map((p) => (
            <li key={p.id} className="flex min-w-0 items-center gap-10">
              <ProjectPicture org={org} project={p} />
              <Text truncate>{p.name}</Text>
              {pooled.has(p.id) && (
                <Text variant="small" tone="secondary" className="ms-auto shrink-0">
                  {t("orgHome.poolPlace", "Priority {priority}, weight {weight}", { priority: p.priority, weight: p.weight })}
                </Text>
              )}
            </li>
          ))}
        </ul>
      )}
      {more > 0 && (
        <div>
          <Button size="sm" onClick={() => setAll(true)}>
            {t("orgHome.showMore", "Show {count} more", { count: more })}
          </Button>
        </div>
      )}
      <Text tone={k.projects.length ? "secondary" : "default"}>
        {k.is_default
          ? k.projects.length
            ? t("orgHome.alsoEveryOther", "And every project without its own {provider} key.", { provider })
            : t("orgHome.everyOther", "Every project without its own {provider} key.", { provider })
          : k.projects.length === 0
            ? t("orgHome.nobodyUses", "No project uses it.")
            : others.some((o) => o.is_default)
              ? t("orgHome.othersDefault", "Projects without their own {provider} key use the default key.", { provider })
              : t("orgHome.noDefault", "Projects without their own {provider} key can't call {provider}.", { provider })}
      </Text>
    </div>
  );
}
