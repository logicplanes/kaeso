import { useCallback, useMemo, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import {
  Badge,
  Banner,
  Button,
  Combobox,
  DataTable,
  DialogScope,
  Empty,
  Icon,
  Input,
  List,
  ModelLabel,
  ProviderPicker,
  StepDialog,
  Text,
  Tooltip,
  col,
  icons,
  type DialogStep,
  type RowSelectionState,
} from "@logicplanes/kaeso-ui";
import { formatNumber } from "@logicplanes/kaeso-ui/format";
import { toast } from "~/shell/toast";
import { api, data } from "~/api/client";
import { toastApiError } from "~/api/toast-error";
import type { BatchResult, Fields, Preview, SearchHit } from "~/api/generated/types";
import { currentModelsQuery, modelPreviewQuery, modelSearchQuery } from "~/api/queries/models";
import { projectCatalogue } from "~/api/queries/invalidation";
import { offeredModelsQuery } from "~/api/queries/custom-providers";
import { useApiMutation } from "~/auth/mutation";
import { routedDialect, useOrgProviderKeys, useProviderOptions, useProviders } from "~/kaeso/providers";
import { orgPath } from "~/shell/pages";
import { recall, remember } from "~/shell/session-memory";
import { monthLabel } from "~/format/period";
import { ModelForm, allFields, changedFields, draftFrom, draftProblem, startDraft, type FieldDraft } from "./model-form";
import { exchangeRatesQuery } from "~/api/queries/exchange-rates";
import { OfferedLines } from "./lines";
import { contextLabel, priceLabel } from "./model-fields";
import { useOrgPrices } from "~/kaeso/org-prices";
import type { Prices } from "~/format/prices";
import { locale, t } from "~/i18n";
import { useAskIf } from "~/kaeso/unsaved";
import { CodeText } from "~/kaeso/code-text";
import { tRich } from "~/i18n/rich";
import { common } from "~/i18n/common";
import { useDebounced } from "~/shell/use-debounced";

type View = "search" | "review" | "custom" | "all" | "lines";

/** A step, with the button that ends the dialog from it. */
interface ModelStep extends DialogStep {
  id: View;
  submitLabel?: string;
  onSubmit?: () => void;
}

/** The ticked models of each provider. */
type Ticks = Record<string, string[]>;

const without = (ticks: Ticks, provider: string, gone: readonly string[]): Ticks => {
  const { [provider]: own = [], ...others } = ticks;
  const left = own.filter((id) => !gone.includes(id));
  return left.length ? { ...others, [provider]: left } : others;
};

/** What one press adds, a provider at a time: what is done stays done when a later one is refused, or after signing in again. */
interface Adding {
  left: { provider: string; what: { all_current: true } | { model_ids: string[] } }[];
  ticks: Ticks;
  added: number;
  skipped: number;
}

const LAST_PROVIDER = ["add-models", "provider"];
const MANY_MODELS = 50;

/** What Kaeso found for a listed model: which values its provider's list gave, and the prices there it can't count. */
interface Found {
  names: readonly string[];
  leftOut: readonly string[];
  /** The values as they came, in US dollars, and the draft made of them. */
  base: Fields;
  start: FieldDraft;
}

interface AddModelsProps {
  org: string;
  project: string;
  open: boolean;
  onClose: () => void;
}

export function AddModelsDialog(props: AddModelsProps) {
  return (
    <DialogScope open={props.open}>
      <AddModels {...props} />
    </DialogScope>
  );
}

function AddModels({ org, project, open, onClose: close }: AddModelsProps) {
  const queryClient = useQueryClient();
  const [view, setView] = useState<View>("search");
  const catalog = useProviders(org);
  const [chosen, setProvider] = useState(() => recall<string>(LAST_PROVIDER));
  const orgKeys = useOrgProviderKeys(org);
  const connected = catalog.list.find((p) => orgKeys.keys.some((k) => k.provider === p.id))?.id;
  const provider = (chosen && catalog.get(chosen) ? chosen : (connected ?? catalog.list[0]?.id)) ?? "";
  const providers = useProviderOptions(org);
  const dialects = catalog.dialects(provider);
  const ownProvider = !!catalog.get(provider)?.custom;
  const takesKey = catalog.get(provider)?.takes_key !== false;
  const noKey = orgKeys.known && takesKey && !orgKeys.keys.some((k) => k.provider === provider);
  const [q, setQ] = useState("");
  const [deprecated, setDeprecated] = useState(false);
  const [ticks, setTicks] = useState<Ticks>({});
  const [review, setReview] = useState<{ preview: Preview; draft: FieldDraft; start: FieldDraft } | null>(null);
  const [custom, setCustom] = useState<{
    modelId: string;
    preview: Preview | null;
    checked: boolean;
    draft: FieldDraft;
    start?: FieldDraft;
    found?: Found | undefined;
  }>(emptyCustom());
  const prices = useOrgPrices(org);
  const rates = useQuery(exchangeRatesQuery);
  const code = prices.money.code;
  const start = useCallback((f: Fields) => startDraft(f, code, rates.data), [code, rates.data]);
  const search = useDebounced(q.trim(), 250);
  const hits = useQuery({
    ...modelSearchQuery(org, project, { q: search, provider, include_deprecated: deprecated }),
    enabled: open && !!provider && !ownProvider,
  });
  const current = useQuery({ ...currentModelsQuery(org, project, provider), enabled: open && !!provider && !ownProvider });
  const offered = useQuery({ ...offeredModelsQuery(org, project, provider), enabled: open && ownProvider });
  const offeredIds = (offered.data ?? []).filter((m) => !m.catalogue_model_id).map((m) => m.model_id);
  const detectedFor = (modelId: string) => {
    const m = offered.data?.find((o) => o.model_id === modelId);
    return m && Object.keys(m.detected).length ? m : undefined;
  };
  const addable = current.data?.not_in_catalogue ?? 0;

  const invalidates = projectCatalogue(org, project);

  // With models still ticked the list comes back, so they can be added next.
  const goOn = (left: Ticks) => {
    if (!Object.keys(left).length) return close();
    setTicks(left);
    setCustom(emptyCustom());
    setReview(null);
    setView("search");
  };
  const batch = useApiMutation({
    mutationFn: async (adding: Adding) => {
      for (let next = adding.left[0]; next; next = adding.left[0]) {
        const body = { provider: next.provider, ...next.what };
        const r: BatchResult = data(await api.POST("/platform/v1/orgs/{org}/projects/{project}/models/batch", { params: { path: { org, project } }, body }));
        adding.left.shift();
        adding.added += r.added.length;
        adding.skipped += r.skipped.length;
        const asked = "model_ids" in next.what ? next.what.model_ids : [];
        adding.ticks = without(adding.ticks, next.provider, [...asked, ...r.added.map((m) => m.model_id), ...r.skipped]);
        setTicks(adding.ticks);
      }
    },
    invalidates,
    onSuccess: (_done, adding) => {
      sayAdded(adding);
      goOn(adding.ticks);
    },
    onSettled: (_done, error, adding) => {
      if (!error || !adding.added) return;
      sayAdded(adding);
      for (const queryKey of invalidates) void queryClient.invalidateQueries({ queryKey });
    },
  });
  const addOne = useApiMutation({
    mutationFn: async (body: { model_id: string; custom: boolean; overrides: Partial<Fields> }) =>
      data(
        await api.POST("/platform/v1/orgs/{org}/projects/{project}/models", {
          params: { path: { org, project } },
          body: { provider, model_id: body.model_id, custom: body.custom, overrides: body.overrides },
        }),
      ),
    invalidates,
    onSuccess: (m) => {
      toast(t("models.added", "Added {model}", { model: m.model_id }));
      goOn(without(ticks, provider, [m.model_id]));
    },
  });

  const startReview = useCallback(
    async (modelId: string) => {
      try {
        const preview = await queryClient.fetchQuery(modelPreviewQuery(org, project, provider, modelId));
        if (!preview) return toast.error(t("models.noLongerInKpmr", "KPMR doesn't list {model} any more.", { model: modelId }));
        const first = start(previewFields(preview));
        setReview({ preview, draft: first, start: first });
        setView("review");
      } catch (e) {
        toastApiError(e);
      }
    },
    [queryClient, org, project, provider, start],
  );
  const providerName = catalog.name;
  const columns = useMemo(() => hitColumns(providerName, prices, (id) => void startReview(id)), [providerName, prices, startReview]);

  const ownDraft = (modelId: string) => {
    const m = detectedFor(modelId);
    const format = dialects.find((d) => d === m?.detected.egress_dialect) ?? dialects[0] ?? "";
    const draft = { ...start(m?.detected ?? {}), egress_dialect: format };
    return { draft, found: m && { names: m.from_listing ?? [], leftOut: m.prices_left_out ?? [], base: m.detected, start: draft } };
  };
  const typeOwn = (modelId: string) => {
    setCustom({ modelId, preview: null, checked: !!modelId, ...ownDraft(modelId) });
    setView("custom");
  };

  const checkCustom = async () => {
    const modelId = custom.modelId.trim();
    if (!modelId || custom.checked) return;
    const preview = await queryClient.fetchQuery(modelPreviewQuery(org, project, provider, modelId)).catch(() => null);
    const routed = routedDialect(catalog.get(provider), modelId);
    // Values KPMR filled in for one id aren't those of the next.
    const own = custom.preview ? start({}) : custom.draft;
    const draft = preview ? start(previewFields(preview)) : routed ? { ...own, egress_dialect: routed } : own;
    setCustom({ modelId, preview, checked: true, draft, ...(preview ? { start: draft } : {}) });
  };

  const ids = ticks[provider] ?? [];
  const elsewhere = Object.entries(ticks).filter(([p]) => p !== provider);
  const ticked = Object.values(ticks).flat().length;
  const only = ticked === 1 ? ids[0] : undefined;
  const name = catalog.name(provider);
  const list = hits.data?.data ?? [];
  const total = hits.data?.total ?? 0;

  const tick = (own: string[]) => setTicks(own.length ? { ...ticks, [provider]: own } : without(ticks, provider, ids));
  const toggle = (id: string) => tick(ids.includes(id) ? ids.filter((x) => x !== id) : [...ids, id]);
  const addTicked = () => {
    if (ticked) batch.mutate({ left: Object.entries(ticks).map(([p, model_ids]) => ({ provider: p, what: { model_ids } })), ticks, added: 0, skipped: 0 });
  };
  const addTickedLabel = t("models.addCount", "{count, plural, =0 {Add models} one {Add # model} other {Add # models}}", { count: ticked });
  const tickedElsewhere = elsewhere.length > 0 && (
    <Text variant="small" tone="secondary">
      {t("models.tickedElsewhere", "Also ticked: {list}", {
        list: elsewhere
          .map(([p, own]) => t("models.tickedOf", "{count} from {provider}", { count: formatNumber(own.length), provider: catalog.name(p) }))
          .join(t("models.listSeparator", ", ")),
      })}
    </Text>
  );
  const reviewProblem = review ? draftProblem(review.draft, false) : null;
  const addReviewed = () => {
    if (review && !reviewProblem)
      addOne.mutate({
        model_id: review.preview.model_id,
        custom: false,
        overrides: changedFields(review.draft, previewFields(review.preview), dialects, review.start),
      });
  };
  const isCustom = custom.checked && !custom.preview;
  const customProblem = custom.checked ? draftProblem(custom.draft, isCustom) : null;
  const enterId = t("models.enterIdFirst", "Enter the model id first.");
  const addCustom = () => {
    const modelId = custom.modelId.trim();
    if (!custom.checked) return void checkCustom();
    if (!modelId || customProblem) return;
    addOne.mutate({
      model_id: modelId,
      custom: isCustom,
      overrides: custom.preview
        ? changedFields(custom.draft, previewFields(custom.preview), dialects, custom.start)
        : allFields(custom.draft, dialects, custom.found?.base, custom.found?.start),
    });
  };
  const addAll = () => batch.mutate({ left: [{ provider, what: { all_current: true } }], ticks, added: 0, skipped: 0 });

  const picker = (
    <ProviderPicker
      appearance="select"
      size="sm"
      aria-label={common.provider()}
      providers={providers}
      value={provider}
      onValueChange={(p) => {
        if (!p) return;
        remember(LAST_PROVIDER, p);
        setProvider(p);
        setCustom(emptyCustom());
      }}
    />
  );
  const searchInput = (
    <div className="min-w-0 flex-1 basis-120">
      <Input
        type="search"
        size="sm"
        aria-label={t("models.search", "Search models")}
        placeholder={common.search()}
        value={q}
        onChange={(e) => setQ(e.target.value)}
        data-autofocus
      />
    </div>
  );
  const keyBanner = noKey && (
    <Banner
      tone="warning"
      actions={
        <Button size="sm" href={`${orgPath(org)}/providers`}>
          {t("models.openProviders", "Open providers")}
        </Button>
      }
    >
      {t("models.noProviderKey", "Requests to these models fail until someone adds a key for {provider} on the Providers page.", { provider: name })}
    </Banner>
  );
  const typeLabel = t("models.typeModelId", "Type a model id");
  const wanted = q.trim().toLowerCase();
  const shownOffered = offeredIds.filter((id) => id.toLowerCase().includes(wanted));
  const ownStep: ModelStep = {
    id: "search",
    description: t("models.addOwnHint", "{provider} is this organization's own provider; pick a model it lists or type its id.", { provider: name }),
    toolbar: (
      <div className="flex w-full flex-wrap items-center gap-8 sm:flex-nowrap">
        {picker}
        {searchInput}
      </div>
    ),
    content: (
      <div className="flex flex-col gap-16">
        {keyBanner}
        <div className="flex min-h-0 flex-col">
          {offered.isPending ? (
            <List aria-label={t("models.ownListed", "Models {provider} lists", { provider: name })} density="compact" items={[]} loading />
          ) : offered.isError ? (
            <Empty
              title={t("models.ownNoListing", "{provider} didn't list its models", { provider: name })}
              description={offered.error.message}
              actions={<Button onClick={() => typeOwn("")}>{typeLabel}</Button>}
            />
          ) : shownOffered.length === 0 ? (
            <Empty
              title={t("models.noneFound", "No models found")}
              description={
                wanted
                  ? t("models.ownNoneMatch", "{provider} lists no model with that name; type its id instead.", { provider: name })
                  : t("models.ownAllAdded", "Every model {provider} lists is in the catalogue already.", { provider: name })
              }
            />
          ) : (
            <List
              aria-label={t("models.ownListed", "Models {provider} lists", { provider: name })}
              density="compact"
              onOpen={(item) => typeOwn(item.id)}
              items={shownOffered.map((id) => ({
                id,
                textValue: id,
                title: <ModelLabel provider={provider} providerName={name} model={id} mark={false} />,
              }))}
            />
          )}
        </div>
        {tickedElsewhere}
        <Text variant="small" tone="secondary">
          {t("models.ownValuesHint", "Kaeso fills in the limits, capabilities and prices it can find for {provider}'s models; you check them next.", {
            provider: name,
          })}
        </Text>
      </div>
    ),
    ...(ticked ? { actions: <Button onClick={addTicked}>{addTickedLabel}</Button> } : {}),
    submitLabel: typeLabel,
    onSubmit: () => typeOwn(""),
  };

  const kpmrStep: ModelStep = {
    id: "search",
    description: t("models.addHint", "Search KPMR; prices, limits and capabilities come along, and you can override them."),
    toolbar: (
      <div className="flex w-full flex-wrap items-center gap-8 sm:flex-nowrap">
        {picker}
        {searchInput}
        <Button variant="selector" size="sm" pressed={deprecated} onPressedChange={setDeprecated}>
          {t("models.includeDeprecated", "Include deprecated")}
        </Button>
      </div>
    ),
    content: (
      <div className="flex flex-col gap-16">
        {keyBanner}
        <div className="flex min-h-0 flex-col">
          {list.length === 0 && !(hits.isPending && provider) ? (
            <Empty
              title={t("models.noneFound", "No models found")}
              description={
                search
                  ? t("models.noneFoundHint", "Try another name, or include deprecated models.")
                  : t("models.noneListed", "KPMR lists no {provider} models.", { provider: name })
              }
            />
          ) : (
            <DataTable
              aria-label={t("models.inKpmr", "Models in KPMR")}
              data={list}
              columns={columns}
              getRowId={(h) => h.model_id}
              loading={hits.isPending && !!provider}
              density="comfortable"
              selectable
              canSelectRow={(h) => !h.catalogue_model_id}
              selection={Object.fromEntries(ids.map((id) => [id, true]))}
              onSelectionChange={(next: RowSelectionState) => tick(Object.keys(next).filter((id) => next[id]))}
              onRowClick={(h) => !h.catalogue_model_id && toggle(h.model_id)}
            />
          )}
        </div>
        {tickedElsewhere}
        {hits.data?.has_more && (
          <Text variant="small" tone="secondary">
            {t("models.showingSome", "Showing {shown} of {total} {provider} models; search to narrow them down.", {
              shown: formatNumber(list.length),
              total: formatNumber(total),
              provider: name,
            })}
          </Text>
        )}
        {hits.isSuccess && (
          <Text variant="small" tone="secondary">
            {tRich("models.wantAll", "Want them all? {all}", {
              all: (
                <Button variant="link" onClick={() => setView("all")}>
                  {t("models.addAllCurrent", "Add every current {provider} model", { provider: name })}
                </Button>
              ),
            })}
          </Text>
        )}
        {hits.isSuccess && (
          <Text variant="small" tone="secondary">
            {tRich("models.lines.want", "Always the newest? {lines}", {
              lines: (
                <Button variant="link" onClick={() => setView("lines")}>
                  {t("models.lines.open", "Add a model line from {provider}", { provider: name })}
                </Button>
              ),
            })}
          </Text>
        )}
      </div>
    ),
    footerStart: (
      <Button variant="ghost" leadingIcon={icons.add} onClick={() => setView("custom")}>
        {t("models.addCustom", "Add a custom model")}
      </Button>
    ),
    ...(ticked
      ? {
          actions: (
            <>
              <Button variant="ghost" onClick={() => setTicks({})}>
                {t("models.clearSelection", "Clear selection")}
              </Button>
              {only && <Button onClick={() => void startReview(only)}>{t("models.reviewValues", "Review values")}</Button>}
            </>
          ),
        }
      : { blockedReason: t("models.chooseFirst", "Choose the models to add first.") }),
    submitLabel: addTickedLabel,
    onSubmit: addTicked,
  };

  const reviewStep: ModelStep = {
    id: "review",
    title: review ? t("models.reviewModel", "Review {model}", { model: review.preview.model_id }) : t("models.reviewValues", "Review values"),
    description: t("models.reviewHint", "Values from KPMR; what you change becomes an override for this project."),
    content: review ? (
      <div className="flex flex-col gap-16">
        <ModelForm value={review.draft} onChange={(draft) => setReview({ ...review, draft })} dialects={dialects} orgCurrency={code} />
      </div>
    ) : null,
    blockedReason: reviewProblem ?? undefined,
    submitLabel: t("models.addModel", "Add model"),
    onSubmit: addReviewed,
  };

  const customStep: ModelStep = {
    id: "custom",
    title: ownProvider ? t("models.addOwn", "Add a model from {provider}", { provider: name }) : t("models.addCustom", "Add a custom model"),
    description: ownProvider
      ? t("models.addOwnModelHint", "Give the model's id as {provider} knows it, then its inputs, limits, prices and format.", { provider: name })
      : t("models.addCustomHint", "Give the provider's model id; if KPMR lists it, its values fill in, otherwise enter them."),
    content: (
      <div className="flex flex-col gap-16">
        {ownProvider ? (
          <Combobox
            freeText
            label={t("models.modelId", "Model id")}
            description={<CodeText text={t("models.modelIdHint", "The id {provider} uses, sent as `model`.", { provider: name })} />}
            options={offeredIds.map((id) => ({ value: id, label: id }))}
            value={custom.modelId}
            onValueChange={(modelId: string) =>
              // Values found for one model never stay for the next: its prices would be another model's.
              setCustom({ ...custom, modelId, checked: !!modelId.trim(), ...(detectedFor(modelId) || custom.found ? ownDraft(modelId) : {}) })
            }
          />
        ) : (
          <Input
            label={t("models.modelId", "Model id")}
            description={<CodeText text={t("models.modelIdHint", "The id {provider} uses, sent as `model`.", { provider: name })} />}
            value={custom.modelId}
            onChange={(e) => setCustom({ ...custom, modelId: e.target.value, checked: false })}
            onBlur={() => void checkCustom()}
            onKeyDown={(e) => e.key === "Enter" && !e.metaKey && !e.ctrlKey && (e.preventDefault(), void checkCustom())}
            maxLength={200}
          />
        )}
        {custom.checked &&
          (ownProvider && custom.found ? (
            <Banner tone="info">
              {custom.found.names.includes("input_price")
                ? t(
                    "models.ownFoundPrices",
                    "Kaeso filled in what {provider} and KPMR say about {model}. The prices are from {provider}'s list, read as US dollars per token; check them before you add it.",
                    { provider: name, model: custom.modelId },
                  )
                : t("models.ownFound", "Kaeso filled in what {provider} and KPMR say about {model}; check it and set its prices.", {
                    provider: name,
                    model: custom.modelId,
                  })}
            </Banner>
          ) : ownProvider ? (
            <Banner tone="neutral">
              {t(
                "models.ownUnknown",
                "Kaeso can't know these values for {provider}; inputs, outputs, limits, input and output prices and the format are required.",
                {
                  provider: name,
                },
              )}
            </Banner>
          ) : custom.preview ? (
            <Banner tone="info">{t("models.customListed", "KPMR lists {model}: its values are filled in.", { model: custom.preview.model_id })}</Banner>
          ) : (
            <Banner tone="neutral">
              {t("models.customUnlisted", "KPMR doesn't list it. Inputs, outputs, limits, input and output prices and the format are required.")}
            </Banner>
          ))}
        {custom.checked && !!custom.found?.leftOut.length && (
          <Banner tone="warning">
            {t(
              "models.pricesLeftOut",
              "{provider}'s list has more prices for this model: {names}. Kaeso doesn't count them, so a request that uses them costs more than it shows.",
              { provider: name, names: new Intl.ListFormat(locale(), { type: "conjunction" }).format(custom.found.leftOut) },
            )}
          </Banner>
        )}
        {custom.checked && (
          <ModelForm
            value={custom.draft}
            onChange={(draft) => setCustom({ ...custom, draft })}
            dialects={dialects}
            orgCurrency={code}
            overrideNote={!ownProvider}
            listed={custom.found && { provider: name, names: custom.found.names, start: custom.found.start }}
          />
        )}
      </div>
    ),
    blockedReason: custom.modelId.trim() ? (customProblem ?? undefined) : enterId,
    submitLabel: custom.checked ? t("models.addModel", "Add model") : common.continue(),
    onSubmit: addCustom,
  };

  const allStep: ModelStep = {
    id: "all",
    title: t("models.addAllCurrent", "Add every current {provider} model", { provider: name }),
    description: t("models.addAllCurrentHint", "Adds each current {provider} text or embedding model from KPMR and skips ones already here.", {
      provider: name,
    }),
    content: (
      <div className="flex flex-col gap-12">
        {addable >= MANY_MODELS && (
          <Banner tone="warning">
            {t("models.addAllWarning", "This adds {count} models at once; adding the ones you need keeps the catalogue short.", {
              count: formatNumber(addable),
            })}
          </Banner>
        )}
        {current.isSuccess && addable < MANY_MODELS && (
          <Text>
            {addable
              ? t(
                  "models.addAllCount",
                  "{count, plural, one {# current model isn't in the catalogue yet.} other {# current models aren't in the catalogue yet.}}",
                  {
                    count: addable,
                  },
                )
              : t("models.addAllNone", "Every current {provider} model is in the catalogue already.", { provider: name })}
          </Text>
        )}
        <Text variant="small" tone="secondary">
          {t("models.addAllCurrentLater", "Models that KPMR adds later aren't added here on their own.")}
        </Text>
      </div>
    ),
    blockedReason:
      current.isSuccess && addable === 0
        ? t("models.addAllNone", "Every current {provider} model is in the catalogue already.", { provider: name })
        : undefined,
    submitLabel: t("models.addAllCurrent", "Add every current {provider} model", { provider: name }),
    onSubmit: addAll,
  };

  const linesStep: ModelStep = {
    id: "lines",
    title: t("models.lines.title", "Model lines"),
    description: t("models.lines.hint", "Names like claude-opus-latest that always call {provider}'s newest stable model.", {
      provider: name,
    }),
    content: <OfferedLines org={org} project={project} provider={provider} name={name} />,
  };

  const revalued = !!review && JSON.stringify(review.draft) !== JSON.stringify(review.start);
  const unsaved = useAskIf(ticked > 0 || !!custom.modelId.trim() || revalued);
  const searchStep = ownProvider ? ownStep : kpmrStep;
  const step = { search: searchStep, review: reviewStep, custom: customStep, all: allStep, lines: linesStep }[view];

  return (
    <StepDialog
      open={open}
      onOpenChange={(o) => !o && close()}
      unsaved={unsaved}
      size="lg"
      title={t("models.addModels", "Add models")}
      counted={false}
      steps={view === "search" ? [searchStep] : [searchStep, step]}
      step={view}
      onStepChange={(id) => setView(id as View)}
      submitLabel={step.submitLabel}
      onSubmit={step.onSubmit}
      submitting={batch.isPending || addOne.isPending}
    />
  );
}

function hitColumns(providerName: (id: string) => string, prices: Prices, review: (modelId: string) => void) {
  const fixed = <T extends object>(column: T) => ({ ...column, enableResizing: false });
  return [
    fixed(
      col.custom(
        { id: "model", header: t("common.model", "Model"), size: 168, minWidth: 160, priority: 1, grow: true },
        (h: SearchHit) => h.model_id,
        (_id: string, h: SearchHit) => (
          <span className="flex min-w-0 items-center gap-8">
            <ModelLabel
              provider={h.provider}
              providerName={providerName(h.provider)}
              model={h.model_id}
              mark={false}
              stacked
              keepId
              {...(h.name && h.name !== h.model_id ? { name: h.name } : {})}
            />
            {h.catalogue_model_id ? null : h.deprecated ? (
              <Badge tone="warning">{t("models.deprecated", "Deprecated")}</Badge>
            ) : (
              <>
                {h.router && <Badge>{t("models.router", "Router")}</Badge>}
                {h.decisions && <Badge>{t("models.decisionsBadge", "Decisions")}</Badge>}
              </>
            )}
          </span>
        ),
      ),
    ),
    fixed(
      col.custom(
        { id: "context", header: t("models.field.context", "Context"), size: 88, priority: 4 },
        (h: SearchHit) => h.context_limit ?? -1,
        (_v: number, h: SearchHit) => contextLabel(h.context_limit),
        { align: "end" },
      ),
    ),
    fixed(
      col.custom(
        { id: "price", header: t("models.priceInOut", "Per 1M in / out"), size: 136, priority: 3 },
        (h: SearchHit) => Number(h.input_price ?? -1),
        (_v: number, h: SearchHit) => priceLabel(h, prices, h.free),
        { align: "end" },
      ),
    ),
    fixed(
      col.custom(
        { id: "released", header: t("models.field.released", "Released"), size: 120, priority: 5 },
        (h: SearchHit) => h.release_date ?? "",
        (_v: string, h: SearchHit) => (h.release_date ? monthLabel(h.release_date) : "—"),
        { align: "end" },
      ),
    ),
    {
      ...col.custom(
        { id: "review", header: "", size: 48, priority: 2 },
        (h: SearchHit) => h.model_id,
        (_id: string, h: SearchHit) =>
          h.catalogue_model_id ? (
            <Tooltip content={t("models.inCatalogue", "In catalogue")}>
              <span className="flex w-32 justify-center">
                <Icon icon={icons.check} label={t("models.inCatalogue", "In catalogue")} />
              </span>
            </Tooltip>
          ) : (
            <Button
              variant="ghost"
              size="sm"
              icon={icons.chevronRight}
              aria-label={t("models.reviewModel", "Review {model}", { model: h.model_id })}
              onClick={() => review(h.model_id)}
            />
          ),
        { align: "end" },
      ),
      enableSorting: false,
      enableResizing: false,
    },
  ];
}

function sayAdded({ added, skipped }: Adding) {
  toast(
    t("models.addedCount", "Added {count, plural, one {# model} other {# models}}", { count: added }),
    skipped ? { description: t("models.skippedCount", "{count} already in the catalogue", { count: skipped }) } : undefined,
  );
}

const previewFields = (p: Preview): Fields => ({ ...p.fields, egress_dialect: p.fields.egress_dialect ?? p.egress_dialect });

function emptyCustom() {
  return { modelId: "", preview: null, checked: false, draft: draftFrom({}) };
}
