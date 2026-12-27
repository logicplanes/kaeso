import { Fragment, useDeferredValue, useMemo, useState, type ReactElement, type ReactNode } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import {
  AlertDialog,
  AppFrame,
  Badge,
  Button,
  Checkbox,
  CheckboxGroup,
  DataTable,
  Dialog,
  DialogScope,
  Empty,
  Input,
  NumberInput,
  Link,
  List,
  Menu,
  ProviderBadge,
  Select,
  Skeleton,
  Tabs,
  Text,
  Toolbar,
  Tooltip,
  VisuallyHidden,
  col,
  icons,
  type ListGroup,
} from "@logicplanes/kaeso-ui";
import { formatDate, formatNumber, formatRelative } from "@logicplanes/kaeso-ui/format";
import { api, data } from "~/api/client";
import type { CredentialView } from "~/api/generated/types";
import { orgCredentialsQuery } from "~/api/queries/credentials";
import { customProvidersQuery } from "~/api/queries/custom-providers";
import { orgProjectsQuery } from "~/api/queries/projects";
import { useApiMutation } from "~/auth/mutation";
import { useOrgRights } from "~/auth/session";
import { useNeedsRight } from "~/auth/needs-right";
import { useOrgPartyName } from "~/features/org/party";
import { docsPage } from "~/format/docs";
import { AccountScopeFields, isAccountId, isGatewayId } from "~/kaeso/account-scope-fields";
import { EndpointField, endpointProblem } from "~/kaeso/endpoint-field";
import { ProviderKeyDialog } from "~/kaeso/provider-key-dialog";
import { RegionField } from "~/kaeso/region-field";
import { keyTitle, useProviders, type Providers } from "~/kaeso/providers";
import { usePageCreateAction } from "~/shell/create-action";
import { OrgHeader } from "~/shell/org-header";
import { CustomProvidersTab } from "./custom-providers";
import { stopped } from "./key-state";
import { toast } from "~/shell/toast";
import { orgUsageQuery } from "~/api/queries/usage";
import { resolvePeriod } from "~/format/presets";
import { UsageCost, costUnknown } from "~/kaeso/media-usage";
import { LastUsed } from "~/kaeso/last-used";
import { useOrgMoney } from "~/kaeso/org-money";
import { usePhone } from "~/shell/use-phone";
import { t } from "~/i18n";
import { tRich } from "~/i18n/rich";
import { Named } from "~/kaeso/named";
import { useEdited } from "~/kaeso/unsaved";

type Row = { id: string; provider: string; key: CredentialView; first: boolean };

export interface ProvidersSearch {
  tab?: "custom";
  /** Opens Add provider key. */
  add?: true;
  /** Opens Replace for this key, such as from a request its provider refused. */
  replace?: string;
}

export const SEARCH_ABOVE = 8;

const searchWords = (key: CredentialView, catalog: Providers) =>
  [catalog.name(key.provider), key.provider, key.name, key.account ?? "", ...key.projects.map((p) => p.name)].map((w) => w.toLocaleLowerCase());

function rowsOf(keys: CredentialView[], catalog: Providers): Row[] {
  const byProvider = new Map<string, CredentialView[]>();
  for (const k of keys) byProvider.set(k.provider, [...(byProvider.get(k.provider) ?? []), k]);
  return [...byProvider.keys()]
    .sort(catalog.byName)
    .flatMap((provider) => (byProvider.get(provider) ?? []).map((key, i) => ({ id: key.id, provider, key, first: i === 0 })));
}

const joined = (names: string[]) => names.join(t("orgHome.listSeparator", ", "));

function namesLine(names: string[]): string {
  if (names.length <= 2) return joined(names);
  return t("orgHome.namesAndMore", "{names} and {count} more", { names: joined(names.slice(0, 2)), count: names.length - 2 });
}

