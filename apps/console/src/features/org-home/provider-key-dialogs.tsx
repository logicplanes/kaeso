import { Fragment, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { AlertDialog, Checkbox, CheckboxGroup, Dialog, Input, NumberInput, Select, Text } from "@logicplanes/kaeso-ui";
import { api, data } from "~/api/client";
import type { CredentialView } from "~/api/generated/types";
import { orgProjectsQuery } from "~/api/queries/projects";
import { useApiMutation } from "~/auth/mutation";
import { t } from "~/i18n";
import { tRich } from "~/i18n/rich";
import { AccountScopeFields, isAccountId, isGatewayId } from "~/kaeso/account-scope-fields";
import { EndpointField, endpointProblem } from "~/kaeso/endpoint-field";
import { Named } from "~/kaeso/named";
import { keyTitle, useProviders } from "~/kaeso/providers";
import { RegionField } from "~/kaeso/region-field";
import { useEdited } from "~/kaeso/unsaved";
import { toast } from "~/shell/toast";
import { endpointHost } from "./provider-key-facts";

export function DeleteKeyDialog({
  org,
  credential,
  keys,
  open,
  onOpenChange,
  onDeleted,
}: {
  org: string;
  credential: CredentialView;
  keys: CredentialView[];
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onDeleted: () => void;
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
      onDeleted();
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

export function RenameKeyDialog({ org, credential, onClose }: { org: string; credential: CredentialView; onClose: () => void }) {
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
      onSubmit={() => rename.mutate()}
      submitLabel={editing ? t("common.save", "Save") : t("common.rename", "Rename")}
      blockedReason={blocked}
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

export function AssignKeyDialog({ org, credential, keys, onClose }: { org: string; credential: CredentialView; keys: CredentialView[]; onClose: () => void }) {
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
      submitLabel={t("orgHome.assign", "Assign")}
      blockedReason={badPool ? t("orgHome.keyPoolBlocked", "Give each priority and weight from 1 to 100") : null}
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
