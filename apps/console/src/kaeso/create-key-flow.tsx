import { useMemo, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { useQuery } from "@tanstack/react-query";
import { ModelPicker } from "@logicplanes/kaeso-ui/playground";
import {
  Button,
  Checkbox,
  CheckboxGroup,
  Collapsible,
  DialogScope,
  Field,
  Input,
  Radio,
  RadioGroup,
  SecretReveal,
  Section,
  Select,
  StepDialog,
  Text,
  icons,
  type CodeTab,
  type StepDialogResult,
} from "@logicplanes/kaeso-ui";
import { api, data } from "~/api/client";
import { fieldError } from "~/api/field-error";
import type { CreatedKey_KeyView } from "~/api/generated/types";
import { catalogueQuery } from "~/api/queries/models";
import { projectKeyProvisionsKey } from "~/api/queries/key-provisions";
import { modelAccessQuery, projectMembersQuery, serviceAccountsQuery, type Principal } from "~/api/queries/members";
import { orgQuery } from "~/api/queries/orgs";
import { projectQuery } from "~/api/queries/projects";
import { instanceOrigin, useModelApiOrigin } from "~/auth/addresses";
import { useApiMutation } from "~/auth/mutation";
import { useProjectMember, useSession } from "~/auth/session";
import { catalogueModelOption, keepChosen } from "./model-options";
import { useModelPickerProviders } from "./providers";
import { useEdited, useShownOnce } from "./unsaved";
import { t } from "~/i18n";
import { tRich } from "~/i18n/rich";
import { Named } from "./named";
import { ExpiryPicker, defaultExpiry, expiryRequest, longestLifetime, type Expiry } from "./expiry-picker";
import { useOrgCurrency } from "./org-money";
import { useOrgPrices } from "./org-prices";
import { LimitEditor, limitBody, limitProblem, newLimit, type LimitDraft } from "./limit-editor";
import { scopeModels } from "./limit-scope";
import { useProjectRights } from "~/auth/rights";
import { useNeedsRight } from "~/auth/needs-right";
import { toast } from "~/shell/toast";
import { common } from "~/i18n/common";

type Access = "inference" | "platform" | "both";
type Delivery = "claim" | "direct";

const MEMBER = "user:";

const EXAMPLE_NAME = "checkout-web";

interface CreateKeyProps {
  org: string;
  project: string;
  open: boolean;
  onClose: () => void;
  fixedServiceAccount?: { id: string; name: string } | undefined;
  fixedMember?: { id: string; name: string } | undefined;
}

export function CreateKeyDialog(props: CreateKeyProps) {
  return (
    <DialogScope open={props.open}>
      <CreateKeyFlow {...props} />
    </DialogScope>
  );
}

function CreateKeyFlow({ org, project, open, onClose, fixedServiceAccount, fixedMember }: CreateKeyProps) {
  const session = useSession();
  const rights = useProjectRights(org, project);
  const needs = useNeedsRight(org, project);
  const canForAccounts = rights.has("service_accounts.keys.create");
  const canPlatform = rights.has("keys.platform_access.grant");
  const canOwn = rights.has("keys.own.create");
  const canForMembers = rights.has("keys.all.create");
  const fixed = fixedServiceAccount ?? fixedMember;
  const accounts = useQuery({ ...serviceAccountsQuery(org, project), enabled: canForAccounts && !fixed });
  const members = useQuery({ ...projectMembersQuery(org, project), enabled: canForMembers && !fixed });
  const projectView = useQuery(projectQuery(org, project));
  const orgView = useQuery(orgQuery(org));
  const currency = useOrgCurrency(org);
  const prices = useOrgPrices(org);
  const catalogue = useQuery(catalogueQuery(org, project));

  const [name, setName] = useState("");
  const [owner, setOwner] = useState<string>(fixedServiceAccount ? fixedServiceAccount.id : fixedMember ? MEMBER + fixedMember.id : canOwn ? "me" : "");
  const [delivery, setDelivery] = useState<Delivery>("claim");
  const [picked, setExpiry] = useState<Expiry | null>(null);
  const [date, setDate] = useState<Date | null>(null);
  const [inference, setInference] = useState(true);
  const [platform, setPlatform] = useState(false);
  const [tools, setTools] = useState(false);
  const access: Access | null = inference && platform ? "both" : inference ? "inference" : platform ? "platform" : null;
  const [models, setModels] = useState<string[]>([]);
  const [limits, setLimits] = useState<LimitDraft[]>([]);
  const unsaved = useEdited([name, picked, date, inference, platform, tools, models, limits]);
  const lastLimit = useRef<HTMLElement>(null);
  const [created, setCreated] = useState<{ key: CreatedKey_KeyView; models: string[] } | null>(null);
  const reveal = useKeyReveal(org, project, created, onClose);

  const forMember = owner.startsWith(MEMBER) ? owner.slice(MEMBER.length) : null;
  const principal: Principal =
    owner === "me" || owner === ""
      ? { kind: "user", id: session.user.id }
      : forMember
        ? { kind: "user", id: forMember }
        : { kind: "service_account", id: owner };
  // A person who reaches the project through an organization-wide role has no member models to ask for: every model is theirs.
  const member = useProjectMember(org, project);
  const effective = useQuery({
    ...modelAccessQuery(org, project, principal),
    enabled: rights.has("limits.view") && (principal.kind !== "user" || !!forMember || member === true),
  });
  // A key for another member calls only what both people may, so the issuer's own models narrow the member's.
  const mine = useQuery({
    ...modelAccessQuery(org, project, { kind: "user", id: session.user.id }),
    enabled: !!forMember && rights.has("limits.view") && member === true,
  });
  const allowedModels = useMemo(
    () =>
      (catalogue.data ?? []).filter(
        (m) => (!effective.data || effective.data.effective.includes(m.id)) && (!forMember || !mine.data || mine.data.effective.includes(m.id)),
      ),
    [catalogue.data, effective.data, forMember, mine.data],
  );
  const modelProviders = useModelPickerProviders(
    org,
    useMemo(() => [...new Set(allowedModels.map((m) => m.provider))], [allowedModels]),
  );
  const allowed = new Set(allowedModels.map((m) => m.id));
  const keptModels = models.filter((id) => allowed.has(id));
  // Models were chosen and this owner may call none of them: that is no model, never every one.
  const noneLeft = models.length > 0 && !keptModels.length;
  // A model the key can't call leaves its limits' scopes; the providers they name stay.
  const keptLimits = limits.map((l) => (l.models.every((m) => allowed.has(m)) ? l : { ...l, models: l.models.filter((m) => allowed.has(m)) }));
  const longest = longestLifetime(projectView.data, orgView.data);
  const maxDays = longest ?? null;
  // Until both are read the default could outlive what is allowed; where one can't be read, the gateway decides.
  const reading = longest === undefined && !projectView.isError && !orgView.isError;
  const expiry: Expiry = picked ?? defaultExpiry(maxDays);

  const problems = keptLimits.map((l) => limitProblem(l, currency)).filter(Boolean);
  const ready =
    name.trim().length > 0 &&
    owner !== "" &&
    (!!forMember || access !== null) &&
    !reading &&
    (expiry !== "date" || date !== null) &&
    !noneLeft &&
    problems.length === 0;

  const narrowed =
    keptModels.length || noneLeft || keptLimits.length
      ? [
          keptModels.length
            ? t("kaeso.createKey.someModels", "{count, plural, one {# model} other {# models}}", { count: keptModels.length })
            : noneLeft
              ? t("org.group.noModel", "No model")
              : t("kaeso.limits.allModels", "All models"),
          ...(keptLimits.length ? [t("kaeso.createKey.someLimits", "{count, plural, one {# limit} other {# limits}}", { count: keptLimits.length })] : []),
        ].join(" · ")
      : t("kaeso.createKey.notNarrowed", "All, no limit");

  const create = useApiMutation({
    mutationFn: async () => {
      const narrow = {
        name: name.trim(),
        ...expiryRequest(expiry, date),
        ...(keptModels.length ? { models: keptModels } : {}),
        ...(keptLimits.length ? { limits: keptLimits.map(limitBody) } : {}),
      };
      if (forMember) {
        const request = { params: { path: { org, project, user: forMember } }, body: { ...narrow, access: "inference" as const } };
        if (delivery === "direct") return data(await api.POST("/platform/v1/orgs/{org}/projects/{project}/members/{user}/keys", request));
        return data(await api.POST("/platform/v1/orgs/{org}/projects/{project}/members/{user}/key-provisions", request));
      }
      if (!access) throw new Error("the key needs an API to call");
      const body = { ...narrow, access, ...(tools ? { tools } : {}) };
      if (owner === "me") return data(await api.POST("/platform/v1/orgs/{org}/projects/{project}/keys", { params: { path: { org, project } }, body }));
      return data(
        await api.POST("/platform/v1/orgs/{org}/projects/{project}/service-accounts/{account}/keys", {
          params: { path: { org, project, account: owner } },
          body,
        }),
      );
    },
    invalidates: [["orgs", org, "projects", project, "keys"], ["me", "keys"], projectKeyProvisionsKey(org, project)],
    onSuccess: (k) => {
      if ("secret" in k) return setCreated({ key: k, models: forMember && !keptModels.length ? [...allowed] : keptModels });
      toast.success(t("kaeso.createKey.provisioned", "{name} can claim {key} now", { name: k.user.name, key: k.name }));
      onClose();
    },
  });

  const chooseOwner = (next: string) => {
    setOwner(next);
    if (create.isError) create.reset();
  };

  const ownerOptions = [
    ...(canOwn ? [{ value: "me", label: t("kaeso.createKey.forMe", "Me ({name})", { name: session.user.name }) }] : []),
    ...((canForMembers ? members.data : undefined) ?? [])
      .filter((m) => m.user.id !== session.user.id && m.user.state === "active")
      .map((m) => ({ value: MEMBER + m.user.id, label: t("kaeso.createKey.forMember", "Member {name}", { name: m.user.name }) })),
    ...((canForAccounts ? accounts.data : undefined) ?? [])
      .filter((a) => !a.archived_at)
      .map((a) => ({ value: a.id, label: t("kaeso.createKey.forServiceAccount", "Service account {name}", { name: a.name }) })),
  ];

  const forStep =
    !fixed && ((canForAccounts && accounts.isPending) || (canForMembers && members.isPending) || ownerOptions.length > 1 || !canOwn) ? (
      <Select
        label={t("kaeso.createKey.for", "For")}
        description={
          owner === "me"
            ? t("kaeso.createKey.forMeHint", "Your key acts with your rights in this project.")
            : forMember || owner === ""
              ? t("kaeso.createKey.forMemberHint", "A member's key acts as that member and calls models only.")
              : t("kaeso.createKey.forHint", "A service account's key acts with the service account's rights.")
        }
        options={ownerOptions}
        placeholder={t("kaeso.createKey.choosePrincipal", "Choose who the key is for")}
        value={owner === "" ? null : owner}
        onValueChange={(v) => chooseOwner(v as string)}
        disabled={(canForAccounts && accounts.isPending) || (canForMembers && members.isPending)}
        fullWidth
      />
    ) : null;

  return (
    <>
      <StepDialog
        open={open}
        onOpenChange={(o) => !o && (created ? reveal.done() : onClose())}
        unsaved={unsaved}
        result={reveal.result}
        title={t("kaeso.createKey.title", "Create key")}
        submitLabel={t("kaeso.createKey.title", "Create key")}
        submitting={create.isPending}
        refusedStep={create.error?.param === "name" ? "key" : undefined}
        onSubmit={() => ready && create.mutate()}
        steps={[
          {
            id: "key",
            description: fixedMember
              ? tRich("kaeso.createKey.keyForMember", "For {name}; it acts as them and calls models only.", { name: <Named>{fixedMember.name}</Named> })
              : fixed
                ? tRich("kaeso.createKey.keyFor", "For {name}.", { name: <Named>{fixed.name}</Named> })
                : undefined,
            blockedReason: !name.trim()
              ? t("kaeso.createKey.enterName", "Enter a name")
              : owner === ""
                ? t("kaeso.createKey.choosePrincipal", "Choose who the key is for")
                : !forMember && !access
                  ? tools
                    ? t("kaeso.createKey.chooseModelsOrPlatform", "Choose Models or Platform API")
                    : t("kaeso.createKey.chooseApi", "Choose at least one API")
                  : reading
                    ? t("kaeso.createKey.readingLifetime", "Reading how long a key may live")
                    : expiry === "date" && !date
                      ? t("kaeso.createKey.pickDay", "Pick the day it expires")
                      : noneLeft
                        ? t("kaeso.createKey.noneLeft", "Its owner may call none of the models chosen; choose others, or all models")
                        : (problems[0] ?? undefined),
            content: (
              <div className="flex flex-col gap-16">
                <Input
                  label={t("common.name", "Name")}
                  placeholder={EXAMPLE_NAME}
                  value={name}
                  onChange={(e) => {
                    setName(e.target.value);
                    if (create.isError) create.reset();
                  }}
                  description={t("kaeso.createKey.nameHint", "Shown in request logs and alerts.")}
                  error={fieldError(create.error, "name")}
                  autoFocus
                  maxLength={100}
                />
                {forStep}
                {forMember ? (
                  <Field label={t("kaeso.createKey.delivery", "Who sees the secret")}>
                    <RadioGroup value={delivery} onValueChange={(v) => setDelivery(v === "direct" ? "direct" : "claim")}>
                      <Radio
                        value="claim"
                        label={t("kaeso.createKey.deliveryClaim", "Only the member")}
                        description={t("kaeso.createKey.deliveryClaimHint", "They claim the key within 7 days; you never see its secret.")}
                      />
                      {rights.has("api.request") && (
                        <Radio
                          value="direct"
                          label={t("kaeso.createKey.deliveryDirect", "You, now")}
                          description={t("kaeso.createKey.deliveryDirectHint", "You see a secret that acts as them, once.")}
                        />
                      )}
                    </RadioGroup>
                  </Field>
                ) : (
                  <Field label={t("kaeso.createKey.whatCalls", "It can call")}>
                    <CheckboxGroup
                      aria-label={t("kaeso.createKey.whatCalls", "It can call")}
                      value={[...(inference ? ["models"] : []), ...(tools ? ["tools"] : []), ...(platform ? ["platform"] : [])]}
                      onValueChange={(v) => {
                        setInference(v.includes("models"));
                        setTools(v.includes("tools"));
                        setPlatform(v.includes("platform"));
                      }}
                    >
                      <Checkbox value="models" label={t("kaeso.createKey.inference", "Models")} />
                      {rights.has("tools.view") && (
                        <Checkbox
                          value="tools"
                          label={t("kaeso.createKey.tools", "Tools")}
                          description={t("kaeso.createKey.toolsHint", "Those of the project's MCP portal.")}
                        />
                      )}
                      <Checkbox
                        value="platform"
                        label={t("kaeso.createKey.platform", "Platform API")}
                        description={
                          canPlatform ? t("kaeso.createKey.platformHint", "Manages this project with its owner's rights.") : needs("keys.platform_access.grant")
                        }
                        disabled={!canPlatform}
                      />
                    </CheckboxGroup>
                  </Field>
                )}
                <ExpiryPicker value={expiry} onChange={setExpiry} date={date} onDateChange={setDate} maxDays={maxDays} />
                <Collapsible flush title={t("kaeso.createKey.narrow", "Models and limits")} hint={narrowed}>
                  <div className="flex flex-col gap-16">
                    {forMember && (
                      <Text variant="small" tone="secondary">
                        {t("kaeso.createKey.narrowMemberHint", "Without models it keeps to those both of you may use today.")}
                      </Text>
                    )}
                    <ModelPicker
                      label={t("common.models", "Models")}
                      multiple
                      appearance="default"
                      size="md"
                      fullWidth
                      options={keepChosen(
                        allowedModels.map((m) => catalogueModelOption(m, prices)),
                        keptModels,
                      )}
                      providers={modelProviders}
                      value={keptModels}
                      onValueChange={setModels}
                      allLabel={t("kaeso.limits.allModels", "All models")}
                      noneLabel={noneLeft ? t("org.group.noModel", "No model") : undefined}
                    />
                    {keptLimits.map((l, i) => (
                      <Section
                        key={i}
                        ref={i === keptLimits.length - 1 ? lastLimit : undefined}
                        spacing="none"
                        title={
                          keptLimits.length > 1 ? t("kaeso.createKey.limitNumber", "Limit {number}", { number: i + 1 }) : t("kaeso.createKey.limit", "Limit")
                        }
                        actions={
                          <Button variant="ghost" size="sm" leadingIcon={icons.delete} onClick={() => setLimits(keptLimits.filter((_, j) => j !== i))}>
                            {t("kaeso.limits.removeThis", "Remove this limit")}
                          </Button>
                        }
                      >
                        <LimitEditor
                          org={org}
                          value={l}
                          onChange={(d) => setLimits(keptLimits.map((x, j) => (j === i ? d : x)))}
                          models={scopeModels(allowedModels)}
                        />
                      </Section>
                    ))}
                    <Button
                      size="sm"
                      leadingIcon={icons.add}
                      onClick={() => {
                        flushSync(() => setLimits([...keptLimits, newLimit()]));
                        lastLimit.current?.scrollIntoView({ block: "start" });
                        lastLimit.current?.querySelector<HTMLElement>("[role=combobox]")?.focus({
                          preventScroll: true,
                        });
                      }}
                      className="self-start"
                    >
                      {t("kaeso.limits.add", "Add limit")}
                    </Button>
                  </div>
                </Collapsible>
              </div>
            ),
          },
        ]}
      />
      {reveal.confirm}
    </>
  );
}

// A key without inference can't call the model API, only the Platform API, which stays at the install's own address.
function platformSnippets(org: string, project: string, secret: string): CodeTab[] {
  const url = `${instanceOrigin()}/platform/v1/orgs/${org}/projects/${project}`;
  return [{ label: "curl", lang: "bash", code: `curl ${url} \\\n  -H "Authorization: Bearer ${secret}"` }];
}

export function useKeyReveal(
  org: string,
  project: string,
  created: { key: CreatedKey_KeyView; models: string[] } | null,
  onDone: () => void,
  heading?: { title: string; description: string },
) {
  const once = useShownOnce(!!created, onDone, {
    title: t("kaeso.createKey.copied", "Did you copy the key?"),
    description: t("kaeso.createKey.copiedHint", "It can't be shown again; without it, you'll need a new key."),
  });
  const modelApi = useModelApiOrigin();
  const catalogue = useQuery(catalogueQuery(org, project));
  const models = created?.models ?? [];
  const model = catalogue.data?.find((m) => !models.length || models.includes(m.id))?.model_id;
  const result: StepDialogResult | undefined = created
    ? {
        size: "lg",
        title: heading?.title ?? t("kaeso.createKey.created", "Key created"),
        description: heading?.description ?? t("kaeso.createKey.createdHint", "Kaeso keeps only a hash of it, so nobody can look it up later."),
        footer: <Button onClick={once.done}>{common.done()}</Button>,
        content: (
          <SecretReveal
            secret={created.key.secret}
            name={created.key.name}
            baseUrl={modelApi}
            {...(model ? { model } : {})}
            {...(created.key.access === "platform" ? { snippets: platformSnippets(org, project, created.key.secret) } : {})}
            onCopied={once.onCopied}
          />
        ),
      }
    : undefined;
  return {
    result,
    done: once.done,
    confirm: once.confirm,
  };
}