// The gateway keeps an endpoint as `https://` and the host, without a path.
function endpointHost(v: string): string {
  return v.replace(/^https:\/\//, "");
}

function compactAccountId(v: string): string {
  return /^[0-9a-f]{32}$/.test(v) ? `${v.slice(0, 8)}…${v.slice(-4)}` : v;
}

const allNames = (k: CredentialView) => (k.projects.length > 2 ? joined(k.projects.map((p) => p.name)) : undefined);

function assignment(k: CredentialView): string {
  const names = k.projects.map((p) => p.name);
  if (names.length > 0)
    return k.is_default ? t("orgHome.projectsAndUnassigned", "{projects}, and every unassigned project", { projects: namesLine(names) }) : namesLine(names);
  return k.is_default ? t("orgHome.everyUnassignedProject", "Every unassigned project") : t("orgHome.noProject", "No project");
}

/** Every project of a key by name, where its line has room for two and counts the rest. */
function withProjectNames(k: CredentialView, text: ReactElement) {
  const names = allNames(k);
  return names ? <Tooltip content={names}>{text}</Tooltip> : text;
}

type Part = { id: string; label: string | null; value: ReactNode; whole?: string | undefined };

const folded = (label: string) => t("orgHome.foldedLabel", "{label}:", { label });

/** What a key is, in one line: a screen reader hears what each part means, which a sighted reader sees from its words. */
function Parts({ parts }: { parts: readonly Part[] }) {
  return (
    <>
      {parts.map((part, i) => (
        <span key={part.id}>
          {/* Where the line breaks, the dot stays at the end of the first part. */}
          {i > 0 && t("orgHome.partSeparator", " · ").replace(/^ /, "\u00a0")}
          {part.label && <VisuallyHidden>{folded(part.label)} </VisuallyHidden>}
          {part.value}
        </span>
      ))}
    </>
  );
}

/** The parts under a key's name. Cut off, the line says all of itself; what a part shortens it says in any case. */
function PartsLine({ parts }: { parts: readonly Part[] }) {
  const shortened = parts.some((part) => part.whole);
  const line = (
    // Relative, so the hidden labels inside (absolutely placed) are clipped with the line instead of widening the page.
    <Text variant="small" tone="secondary" truncate className="relative focus-ring" {...(shortened ? { tabIndex: 0 } : {})}>
      <Parts parts={parts} />
    </Text>
  );
  if (!shortened) return line;
  // A part that is no text, such as a link, is no part of what the line says.
  const whole = parts.flatMap((part) => {
    const says = part.whole ?? part.value;
    return typeof says === "string" ? [[part.label && folded(part.label), says].filter(Boolean).join(" ")] : [];
  });
  return (
    <Tooltip content={whole.join(t("orgHome.partSeparator", " · "))} shape="multiline">
      {line}
    </Tooltip>
  );
}

const KEY_WIDTH = 236;
const ACCOUNT_KEY_WIDTH = 456;

const signsIn = (k: CredentialView) => k.auth_method === "chatgpt" || k.auth_method === "grok";

const signedAs = (k: CredentialView): string =>
  k.auth_method === "aws_access_key"
    ? t("orgHome.awsAccessKey", "Access key")
    : k.auth_method === "aws_role"
      ? t("orgHome.awsRole", "AWS role")
      : k.auth_method === "azure_service_principal"
        ? t("orgHome.tenant", "Tenant")
        : t("orgHome.serviceAccount", "Service account");

const lastUsed = (k: CredentialView) => (k.last_used_at ? formatRelative(k.last_used_at) : t("common.never", "Never"));

export function OrgProvidersPage({ org, search = {} }: { org: string; search?: ProvidersSearch }) {
  const rights = useOrgRights(org);
  const needs = useNeedsRight(org);
  const navigate = useNavigate();
  const canSeeCustom = rights.has("providers.custom.view");
  const canManageCustom = rights.has("providers.custom.manage");
  const tab = search.tab === "custom" && canSeeCustom ? "custom" : "keys";
  const custom = useQuery({ ...customProvidersQuery(org), enabled: canSeeCustom });
  const [addingCustom, setAddingCustom] = useState(false);
  const canView = rights.has("provider_credentials.view");
  const canAdd = rights.has("provider_credentials.create");
  const canChange = rights.has("provider_credentials.replace");
  const canDelete = rights.has("provider_credentials.delete");
  const credentials = useQuery({ ...orgCredentialsQuery(org), enabled: canView });
  const providers = useProviders(org);
  const partyName = useOrgPartyName(org);
  const [adding, setAdding] = useState(!!search.add && canView && canAdd);
  const closeAdd = () => {
    setAdding(false);
    if (search.add) void navigate({ to: "/orgs/$org/providers", params: { org }, search: {}, replace: true });
  };
  const [chosen, setReplacing] = useState<CredentialView | null>(null);
  const replacing = chosen ?? (canChange && search.replace ? (credentials.data?.find((k) => k.id === search.replace) ?? null) : null);
  const closeReplace = () => {
    setReplacing(null);
    if (search.replace) void navigate({ to: "/orgs/$org/providers", params: { org }, search: {}, replace: true });
  };
  const [renaming, setRenaming] = useState<CredentialView | null>(null);
  const [assigning, setAssigning] = useState<CredentialView | null>(null);
  const [deleting, setDeleting] = useState<CredentialView | null>(null);
  const [deleteOpen, setDeleteOpen] = useState(false);
  const [query, setQuery] = useState("");
  const [hidden, setHidden] = useState<string[]>([]);
  const keys = useMemo(() => credentials.data ?? [], [credentials.data]);
  const searchable = keys.length > SEARCH_ABOVE;
  const accounts = keys.some((k) => !!k.account);
  if (!searchable && query) setQuery("");
  const searched = useDeferredValue(searchable ? query : "");
  const words = useMemo(() => new Map(keys.map((k) => [k.id, searchWords(k, providers)])), [keys, providers]);
  const rows = useMemo(() => {
    const parts = searched.toLocaleLowerCase().split(/\s+/).filter(Boolean);
    const shown = parts.length ? keys.filter((k) => parts.every((part) => (words.get(k.id) ?? []).some((w) => w.includes(part)))) : keys;
    return credentials.data ? rowsOf(shown, providers) : [];
  }, [credentials.data, keys, words, searched, providers]);
  const addLabel = t("orgHome.addProviderKey", "Add provider key");
  const customLabel = t("orgHome.custom.add", "Add custom provider");
  usePageCreateAction(
    tab === "custom"
      ? canManageCustom
        ? { label: customLabel, run: () => setAddingCustom(true) }
        : null
      : canView && canAdd
        ? { label: addLabel, run: () => setAdding(true) }
        : null,
  );
  const tabs = canSeeCustom ? (
    <Tabs
      variant="pill"
      value={tab}
      onValueChange={(v) => void navigate({ to: "/orgs/$org/providers", params: { org }, search: v === "custom" ? { tab: "custom" } : {}, replace: true })}
    >
      <Tabs.List aria-label={t("orgHome.providers", "Providers")}>
        <Tabs.Tab value="keys" {...(credentials.data ? { count: credentials.data.length } : {})}>
          {t("orgHome.providerKeys", "Provider keys")}
        </Tabs.Tab>
        <Tabs.Tab value="custom" {...(custom.data ? { count: custom.data.length } : {})}>
          {t("orgHome.customProviders", "Custom providers")}
        </Tabs.Tab>
      </Tabs.List>
    </Tabs>
  ) : undefined;

  const makeDefault = useApiMutation({
    mutationFn: async (k: CredentialView) =>
      data(await api.POST("/platform/v1/orgs/{org}/credentials/{credential}/default", { params: { path: { org, credential: k.id } } })),
    invalidates: [["orgs", org, "credentials"]],
    onSuccess: (k) => toast(t("orgHome.keyMadeDefault", "{name} is the {provider} default", { name: k.name, provider: providers.name(k.provider) })),
  });
  const setDefault = makeDefault.mutate;
  const testKey = useApiMutation({
    mutationFn: async ({ key: k, quiet = false }: { key: CredentialView; quiet?: boolean }) => ({
      key: k,
      quiet,
      check: data(await api.POST("/platform/v1/orgs/{org}/credentials/{credential}/check", { params: { path: { org, credential: k.id } } })),
    }),
    // What the provider said stands in the key's row.
    invalidates: [["orgs", org, "credentials"]],
    onSuccess: ({ key, quiet, check }) => {
      if (quiet && check.result !== "refused" && check.result !== "unreachable") return;
      const names = { name: key.name, provider: providers.name(key.provider) };
      const description = check.detail ? { description: check.detail } : undefined;
      if (check.result === "ok") {
        toast.success(
          typeof check.models === "number"
            ? t("orgHome.keyWorksModels", "{provider} takes {name} and lists {count, plural, one {# model} other {# models}} for it", {
                ...names,
                count: check.models,
              })
            : t("orgHome.keyWorks", "{provider} takes {name}", names),
        );
      } else if (check.result === "refused") {
        toast.error(t("orgHome.keyRefused", "{provider} refused {name}.", names), description);
      } else if (check.result === "unreachable") {
        toast.warning(t("orgHome.keyUnreached", "{provider} couldn't be reached; try again later", names), description);
      } else {
        toast(t("orgHome.keyUnknown", "Only a model request to {provider} confirms {name}", names));
      }
    },
  });
  const runTest = testKey.mutate;
  // A key with a typo is stored like any other, so the provider is asked at once instead of at the first request.
  const checkSaved = (k: CredentialView) => {
    if (canChange && k.auth_method === "api_key") runTest({ key: k, quiet: true });
  };
  const phone = usePhone();
  const seesCost = canView && rights.has("usage.org.view") && rights.has("costs.org.view");
  const last30 = resolvePeriod({});
  const usage = useQuery({ ...orgUsageQuery(org, last30.from, last30.to, "billed_to"), enabled: seesCost, meta: { quiet: true } });
  const money = useOrgMoney(org);
  const costs = seesCost && !usage.isError;
  const { columns, spent, menu, accountParts, refusalParts } = useMemo(() => {
    const spent = (k: CredentialView) => {
      const row = usage.data?.find((r) => r.key === k.id);
      return row ? <UsageCost row={row} money={money} /> : <Text tone="tertiary">{money.period("0")}</Text>;
    };
    const menu = (k: CredentialView) => {
      const signIn = signsIn(k) ? providers.get(k.provider)?.account : undefined;
      const usage = signIn?.usage_url;
      if (!canChange && !canDelete && !usage) return null;
      return (
        <Menu>
          <Menu.Trigger>
            <Button
              variant="ghost"
              icon={icons.more}
              aria-label={t("orgHome.actionsForKey", "Actions for {title}", { title: keyTitle(k, providers) })}
              size="xs"
            />
          </Menu.Trigger>
          <Menu.Content align="end">
            {canChange && !k.is_default && (
              <Menu.Item icon={icons.home} onClick={() => setDefault(k)}>
                {t("orgHome.makeDefault", "Make default")}
              </Menu.Item>
            )}
            {canChange && (
              <Menu.Item icon={icons.check} onClick={() => runTest({ key: k })}>
                {t("orgHome.testKey", "Test key")}
              </Menu.Item>
            )}
            {canChange && (
              <Menu.Item icon={icons.route} onClick={() => setAssigning(k)}>
                {t("orgHome.assignToProjects", "Assign to projects")}
              </Menu.Item>
            )}
            {canChange &&
              (!signsIn(k) ? (
                <Menu.Item icon={icons.providerKey} onClick={() => setReplacing(k)}>
                  {t("orgHome.replace", "Replace")}
                </Menu.Item>
              ) : (
                <Menu.Item icon={icons.session} onClick={() => setReplacing(k)}>
                  {t("orgHome.signInAgain", "Sign in again")}
                </Menu.Item>
              ))}
            {usage && (
              <Menu.LinkItem icon={icons.usage} href={usage} external>
                {t("orgHome.manageUsage", "Manage usage")}
              </Menu.LinkItem>
            )}
            {canChange && (
              <Menu.Item icon={icons.edit} onClick={() => setRenaming(k)}>
                {k.location || k.account_id || k.endpoint ? t("common.edit", "Edit") : t("common.rename", "Rename")}
              </Menu.Item>
            )}
            {canDelete && (
              <Menu.Item
                icon={icons.delete}
                variant="danger"
                onClick={() => {
                  setDeleting(k);
                  setDeleteOpen(true);
                }}
              >
                {t("common.delete", "Delete")}
              </Menu.Item>
            )}
          </Menu.Content>
        </Menu>
      );
    };

    const addedBy = (k: CredentialView) => t("orgHome.addedBy", "{name}, {date}", { name: partyName(k.created_by), date: formatDate(k.created_at) });

    const spentShort = (k: CredentialView) => {
      const row = usage.data?.find((r) => r.key === k.id);
      return row && costUnknown(row)
        ? t("orgHome.costUnknown", "Cost unknown")
        : t("orgHome.costIn30Days", "{cost} in 30 days", { cost: money.period(row?.converted_cost ?? "0") });
    };

    const unpriced = (k: CredentialView) => {
      const row = usage.data?.find((r) => r.key === k.id);
      return row && row.unpriced > 0 && !costUnknown(row)
        ? { id: "unpriced", label: null, value: t("kaeso.usage.unpricedShort", "+{count} unknown", { count: formatNumber(row.unpriced) }) }
        : null;
    };

    /** For who may replace a refused key: the way there, first so that no width cuts it off, and since when. The hint has the time; a phone, which has no hint, says it here. */
    const refusalParts = (k: CredentialView): Part[] =>
      k.refused_at && canChange
        ? [
            { id: "replace", label: null, value: <Link href={`/orgs/${org}/providers?replace=${k.id}`}>{t("orgHome.replaceIt", "Replace it")}</Link> },
            { id: "refused", label: null, value: t("orgHome.refusedSince", "since {date}", { date: formatDate(k.refused_at, { time: phone }) }) },
          ]
        : [];

    const accountParts = (k: CredentialView): Part[] =>
      [
        signsIn(k) && providers.get(k.provider)?.account?.experimental
          ? { id: "stage", label: t("orgHome.stage", "Stage"), value: t("orgHome.experimental", "Experimental") }
          : null,
        k.account && signsIn(k) ? { id: "account", label: t("orgHome.account", "Account"), value: k.account } : null,
        k.account && !signsIn(k) ? { id: "service-account", label: signedAs(k), value: k.account } : null,
        k.project ? { id: "project", label: t("orgHome.project", "Project"), value: k.project } : null,
        k.location
          ? {
              id: "location",
              label: k.auth_method === "google_service_account" ? t("orgHome.location", "Location") : t("orgHome.region", "Region"),
              value: k.location,
            }
          : null,
        k.endpoint ? { id: "endpoint", label: t("orgHome.endpoint", "Endpoint"), value: endpointHost(k.endpoint) } : null,
        k.account_id ? { id: "account-id", label: t("orgHome.accountId", "Account ID"), value: compactAccountId(k.account_id), whole: k.account_id } : null,
        k.account_id ? { id: "gateway", label: t("orgHome.gateway", "Gateway"), value: k.gateway_id ?? t("orgHome.defaultGateway", "default") } : null,
      ].filter((part) => part !== null);

    const all = [
      col.custom(
        { id: "provider", header: t("common.provider", "Provider"), size: 192, minWidth: 128, priority: 1, grow: true },
        (r: Row) => r,
        (r: Row) => (
          <span className="flex min-w-0 items-center gap-10 sm:gap-12">
            {r.first ? <ProviderBadge provider={r.provider} size="xl" decorative /> : <span aria-hidden className="w-40 shrink-0" />}
            <Text
              weight={r.first ? "medium" : undefined}
              tone={r.first ? "default" : "secondary"}
              className="line-clamp-2 min-w-0 wrap-break-word whitespace-normal"
            >
              {providers.name(r.provider)}
            </Text>
          </span>
        ),
      ),
      col.custom(
        {
          id: "key",
          header: t("orgHome.key", "Key"),
          size: accounts ? ACCOUNT_KEY_WIDTH : KEY_WIDTH,
          minWidth: 128,
          priority: 1,
          grow: true,
        },
        (r: Row) => r,
        (r: Row) => {
          const refusal = refusalParts(r.key);
          const under = [
            ...refusal,
            r.key.is_default && hidden.includes("projects") ? { id: "default", label: null, value: t("orgHome.default", "Default") } : null,
            ...accountParts(r.key),
            hidden.includes("projects")
              ? {
                  id: "projects",
                  label: t("common.projects", "Projects"),
                  value: assignment(r.key),
                  whole: allNames(r.key),
                }
              : null,
            costs && hidden.includes("cost") && usage.data ? { id: "cost", label: null, value: spentShort(r.key) } : null,
            costs && hidden.includes("cost") ? unpriced(r.key) : null,
            hidden.includes("used") ? { id: "used", label: t("common.lastUsed", "Last used"), value: lastUsed(r.key) } : null,
            // Who made the key and when has no room beside why it's refused.
            hidden.includes("added") && refusal.length === 0 ? { id: "added", label: t("orgHome.added", "Added"), value: addedBy(r.key) } : null,
          ].filter((part) => part !== null);
          return (
            <span className="flex min-w-0 flex-col">
              <span className="flex min-w-0 items-center gap-8">
                <Text truncate>{r.key.name}</Text>
                {signsIn(r.key) ? (
                  <Badge className="hidden sm:inline-block">{providers.product(r.provider)}</Badge>
                ) : (
                  <Tooltip content={t("orgHome.masterKeyId", "Encrypted with the master key {id}", { id: r.key.key_id })}>
                    <Text mono variant="small" tone="secondary" className="hidden sm:inline">
                      {`…${r.key.last4}`}
                    </Text>
                  </Tooltip>
                )}
                {r.key.refused_at &&
                  (canChange ? (
                    <Tooltip
                      content={t("orgHome.refusedHint", "{provider} has refused this key since {date}.", {
                        provider: providers.name(r.provider),
                        date: formatDate(r.key.refused_at, { time: true }),
                      })}
                    >
                      <Badge tone="warning">{t("orgHome.refused", "Refused")}</Badge>
                    </Tooltip>
                  ) : (
                    <Badge tone="warning">{t("orgHome.refused", "Refused")}</Badge>
                  ))}
                {r.key.auth_error === "signed_out" && <Badge tone="warning">{t("orgHome.signedOut", "Signed out")}</Badge>}
                {r.key.auth_error === "no_api_access" && (
                  <Badge
                    tone="warning"
                    hint={t("orgHome.noApiAccessHint", "This {product} plan has no API access.", { product: providers.product(r.provider) })}
                  >
                    {t("orgHome.noApiAccess", "No API access")}
                  </Badge>
                )}
              </span>
              {under.length > 0 && <PartsLine parts={under} />}
            </span>
          );
        },
      ),
      col.custom(
        { id: "projects", header: t("common.projects", "Projects"), size: 184, priority: 2 },
        (r: Row) => r.key,
        // The default stands with what it means, every unassigned project, and leaves the key's line to its name.
        (k: CredentialView) => (
          <span className="flex min-w-0 flex-col">
            {withProjectNames(
              k,
              <Text variant="small" tone={k.projects.length > 0 || k.is_default ? "secondary" : "tertiary"} truncate>
                {assignment(k)}
              </Text>,
            )}
            {k.is_default && (
              <Text variant="small" tone="secondary">
                {t("orgHome.default", "Default")}
              </Text>
            )}
          </span>
        ),
      ),
      ...(costs
        ? [
            col.custom(
              { id: "cost", header: t("kaeso.rowUsage.cost", "Cost, 30 d"), size: 112, priority: 2 },
              (r: Row) => r.key,
              (k: CredentialView) => (usage.isPending ? <Skeleton shape="word" className="w-48" /> : spent(k)),
              { align: "end" as const },
            ),
          ]
        : []),
      col.custom(
        { id: "added", header: t("orgHome.added", "Added"), size: 240, priority: 3 },
        (r: Row) => r.key,
        (k: CredentialView) => (
          <Text variant="small" tone="secondary" truncate>
            {addedBy(k)}
          </Text>
        ),
      ),
      col.custom(
        { id: "used", header: t("common.lastUsed", "Last used"), size: 136, priority: 2 },
        (r: Row) => r.key,
        (k: CredentialView) => (
          <Text variant="small" tone={k.last_used_at ? "secondary" : "tertiary"}>
            {lastUsed(k)}
          </Text>
        ),
      ),
      col.custom(
        { id: "actions", header: "", size: 56, priority: 1 },
        (r: Row) => r.key,
        (k: CredentialView) => menu(k),
        { align: "end" },
      ),
    ].map((c) => ({ ...c, enableSorting: false }));
    return { columns: all, spent, menu, accountParts, refusalParts };
  }, [accounts, canChange, canDelete, costs, hidden, money, org, partyName, phone, providers, runTest, setDefault, usage.data, usage.isPending]);

  const groups = rows.reduce<ListGroup[]>((all, { provider, key: k }) => {
    const item = {
      id: k.id,
      textValue: keyTitle(k, providers),
      title: <span className="block wrap-anywhere whitespace-normal">{k.name}</span>,
      subtitle: (
        <span className="block wrap-anywhere whitespace-normal">
          <Parts parts={[...refusalParts(k), ...accountParts(k), { id: "projects", label: t("common.projects", "Projects"), value: assignment(k) }]} />
        </span>
      ),
      meta: costs && (usage.isPending ? <Skeleton shape="word" className="w-48" /> : spent(k)),
      // What needs someone goes before what already happened.
      date: stopped(k) ? (
        <Text variant="small" tone="warning">
          {stopped(k)}
        </Text>
      ) : (
        <LastUsed at={k.last_used_at} />
      ),
      actions: menu(k),
    };
    const last = all.at(-1);
    if (last?.id === provider) last.items.push(item);
    else
      all.push({
        id: provider,
        title: providers.name(provider),
        glyph: <ProviderBadge provider={provider} size="sm" decorative />,
        items: [item],
      });
    return all;
  }, []);
  for (const g of groups) g.count = g.items.length;
  const failed = credentials.isError && keys.length === 0;
  const empty =
    keys.length > 0 ? (
      <Empty
        title={t("orgHome.noProviderKeysMatch", "No provider keys match “{query}”", { query: query.trim() })}
        description={t("orgHome.searchAnotherProvider", "Search by another provider, key or project name.")}
        actions={
          <Button size="sm" onClick={() => setQuery("")}>
            {t("orgHome.clearSearch", "Clear search")}
          </Button>
        }
      />
    ) : (
      <Empty
        title={t("orgHome.noProviderKeys", "No provider keys yet")}
        description={t("orgHome.noProviderKeysHint", "A provider key lets this organization's projects call that provider's models.")}
        actions={
          <>
            {canAdd && (
              <Button size="sm" variant="primary" leadingIcon={icons.add} onClick={() => setAdding(true)}>
                {addLabel}
              </Button>
            )}
            <Link variant="action" href={docsPage("/console/provider-keys")} external>
              {t("orgHome.aboutProviderKeys", "Read about provider keys")}
            </Link>
          </>
        }
      />
    );

  return (
    <>
      <OrgHeader
        org={org}
        page={t("orgHome.providers", "Providers")}
        tabs={tabs}
        actions={
          tab === "custom"
            ? !!custom.data?.length &&
              (canManageCustom ? (
                <Button size="sm" variant="primary" leadingIcon={icons.add} onClick={() => setAddingCustom(true)}>
                  {customLabel}
                </Button>
              ) : null)
            : canView &&
              !(credentials.isSuccess && keys.length === 0) &&
              (canAdd ? (
                <Button size="sm" variant="primary" leadingIcon={icons.add} onClick={() => setAdding(true)}>
                  {addLabel}
                </Button>
              ) : null)
        }
      />
      {tab === "custom" ? (
        <AppFrame.Body padding="list">
          <CustomProvidersTab org={org} adding={addingCustom} onAddingChange={setAddingCustom} />
        </AppFrame.Body>
      ) : (
        <>
          <AppFrame.Body
            padding="list"
            top={
              canView &&
              searchable && (
                <Toolbar>
                  <Toolbar.Search
                    aria-label={t("orgHome.searchProviderKeys", "Search provider keys")}
                    placeholder={t("orgHome.providerKeyOrProject", "Provider, key or project")}
                    value={query}
                    onValueChange={setQuery}
                  />
                </Toolbar>
              )
            }
          >
            {!canView ? (
              <Empty
                icon={icons.provider}
                title={t("orgHome.providersHidden", "You can't see the providers here")}
                description={needs("provider_credentials.view")}
              />
            ) : phone && !failed ? (
              <List
                aria-label={t("orgHome.providerKeys", "Provider keys")}
                groups={groups}
                loading={credentials.isPending}
                headings={{ title: t("orgHome.key", "Key"), phone: costs ? t("kaeso.rowUsage.costPhone", "Cost, 30 days") : undefined }}
                empty={empty}
              />
            ) : (
              <DataTable
                aria-label={t("orgHome.providerKeys", "Provider keys")}
                data={rows}
                columns={columns}
                getRowId={(r) => r.id}
                onHiddenColumnsChange={setHidden}
                density="comfortable"
                loading={credentials.isPending}
                error={failed ? t("orgHome.providerKeysFailed", "The provider keys couldn't load") : undefined}
                onRetry={() => void credentials.refetch()}
                empty={empty}
              />
            )}
          </AppFrame.Body>
        </>
      )}
      {adding && <ProviderKeyDialog org={org} keys={keys} onSaved={checkSaved} onClose={closeAdd} />}
      {replacing && <ProviderKeyDialog org={org} keys={keys} replace={replacing} onSaved={checkSaved} onClose={closeReplace} />}
      {renaming && <RenameKeyDialog org={org} credential={renaming} onClose={() => setRenaming(null)} />}
      {assigning && <AssignKeyDialog org={org} credential={assigning} keys={keys} onClose={() => setAssigning(null)} />}
      {deleting && (
        <DialogScope open={deleteOpen}>
          <DeleteKeyDialog org={org} credential={deleting} keys={keys} open={deleteOpen} onOpenChange={setDeleteOpen} />
        </DialogScope>
      )}
    </>
  );
}

function DeleteKeyDialog({
  org,
  credential,
  keys,
  open,
  onOpenChange,
}: {
  org: string;
  credential: CredentialView;
  keys: CredentialView[];
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const providers = useProviders(org);
  const provider = providers.name(credential.provider);
  const successor = credential.is_default
    ? keys.filter((k) => k.provider === credential.provider && k.id !== credential.id).sort((a, b) => b.created_at.localeCompare(a.created_at))[0]
    : undefined;
  const remove = useApiMutation({
    mutationFn: async () => {
      await api.DELETE("/platform/v1/orgs/{org}/credentials/{credential}", { params: { path: { org, credential: credential.id } } });
    },
    invalidates: [["orgs", org, "credentials"]],
    onSuccess: () => {
      onOpenChange(false);
      toast(t("orgHome.keyDeleted", "{title} deleted", { title: keyTitle(credential, providers) }));
    },
    onError: () => onOpenChange(false),
  });
  return (
    <AlertDialog
      open={open}
      onOpenChange={onOpenChange}
      tone="danger"
      title={t("orgHome.deleteKeyQuestion", "Delete provider key?")}
      description={
        !credential.is_default
          ? credential.projects.length
            ? tRich(
                "orgHome.deleteKeyProjectsSwitch",
                "{count, plural, one {# project uses {title}; without another {provider} key it switches} other {# projects use {title}; without another {provider} key they switch}} to the default.",
                { title: <Named>{keyTitle(credential, providers)}</Named>, provider, count: credential.projects.length },
              )
            : tRich("orgHome.deleteKeyUnused", "No project uses {title}; requests are not affected.", {
                title: <Named>{keyTitle(credential, providers)}</Named>,
              })
          : successor
            ? tRich("orgHome.deleteKeySuccessor", "{title} is the default; {name} takes its place.", {
                title: <Named>{keyTitle(credential, providers)}</Named>,
                name: successor.name,
              })
            : tRich("orgHome.deleteKeyLast", "{title} is the only {provider} key: requests to it fail until there is another.", {
                title: <Named>{keyTitle(credential, providers)}</Named>,
                provider,
              })
      }
      confirmLabel={t("orgHome.deleteKey", "Delete key")}
      loading={remove.isPending}
      onConfirm={() => remove.mutateAsync()}
    />
  );
}

function RenameKeyDialog({ org, credential, onClose }: { org: string; credential: CredentialView; onClose: () => void }) {
  const providers = useProviders(org);
  const [name, setName] = useState(credential.name);
  const [location, setLocation] = useState(credential.location);
  const [accountId, setAccountId] = useState(credential.account_id ?? "");
  const [gatewayId, setGatewayId] = useState(credential.gateway_id ?? "");
  const known = providers.get(credential.provider);
  const regional = credential.auth_method !== "google_service_account" && known?.regions ? { provider: known.name, regions: known.regions } : null;
  const locations = known?.service_account?.locations ?? [];
  const [endpoint, setEndpoint] = useState(credential.endpoint ?? "");
  const unsaved = useEdited([name, location, accountId, gatewayId, endpoint]);
  const endpointRule = credential.endpoint ? providers.get(credential.provider)?.key_endpoint : undefined;
  const scopePage = credential.account_id ? providers.get(credential.provider)?.account_scope?.account_page : undefined;
  const trimmed = name.trim();
  const moved = location !== credential.location;
  const rescoped = !!credential.account_id && (accountId.trim().toLowerCase() !== credential.account_id || gatewayId.trim() !== (credential.gateway_id ?? ""));
  const readdressed = !!credential.endpoint && endpoint.trim() !== credential.endpoint;
  const editing = !!location || !!credential.account_id || !!credential.endpoint;
  const rename = useApiMutation({
    mutationFn: async () =>
      data(
        await api.PATCH("/platform/v1/orgs/{org}/credentials/{credential}", {
          params: { path: { org, credential: credential.id } },
          body: {
            name: trimmed,
            ...(moved ? { location: String(location) } : {}),
            ...(rescoped ? { account_id: accountId.trim().toLowerCase(), gateway_id: gatewayId.trim() } : {}),
            ...(readdressed ? { endpoint: endpoint.trim() } : {}),
          },
        }),
      ),
    invalidates: [["orgs", org, "credentials"]],
    onSuccess: (k) => {
      toast(
        moved
          ? t("orgHome.keyMoved", "{name} now calls {location}", { name: k.name, location: String(k.location) })
          : readdressed
            ? t("orgHome.keyReaddressed", "{name} now calls {endpoint}", { name: k.name, endpoint: endpointHost(String(k.endpoint)) })
            : rescoped
              ? t("orgHome.keyRescoped", "{name} now calls {account} via {gateway}", {
                  name: k.name,
                  gateway: k.gateway_id ?? t("orgHome.defaultGateway", "default"),
                  account: String(k.account_id),
                })
              : t("orgHome.keyRenamed", "Renamed to {name}", { name: k.name }),
      );
      onClose();
    },
  });
  const blocked = !trimmed
    ? t("orgHome.keyNameNeeded", "Give the key a name")
    : endpointRule && endpointProblem(endpoint, endpointRule)
      ? endpointProblem(endpoint, endpointRule)
      : credential.account_id && !isAccountId(accountId)
        ? t("kaeso.providerKey.accountIdBlocked", "Give the 32-character account ID")
        : credential.account_id && gatewayId.trim() && !isGatewayId(gatewayId)
          ? t("kaeso.providerKey.gatewayIdBlocked", "A gateway ID has only letters, digits, hyphens and underscores")
          : trimmed === credential.name && !moved && !rescoped && !readdressed
            ? location
              ? regional
                ? t("orgHome.changeRegionFirst", "Change the name or the region first")
                : t("orgHome.changeFirst", "Change the name or the location first")
              : credential.account_id
                ? t("orgHome.changeScopeFirst", "Change the name, the account or the gateway first")
                : credential.endpoint
                  ? t("orgHome.changeEndpointFirst", "Change the name or the endpoint first")
                  : t("orgHome.changeNameFirst", "Change the name first")
            : undefined;
  return (
    <Dialog
      busy={rename.isPending}
      open
      unsaved={unsaved}
      onOpenChange={(o) => !o && onClose()}
      size="sm"
      title={editing ? t("orgHome.editKey", "Edit provider key") : t("orgHome.renameKey", "Rename provider key")}
      onSubmit={() => !blocked && rename.mutate()}
      footer={
        <>
          <Dialog.Close>
            <Button>{t("common.cancel", "Cancel")}</Button>
          </Dialog.Close>
          <Button
            variant="primary"
            disabled={!!blocked}
            {...(blocked ? { disabledReason: blocked } : {})}
            loading={rename.isPending}
            onClick={() => rename.mutate()}
          >
            {editing ? t("common.save", "Save") : t("common.rename", "Rename")}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-16">
        <Input label={t("common.name", "Name")} value={name} onChange={(e) => setName(e.target.value)} maxLength={100} autoFocus />
        {location && regional && <RegionField provider={regional.provider} regions={regional.regions} region={location} onRegion={setLocation} />}
        {location && !regional && (
          <Select
            fullWidth
            label={t("kaeso.providerKey.location", "Location")}
            description={t("kaeso.providerKey.locationHint", "Where Google runs the requests; global serves the most models.")}
            value={location}
            onValueChange={(v) => setLocation(v as string)}
            options={locations.map((l) => ({ value: l, label: l }))}
          />
        )}
        {endpointRule && <EndpointField rule={endpointRule} value={endpoint} onValue={setEndpoint} />}
        {scopePage && <AccountScopeFields page={scopePage} accountId={accountId} onAccountId={setAccountId} gatewayId={gatewayId} onGatewayId={setGatewayId} />}
      </div>
    </Dialog>
  );
}

function AssignKeyDialog({ org, credential, keys, onClose }: { org: string; credential: CredentialView; keys: CredentialView[]; onClose: () => void }) {
  const projects = useQuery(orgProjectsQuery(org));
  const [chosen, setChosen] = useState<string[]>(credential.projects.map((p) => p.id));
  const [priorities, setPriorities] = useState<Record<string, string>>(() => Object.fromEntries(credential.projects.map((p) => [p.id, String(p.priority)])));
  const [weights, setWeights] = useState<Record<string, string>>(() => Object.fromEntries(credential.projects.map((p) => [p.id, String(p.weight)])));
  const unsaved = useEdited([chosen, priorities, weights]);
  const providers = useProviders(org);
  const label = providers.name(credential.provider);
  const otherKeys = new Map<string, string[]>();
  for (const k of keys) {
    if (k.provider !== credential.provider || k.id === credential.id) continue;
    for (const p of k.projects) otherKeys.set(p.id, [...(otherKeys.get(p.id) ?? []), k.name]);
  }
  const pooled = chosen.filter((id) => otherKeys.has(id));
  const inPools = (given: Record<string, string>) => Object.fromEntries(pooled.map((id) => [id, Number(given[id] ?? "1")]));
  const pools = { priorities: inPools(priorities), weights: inPools(weights) };
  const badPool = [...Object.values(pools.priorities), ...Object.values(pools.weights)].some((n) => !(n >= 1 && n <= 100));
  const options = [
    ...(projects.data ?? []).map((p) => ({ id: p.id, name: p.name })),
    ...credential.projects.filter((p) => !(projects.data ?? []).some((q) => q.id === p.id)),
  ];
  const save = useApiMutation({
    mutationFn: async () =>
      data(
        await api.PUT("/platform/v1/orgs/{org}/credentials/{credential}/projects", {
          params: { path: { org, credential: credential.id } },
          body: { projects: chosen, ...pools },
        }),
      ),
    invalidates: [["orgs", org, "credentials"]],
    onSuccess: (k) => {
      toast(
        k.projects.length === 0
          ? t("orgHome.keyUnassigned", "No project is assigned to {title}", { title: keyTitle(k, providers) })
          : t("orgHome.keyAssigned", "{title} assigned to {count, plural, one {# project} other {# projects}}", {
              title: keyTitle(k, providers),
              count: k.projects.length,
            }),
      );
      onClose();
    },
  });
  return (
    <Dialog
      busy={save.isPending}
      open
      unsaved={unsaved}
      onOpenChange={(o) => !o && onClose()}
      size="sm"
      title={t("orgHome.assignKey", "Assign to projects")}
      description={
        credential.is_default
          ? tRich("orgHome.assignDefaultKeyHint", "These projects keep {title} for {provider} even when another key becomes the default.", {
              provider: label,
              title: <Named>{keyTitle(credential, providers)}</Named>,
            })
          : tRich("orgHome.assignKeyHint", "These projects use {title} for {provider} instead of the default, beside their other keys.", {
              provider: label,
              title: <Named>{keyTitle(credential, providers)}</Named>,
            })
      }
      onSubmit={() => save.mutate()}
      footer={
        <>
          <Dialog.Close>
            <Button>{t("common.cancel", "Cancel")}</Button>
          </Dialog.Close>
          <Button
            variant="primary"
            loading={save.isPending}
            disabled={badPool}
            disabledReason={badPool ? t("orgHome.keyPoolBlocked", "Give each priority and weight from 1 to 100") : undefined}
            onClick={() => save.mutate()}
          >
            {t("orgHome.assign", "Assign")}
          </Button>
        </>
      }
    >
      {projects.isPending ? (
        <Text tone="secondary">{t("orgHome.loadingProjects", "Loading projects…")}</Text>
      ) : (
        <CheckboxGroup aria-label={t("common.projects", "Projects")} value={chosen} onValueChange={setChosen}>
          {options.map((p) => {
            const other = otherKeys.get(p.id);
            return (
              <Checkbox
                key={p.id}
                value={p.id}
                label={p.name}
                {...(other ? { description: t("orgHome.usesKeysNow", "Also uses {names}", { names: other.join(", ") }) } : {})}
              />
            );
          })}
        </CheckboxGroup>
      )}
      {pooled.length > 0 && (
        <div className="mt-16 flex flex-col gap-8">
          <Text tone="secondary">
            {t(
              "orgHome.keyPoolHint",
              "Keys with priority 1 are used first and the next ones when those can't answer; keys of one priority share callers by weight.",
            )}
          </Text>
          {options
            .filter((o) => pooled.includes(o.id))
            .map((o) => (
              <Fragment key={o.id}>
                <NumberInput
                  label={t("orgHome.keyPriority", "Priority in {project}", { project: o.name })}
                  integer
                  min="1"
                  max="100"
                  value={priorities[o.id] ?? "1"}
                  onValueChange={(v) => setPriorities({ ...priorities, [o.id]: v })}
                />
                <NumberInput
                  label={t("orgHome.keyWeight", "Weight in {project}", { project: o.name })}
                  integer
                  min="1"
                  max="100"
                  value={weights[o.id] ?? "1"}
                  onValueChange={(v) => setWeights({ ...weights, [o.id]: v })}
                />
              </Fragment>
            ))}
        </div>
      )}
    </Dialog>
  );
}
