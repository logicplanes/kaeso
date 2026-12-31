import { useEffect, useMemo, useRef, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import {
  AlertDialog,
  Badge,
  Banner,
  Button,
  DatePicker,
  Dialog,
  DialogScope,
  Empty,
  Input,
  KeyValue,
  Link,
  List,
  Menu,
  ModelLabel,
  NumberInput,
  ProviderBadge,
  ProviderPicker,
  Section,
  Select,
  Sheet,
  Text,
  Toolbar,
  icons,
  type ListGroup,
} from "@logicplanes/kaeso-ui";
import { formatDate } from "@logicplanes/kaeso-ui/format";
import { LoadFailed } from "~/features/org/load-failed";
import { api, data } from "~/api/client";
import { fieldError } from "~/api/field-error";
import type { CatalogueModelView, Fields, PriceSet, PriceVersionView, ProjectPriceView } from "~/api/generated/types";
import { exchangeRatesQuery } from "~/api/queries/exchange-rates";
import { projectCatalogue } from "~/api/queries/invalidation";
import { catalogueQuery } from "~/api/queries/models";
import { priceHistoryQuery, projectPricesQuery } from "~/api/queries/prices";
import { useApiMutation } from "~/auth/mutation";
import { moneyIn, USD } from "~/format/currency";
import { docsPage } from "~/format/docs";
import { afterToday, pickedDay } from "~/format/picked-day";
import { currencyName, currencySymbol, type Prices } from "~/format/prices";
import { dayStart } from "~/format/zone";
import { useOrgPrices } from "~/kaeso/org-prices";
import { useProviders } from "~/kaeso/providers";
import { saveText } from "~/features/project/playground/export";
import { toast } from "~/shell/toast";
import { PhoneActions } from "~/kaeso/phone-actions";
import { usePhone } from "~/shell/use-phone";
import { usePartyName } from "../keys/party";
import { CSV_PRICES, parsePricesCsv, pricesCsv, type ParsedPrices } from "./price-csv";
import { otherUnitPrices, perSearch, searchPriceLabel, searchPriceOf, maySearch, withSearchPrice, type UnitPrices } from "./search-price";
import { t } from "~/i18n";
import { CodeText } from "~/kaeso/code-text";
import { useAskIf, useEdited } from "~/kaeso/unsaved";
import { common } from "~/i18n/common";

type PriceKey = (typeof CSV_PRICES)[number];

const MAIN_PRICES: readonly PriceKey[] = ["input_price", "output_price", "cache_read_price", "cache_write_price", "cache_write_1h_price"];
const MORE_PRICES: readonly PriceKey[] = CSV_PRICES.filter((k) => !MAIN_PRICES.includes(k));

export function priceFieldLabel(key: PriceKey): string {
  switch (key) {
    case "input_price":
      return t("models.field.inputPrice", "Input price");
    case "output_price":
      return t("models.field.outputPrice", "Output price");
    case "cache_read_price":
      return t("models.field.cacheReadPrice", "Cache read price");
    case "cache_write_price":
      return t("models.field.cacheWritePrice", "Cache write price");
    case "cache_write_1h_price":
      return t("models.field.cacheWrite1hPrice", "1-hour cache write price");
    case "reasoning_price":
      return t("models.field.reasoningPrice", "Reasoning price");
    case "input_image_price":
      return t("models.field.inputImagePrice", "Image input price");
    case "output_image_price":
      return t("models.field.outputImagePrice", "Image output price");
    case "cache_read_image_price":
      return t("models.field.cacheReadImagePrice", "Image cache read price");
    case "input_audio_price":
      return t("models.field.inputAudioPrice", "Audio input price");
    case "cache_read_audio_price":
      return t("models.field.cacheReadAudioPrice", "Audio cache read price");
    case "output_audio_price":
      return t("models.field.outputAudioPrice", "Audio output price");
  }
}

const key = (r: Pick<ProjectPriceView, "provider" | "model_id">) => `${r.provider}/${r.model_id ?? ""}`;

/** A price as entered, in its own currency, per million tokens. */
function entered(v: string, code: string | null | undefined, prices: Prices): string {
  return code && code !== prices.money.code ? moneyIn(code).price(v) : code ? prices.money.price(v) : prices.price(v);
}

/** What a version sets, in one line: its own input and output prices, then its percentage of the rest. */
export function versionSummary(v: PriceVersionView, prices: Prices): string {
  if (v.removed) return t("models.prices.backToKpmr", "KPMR's price again");
  const p = v.prices;
  const parts: string[] = [];
  const io = (["input_price", "output_price"] as const).filter((k) => p?.[k]);
  if (p && io.length)
    parts.push(
      io.map((k) => entered(p[k] as string, p.currency, prices)).join(" / ") +
        (io.length < 2 ? ` ${io[0] === "input_price" ? t("models.prices.in", "in") : t("models.prices.out", "out")}` : ""),
    );
  const others = p ? CSV_PRICES.filter((k) => !io.includes(k as never) && p[k]) : [];
  if (others.length) parts.push(t("models.prices.moreCount", "{count, plural, one {# more price} other {# more prices}}", { count: others.length }));
  if (p?.price_tiers?.length) parts.push(t("models.prices.longPrompts", "long prompts"));
  const search = searchPriceOf(p?.unit_prices);
  if (search) parts.push(t("models.unitPriceSearch", "{price} per web search", { price: entered(search, p?.currency, prices) }));
  const units = otherUnitPrices(p?.unit_prices).length;
  if (units) parts.push(t("models.prices.unitCount", "{count, plural, one {# unit price} other {# unit prices}}", { count: units }));
  if (v.percent) parts.push(t("models.prices.percentOfKpmr", "{percent}% of KPMR", { percent: v.percent }));
  return parts.join(" · ");
}

function startLabel(v: PriceVersionView, now: number): string {
  return Date.parse(v.starts_at) > now
    ? t("models.prices.startsOn", "From {date}", { date: formatDate(v.starts_at, { time: true }) })
    : t("models.prices.since", "Since {date}", { date: formatDate(v.starts_at) });
}

const fromKey = (k: string) => {
  const at = k.indexOf("/");
  return at < 0 ? { provider: k, model: null } : { provider: k.slice(0, at), model: k.slice(at + 1) || null };
};

const NEW_PRICE = {};

export function PricesTab({
  org,
  project,
  canManage,
  setting,
  onSettingEnd,
  opened,
  onOpen,
  asked,
  onAsked,
}: {
  org: string;
  project: string;
  canManage: boolean;
  /** The page's own button asked for a new price. */
  setting: boolean;
  onSettingEnd: () => void;
  opened: string | undefined;
  onOpen: (key: string | undefined) => void;
  asked: string | undefined;
  onAsked: () => void;
}) {
  const list = useQuery(projectPricesQuery(org, project));
  const catalogue = useQuery(catalogueQuery(org, project));
  const prices = useOrgPrices(org);
  const catalog = useProviders(org);
  const phone = usePhone();
  const [now] = useState(() => Date.now());
  const [picked, setEditing] = useState<{ provider?: string; model?: string | null } | null>(() => (asked && canManage ? fromKey(asked) : null));
  const editing = picked ?? (setting ? NEW_PRICE : null);
  // The dialog a link asked for opens once; the link's parameter goes, so going back doesn't open it again.
  useEffect(() => {
    if (asked) onAsked();
  }, [asked, onAsked]);
  const [importing, setImporting] = useState(false);
  const rows = useMemo(() => list.data ?? [], [list.data]);
  const groups: ListGroup[] = useMemo(() => {
    const providers = [...new Set(rows.map((r) => r.provider))].sort();
    return providers.map((p) => {
      const items = rows.filter((r) => r.provider === p).sort((a, b) => (a.model_id ?? "").localeCompare(b.model_id ?? ""));
      return {
        id: p,
        title: catalog.name(p),
        glyph: <ProviderBadge provider={p} size="sm" decorative />,
        count: items.length,
        items: items.map((r) => {
          const shown = r.current ?? r.scheduled[0];
          return {
            id: key(r),
            textValue: r.model_id ?? catalog.name(p),
            title: r.model_id ? (
              <ModelLabel provider={r.provider} providerName={catalog.name(r.provider)} model={r.model_id} mark={false} />
            ) : (
              <Text weight="medium">{t("models.prices.everyModel", "Every model of {provider}", { provider: catalog.name(p) })}</Text>
            ),
            subtitle: shown ? (
              <Text variant="small" tone="secondary" truncate>
                {[versionSummary(shown, prices), shown.note].filter(Boolean).join(" · ")}
              </Text>
            ) : undefined,
            meta: (
              <span className="flex items-center gap-6">
                {r.catalogue_changed && (
                  <Badge tone="warning" hint={t("models.prices.kpmrMovedHint", "KPMR's price changed since this price was set; the project's price holds.")}>
                    {t("models.prices.kpmrMoved", "KPMR changed")}
                  </Badge>
                )}
                {r.scheduled.length > 0 && (
                  <Badge tone="info">
                    {phone
                      ? t("models.prices.scheduled", "Scheduled")
                      : t("models.prices.scheduledFrom", "Scheduled from {date}", { date: formatDate((r.scheduled[0] as PriceVersionView).starts_at) })}
                  </Badge>
                )}
                {!phone && r.model_id && r.effective && (
                  <Text variant="small" tone="secondary" tabular>
                    {pricePair(r.effective, prices)}
                  </Text>
                )}
              </span>
            ),
            date: shown ? startLabel(shown, now) : undefined,
          };
        }),
      };
    });
  }, [rows, catalog, prices, phone, now]);
  const shownRow = rows.find((r) => key(r) === opened) ?? null;
  const exportCsv = () => saveText(`model-prices-${project}.csv`, pricesCsv(rows), "text/csv");
  return (
    <>
      <Toolbar
        aria-label={t("models.prices.title", "Prices")}
        end={
          phone ? (
            <PhoneActions
              items={[
                { label: t("models.prices.export", "Export CSV"), icon: icons.download, disabled: !rows.length, onClick: exportCsv },
                ...(canManage ? [{ label: t("models.prices.import", "Import CSV"), icon: icons.upload, onClick: () => setImporting(true) }] : []),
              ]}
            />
          ) : (
            <>
              <Button size="sm" leadingIcon={icons.download} disabled={!rows.length} onClick={exportCsv}>
                {t("models.prices.export", "Export CSV")}
              </Button>
              {canManage && (
                <Button size="sm" leadingIcon={icons.upload} onClick={() => setImporting(true)}>
                  {t("models.prices.import", "Import CSV")}
                </Button>
              )}
            </>
          )
        }
        action={
          !phone &&
          canManage &&
          rows.length > 0 && (
            <Button size="sm" variant="primary" leadingIcon={icons.add} onClick={() => setEditing({})}>
              {t("models.prices.set", "Set price")}
            </Button>
          )
        }
      >
        <Text variant="small" tone="secondary" className="min-w-0 flex-1">
          {t("models.prices.order", "Requests cost the project's price, else KPMR's.")}
        </Text>
      </Toolbar>
      {list.isError ? (
        <LoadFailed query={list} title={t("models.prices.loadFailed", "The prices couldn't load")} />
      ) : (
        <List
          aria-label={t("models.prices.title", "Prices")}
          groups={groups}
          loading={list.isPending}
          ghost={{ leading: true, meta: 1 }}
          headings={{
            title: t("models.heading.model", "Model"),
            meta: phone ? undefined : t("models.heading.price", "Price per 1M"),
            date: t("models.prices.inForce", "In force"),
          }}
          onOpen={(item) => onOpen(item.id)}
          empty={
            <Empty
              icon={icons.model}
              title={t("models.prices.empty", "No prices of the project's own")}
              description={t("models.prices.emptyHint", "Set what the project pays, such as a contract's discount; other models cost KPMR's price.")}
              actions={
                <>
                  {canManage && (
                    <Button size="sm" variant="primary" leadingIcon={icons.add} onClick={() => setEditing({})}>
                      {t("models.prices.set", "Set price")}
                    </Button>
                  )}
                  <Link variant="action" href={docsPage("/concepts/currencies#project-prices")} external>
                    {t("models.prices.readAbout", "Read about project prices")}
                  </Link>
                </>
              }
            />
          }
        />
      )}
      <PriceSheet
        org={org}
        project={project}
        row={shownRow}
        canManage={canManage}
        onEdit={(r) => setEditing({ provider: r.provider, model: r.model_id ?? null })}
        onClose={() => onOpen(undefined)}
      />
      <DialogScope open={!!editing}>
        {/* It fills itself from the price in force, so it opens once the list and the catalogue are in. */}
        {editing && list.data && catalogue.data && (
          <PriceDialog
            org={org}
            project={project}
            models={catalogue.data}
            rows={rows}
            start={editing}
            onClose={() => {
              setEditing(null);
              onSettingEnd();
            }}
          />
        )}
      </DialogScope>
      <DialogScope open={importing}>{importing && <ImportDialog org={org} project={project} rows={rows} onClose={() => setImporting(false)} />}</DialogScope>
    </>
  );
}

function pricePair(f: Fields, prices: Prices): string {
  const short = (v: string | null | undefined) => (v ? prices.short(v) : "—");
  return `${short(f.input_price)} / ${short(f.output_price)}`;
}

function PriceSheet({
  org,
  project,
  row,
  canManage,
  onEdit,
  onClose,
}: {
  org: string;
  project: string;
  row: ProjectPriceView | null;
  canManage: boolean;
  onEdit: (row: ProjectPriceView) => void;
  onClose: () => void;
}) {
  const catalog = useProviders(org);
  const title = row ? (row.model_id ?? t("models.prices.everyModel", "Every model of {provider}", { provider: catalog.name(row.provider) })) : "";
  return (
    <Sheet open={!!row} onOpenChange={(o) => !o && onClose()} modal={false} size="md" title={title}>
      {row && <PriceBody key={key(row)} org={org} project={project} row={row} canManage={canManage} onEdit={onEdit} onClose={onClose} />}
    </Sheet>
  );
}

function PriceBody({
  org,
  project,
  row,
  canManage,
  onEdit,
  onClose,
}: {
  org: string;
  project: string;
  row: ProjectPriceView;
  canManage: boolean;
  onEdit: (row: ProjectPriceView) => void;
  onClose: () => void;
}) {
  const prices = useOrgPrices(org);
  const history = useQuery(priceHistoryQuery(org, project, row.provider, row.model_id ?? null));
  const [removing, setRemoving] = useState(false);
  const [cancelling, setCancelling] = useState<PriceVersionView | null>(null);
  const [now] = useState(() => Date.now());
  const cancel = useApiMutation({
    mutationFn: async (v: PriceVersionView) => {
      await api.DELETE("/platform/v1/orgs/{org}/projects/{project}/prices/{price}", { params: { path: { org, project, price: v.id } } });
    },
    invalidates: projectCatalogue(org, project),
    onSuccess: () => {
      toast(t("models.prices.cancelled", "Scheduled price cancelled"));
      setCancelling(null);
    },
  });
  const dims = MAIN_PRICES.concat(MORE_PRICES).map((k) => ({ label: priceFieldLabel(k), own: row.effective?.[k], kpmr: row.catalogue?.[k] }));
  dims.splice(MAIN_PRICES.length, 0, {
    label: searchPriceLabel(),
    own: searchPriceOf(row.effective?.unit_prices),
    kpmr: searchPriceOf(row.catalogue?.unit_prices),
  });
  const inForce = dims.filter((d) => d.own || d.kpmr);
  return (
    <div className="flex flex-col gap-32">
      {canManage && (
        <div className="flex flex-wrap gap-8">
          <Button size="sm" leadingIcon={icons.edit} onClick={() => onEdit(row)}>
            {t("models.prices.change", "Change price")}
          </Button>
        </div>
      )}
      {row.model_id && inForce.length > 0 && (
        <Section
          spacing="none"
          title={t("models.prices.inForceNow", "Prices now")}
          description={t("models.prices.inForceHint", "Token prices per million; the project's price, else KPMR's.")}
        >
          <KeyValue
            items={inForce.map(({ label, own, kpmr }) => ({
              label,
              value: (
                <span className="flex flex-wrap items-baseline gap-8">
                  <Text tabular>{own ? prices.price(own) : "—"}</Text>
                  {(kpmr || "") !== (own || "") && (
                    <Text variant="small" tone="secondary" tabular>
                      {t("models.prices.kpmrWas", "KPMR {price}", { price: kpmr ? prices.price(kpmr) : "—" })}
                    </Text>
                  )}
                </span>
              ),
            }))}
          />
        </Section>
      )}
      {row.catalogue_changed && (
        <Text variant="small" tone="warning">
          {t("models.prices.kpmrMovedHint", "KPMR's price changed since this price was set; the project's price holds.")}
        </Text>
      )}
      <Section
        spacing="none"
        title={t("models.prices.versions", "Versions")}
        description={t("models.prices.versionsHint", "Each from its start until the next; past ones stay as history.")}
      >
        {history.isError ? (
          <LoadFailed size="compact" query={history} title={t("models.prices.historyFailed", "The history couldn't load")} />
        ) : (
          <List
            aria-label={t("models.prices.versions", "Versions")}
            loading={history.isPending}
            items={(history.data ?? []).map((v) => ({
              id: v.id,
              title: <Text>{versionSummary(v, prices)}</Text>,
              subtitle: <VersionByline v={v} org={org} project={project} />,
              date: startLabel(v, now),
              ...(canManage && Date.parse(v.starts_at) > now
                ? {
                    actions: (
                      <Menu>
                        <Menu.Trigger>
                          <Button variant="ghost" size="xs" icon={icons.more} aria-label={t("models.prices.versionActions", "Actions for this version")} />
                        </Menu.Trigger>
                        <Menu.Content align="end">
                          <Menu.Item icon={icons.delete} variant="danger" onClick={() => setCancelling(v)}>
                            {t("models.prices.cancel", "Cancel scheduled price")}
                          </Menu.Item>
                        </Menu.Content>
                      </Menu>
                    ),
                  }
                : {}),
            }))}
          />
        )}
      </Section>
      {canManage && row.current && (
        <div>
          <Button size="sm" variant="danger-secondary" leadingIcon={icons.delete} onClick={() => setRemoving(true)}>
            {t("models.prices.remove", "Remove price")}
          </Button>
        </div>
      )}
      <DialogScope open={removing}>
        {removing && (
          <RemoveDialog
            org={org}
            project={project}
            row={row}
            onClose={(done) => {
              setRemoving(false);
              if (done) onClose();
            }}
          />
        )}
      </DialogScope>
      <AlertDialog
        open={!!cancelling}
        onOpenChange={(o) => !o && setCancelling(null)}
        tone="danger"
        title={t("models.prices.cancelTitle", "Cancel this scheduled price?")}
        description={t("models.prices.cancelHint", "It never starts; the price in force before it stays.")}
        confirmLabel={t("models.prices.cancel", "Cancel scheduled price")}
        loading={cancel.isPending}
        // It confirms only while a version is chosen.
        onConfirm={() => cancel.mutateAsync(cancelling as PriceVersionView)}
      />
    </div>
  );
}

function VersionByline({ v, org, project }: { v: PriceVersionView; org: string; project: string }) {
  const name = usePartyName(org, project)(v.created_by);
  return (
    <Text variant="small" tone="secondary" truncate>
      {[v.note, t("models.prices.setBy", "Set by {name} on {date}", { name, date: formatDate(v.created_at) })].filter(Boolean).join(" · ")}
    </Text>
  );
}

type Starts = "now" | "date";

function StartsField({
  value,
  onChange,
  day,
  onDayChange,
}: {
  value: Starts;
  onChange: (s: Starts) => void;
  day: Date | null;
  onDayChange: (d: Date | null) => void;
}) {
  return (
    <div className="flex flex-col gap-12">
      <Select
        label={t("models.prices.starts", "Starts")}
        fullWidth
        value={value}
        onValueChange={(v) => onChange(v === "date" ? "date" : "now")}
        options={[
          { value: "now", label: t("models.prices.startsNow", "Now") },
          { value: "date", label: t("models.prices.startsOnDay", "At the start of a day") },
        ]}
        description={t("models.prices.startsHint", "Requests from then on cost it; earlier ones keep their cost.")}
      />
      {value === "date" && (
        <DatePicker
          label={t("models.prices.day", "Day")}
          fullWidth
          value={day}
          onValueChange={onDayChange}
          disabledDays={(d: Date) => !afterToday(d) || d.getTime() > LATEST()}
        />
      )}
    </div>
  );
}

function startsAt(starts: Starts, day: Date | null): { starts_at?: string } {
  return starts === "date" && day ? { starts_at: dayStart(pickedDay(day)) } : {};
}

type Draft = Record<PriceKey | "search_price", string> & { percent: string; currency: string; note: string };

// The model select's value for a provider's percentage, which names no model; an empty value would read as none chosen.
const EVERY_MODEL = "*";

// The API takes starts up to five years ahead.
const LATEST = () => Date.now() + 5 * 365 * 24 * 60 * 60 * 1000;

// Long-prompt prices and those per another unit than a web search are set through the API; a new version from the dialog keeps those
// of the one in force.
function keptOf(v: PriceVersionView | null | undefined): { price_tiers?: Fields["price_tiers"]; units: UnitPrices } {
  const { price_tiers: tiers, unit_prices: units } = v?.prices ?? {};
  return { ...(tiers?.length ? { price_tiers: tiers } : {}), units: otherUnitPrices(units) };
}

function draftOf(v: PriceVersionView | null | undefined): Draft {
  const p = v?.prices;
  return {
    ...(Object.fromEntries(CSV_PRICES.map((k) => [k, (p?.[k] as string | null | undefined) ?? ""])) as Record<PriceKey, string>),
    search_price: searchPriceOf(p?.unit_prices),
    percent: v?.percent ?? "",
    currency: p?.currency ?? USD,
    note: "",
  };
}

function PriceDialog({
  org,
  project,
  models,
  rows,
  start,
  onClose,
}: {
  org: string;
  project: string;
  models: readonly CatalogueModelView[];
  rows: readonly ProjectPriceView[];
  start: { provider?: string; model?: string | null };
  onClose: () => void;
}) {
  const catalog = useProviders(org);
  const prices = useOrgPrices(org);
  const rates = useQuery(exchangeRatesQuery).data;
  const providers = useMemo(() => [...new Set(models.map((m) => m.provider))].sort(), [models]);
  const [provider, setProvider] = useState(start.provider ?? providers[0] ?? "");
  const [model, setModel] = useState<string>(start.model === null ? "" : (start.model ?? ""));
  const rowOf = (p: string, m: string) => rows.find((r) => r.provider === p && (r.model_id ?? "") === m);
  const existing = rowOf(provider, model);
  // A version's prices without a currency are in dollars; a model without prices of its own starts in the organization's.
  const fresh = (row: ProjectPriceView | undefined): Draft => ({
    ...draftOf(row?.current),
    currency: row?.current?.prices ? (row.current.prices.currency ?? USD) : prices.money.code,
  });
  const [draft, setDraft] = useState<Draft>(() => fresh(existing));
  const [starts, setStarts] = useState<Starts>("now");
  const [day, setDay] = useState<Date | null>(null);
  const unsaved = useEdited([provider, model, draft, starts, day]);
  const [more, setMore] = useState(() => MORE_PRICES.some((k) => draft[k]));
  const choose = (p: string, m: string) => {
    setProvider(p);
    setModel(m);
    const next = fresh(rowOf(p, m));
    setDraft(next);
    setMore(MORE_PRICES.some((k) => next[k]));
  };
  const { units: keptUnits, ...kept } = keptOf(existing?.current);
  const keeps = !!kept.price_tiers || keptUnits.length > 0;
  const entry = models.find((m) => m.provider === provider && m.model_id === model);
  const everyModel = model === "";
  const set = (patch: Partial<Draft>) => setDraft((d) => ({ ...d, ...patch }));
  const save = useApiMutation({
    mutationFn: async () => {
      const own = everyModel ? {} : Object.fromEntries(CSV_PRICES.filter((k) => draft[k].trim()).map((k) => [k, draft[k].trim()]));
      const units = withSearchPrice(keptUnits, draft.search_price);
      const body: PriceSet = {
        provider,
        ...(everyModel ? {} : { model_id: model }),
        ...(!everyModel && (Object.keys(own).length || keeps || units.length)
          ? { prices: { ...own, ...kept, ...(units.length ? { unit_prices: units } : {}), currency: draft.currency } as NonNullable<PriceSet["prices"]> }
          : {}),
        ...(draft.percent.trim() ? { percent: draft.percent.trim() } : {}),
        ...startsAt(starts, day),
        ...(draft.note.trim() ? { note: draft.note.trim() } : {}),
      };
      return data(await api.POST("/platform/v1/orgs/{org}/projects/{project}/prices", { params: { path: { org, project } }, body }));
    },
    invalidates: projectCatalogue(org, project),
    onSuccess: (v) => {
      toast(Date.parse(v.starts_at) > Date.now() ? t("models.prices.scheduledToast", "Price scheduled") : t("models.prices.savedToast", "Price saved"));
      onClose();
    },
  });
  const problem =
    !provider || (!everyModel && !entry)
      ? t("models.prices.chooseModel", "Choose a model or a provider first.")
      : starts === "date" && !day
        ? t("models.prices.chooseDay", "Choose the day it starts.")
        : !draft.percent.trim() && (everyModel || !(draft.search_price.trim() || CSV_PRICES.some((k) => draft[k].trim())))
          ? everyModel
            ? t("models.prices.needPercent", "Enter the percentage of KPMR's price.")
            : t("models.prices.needPrice", "Enter a price or a percentage.")
          : null;
  const err = (name: string) => fieldError(save.error, name);
  // KPMR's own prices: the list's catalogue column, or the model's values when no project price changes them.
  const kpmr: Partial<Fields> | null | undefined = existing?.catalogue ?? (entry?.price_source === "project" ? null : entry?.effective);
  const symbol = currencySymbol(draft.currency);
  const kpmrHint = (price: string | null | undefined, own: string | null | undefined) => (price && !own ? kpmrPlaceholder(price, prices) : undefined);
  const priceField = (k: PriceKey | "search_price", label: string, unit: string, hint: string | undefined, error: string | undefined) => (
    <NumberInput
      loneMark="decimal"
      key={k}
      label={label}
      value={draft[k]}
      onValueChange={(v) => set({ [k]: v } as Partial<Draft>)}
      hideStepper
      min="0"
      step="0.01"
      align="start"
      // KPMR's price brings its own currency, which can be another one.
      prefix={draft[k] || !hint ? symbol : undefined}
      unit={unit}
      placeholder={hint}
      error={error}
    />
  );
  const priceInput = (k: PriceKey) =>
    priceField(k, priceFieldLabel(k), t("models.unit.perMillionTokens", "per M tokens"), kpmrHint(kpmr?.[k], existing?.current?.prices?.[k]), err(k));
  const searchHint = kpmrHint(searchPriceOf(kpmr?.unit_prices), searchPriceOf(existing?.current?.prices?.unit_prices));
  const codes = [USD, ...(rates?.rates ?? []).map((r) => r.currency).filter((c) => c !== USD)];
  return (
    <Dialog
      open
      onOpenChange={(o) => !o && onClose()}
      unsaved={unsaved}
      busy={save.isPending}
      title={existing?.current ? t("models.prices.changeTitle", "Change price") : t("models.prices.setTitle", "Set price")}
      description={t("models.prices.dialogHint", "A price left empty costs KPMR's, at the percentage when you set one.")}
      onSubmit={() => save.mutate()}
      submitLabel={starts === "date" ? t("models.prices.schedule", "Schedule price") : t("models.prices.save", "Save price")}
      blockedReason={problem}
    >
      <div className="flex flex-col gap-16">
        <div className="grid grid-cols-1 gap-16 sm:grid-cols-2">
          <ProviderPicker
            appearance="select"
            label={common.provider()}
            fullWidth
            value={provider || null}
            onValueChange={(v) => v && choose(v, "")}
            providers={providers.map((id) => ({ id, name: catalog.name(id) }))}
            error={err("provider")}
          />
          <Select
            label={common.model()}
            fullWidth
            value={model || EVERY_MODEL}
            onValueChange={(m) => choose(provider, m === EVERY_MODEL ? "" : m)}
            options={[
              {
                value: EVERY_MODEL,
                label: t("models.prices.everyModelShort", "Every model"),
                description: t("models.prices.everyModelHint", "A percentage of KPMR's price"),
              },
              ...models.filter((m) => m.provider === provider).map((m) => ({ value: m.model_id, label: m.model_id })),
            ]}
            error={err("model_id")}
          />
        </div>
        <NumberInput
          loneMark="decimal"
          label={t("models.prices.percent", "Percentage of KPMR's price")}
          description={
            everyModel
              ? t("models.prices.percentEvery", "For the prices of the provider's models that have no percentage of their own, such as 80 for 20% off.")
              : t("models.prices.percentModel", "For the prices you leave empty, such as 80 for 20% off.")
          }
          value={draft.percent}
          onValueChange={(percent) => set({ percent })}
          min="0"
          max="1000"
          step="0.5"
          unit="%"
          error={err("percent")}
        />
        {!everyModel && (
          <>
            {codes.length > 1 && (
              <Select
                label={t("models.field.currency", "Currency")}
                description={t("models.currencyHint", "The prices below are in it; Kaeso costs requests in USD.")}
                fullWidth
                value={draft.currency}
                onValueChange={(currency) => set({ currency })}
                disabled={keeps}
                options={codes.map((code) => ({ value: code, label: code, description: currencyName(code) }))}
                error={err("currency")}
              />
            )}
            <div className="grid grid-cols-1 gap-16 sm:grid-cols-2">
              {MAIN_PRICES.map(priceInput)}
              {((entry && maySearch(entry.effective)) || draft.search_price) &&
                priceField("search_price", searchPriceLabel(), perSearch(), searchHint, err("unit_prices"))}
            </div>
            {more ? (
              <div className="grid grid-cols-1 gap-16 sm:grid-cols-2">{MORE_PRICES.map(priceInput)}</div>
            ) : (
              <div>
                <Button size="sm" variant="ghost" leadingIcon={icons.add} onClick={() => setMore(true)}>
                  {t("models.prices.morePrices", "Reasoning, image and audio prices")}
                </Button>
              </div>
            )}
            {MAIN_PRICES.some((k) => draft[k]) && (
              <Text variant="small" tone="secondary">
                {t(
                  "models.prices.followsTokens",
                  "Prices you leave empty for reasoning, images, audio, long prompts and other units follow your token prices, not KPMR's.",
                )}
              </Text>
            )}
            {keeps ? (
              <Text variant="small" tone="secondary">
                {t("models.prices.keptHint", "The long-prompt and other unit prices set through the API stay with the new price, in its currency.")}
              </Text>
            ) : (
              (!!kpmr?.price_tiers?.length || otherUnitPrices(kpmr?.unit_prices).length > 0) && (
                <Text variant="small" tone="secondary">
                  {t(
                    "models.prices.tiersAndUnits",
                    "KPMR's long-prompt and other unit prices follow the percentage, and a token price of your own turns them off; set yours through the API.",
                  )}
                </Text>
              )
            )}
          </>
        )}
        <StartsField value={starts} onChange={setStarts} day={day} onDayChange={setDay} />
        <Input
          label={t("models.prices.note", "Note")}
          optional
          description={t("models.prices.noteHint", "Such as the contract it comes from.")}
          value={draft.note}
          onChange={(e) => set({ note: e.target.value })}
          maxLength={200}
          error={err("note")}
        />
        {save.error && !["provider", "model_id", "percent", "currency", "note", "unit_prices", ...CSV_PRICES].some((n) => err(n)) && (
          <Banner tone="danger">{save.error.message}</Banner>
        )}
      </div>
    </Dialog>
  );
}

function kpmrPlaceholder(price: string, prices: Prices): string {
  return t("models.prices.kpmrPlaceholder", "KPMR: {price}", { price: prices.short(price) });
}

function RemoveDialog({ org, project, row, onClose }: { org: string; project: string; row: ProjectPriceView; onClose: (done: boolean) => void }) {
  const [starts, setStarts] = useState<Starts>("now");
  const [day, setDay] = useState<Date | null>(null);
  const unsaved = useEdited([starts, day]);
  const remove = useApiMutation({
    mutationFn: async () =>
      data(
        await api.POST("/platform/v1/orgs/{org}/projects/{project}/prices", {
          params: { path: { org, project } },
          body: {
            provider: row.provider,
            ...(row.model_id ? { model_id: row.model_id } : {}),
            removed: true,
            ...startsAt(starts, day),
          },
        }),
      ),
    invalidates: projectCatalogue(org, project),
    onSuccess: () => {
      toast(t("models.prices.removedToast", "Price removed"));
      onClose(true);
    },
  });
  const problem = starts === "date" && !day ? t("models.prices.chooseDay", "Choose the day it starts.") : null;
  return (
    <Dialog
      open
      unsaved={unsaved}
      onOpenChange={(o) => !o && onClose(false)}
      busy={remove.isPending}
      size="sm"
      title={t("models.prices.removeTitle", "Remove price?")}
      description={t("models.prices.removeHint", "From then on requests cost KPMR's price; earlier ones keep their cost.")}
      onSubmit={() => remove.mutate()}
      submitLabel={t("models.prices.remove", "Remove price")}
      blockedReason={problem}
      tone="danger"
    >
      <div className="flex flex-col gap-16">
        <StartsField value={starts} onChange={setStarts} day={day} onDayChange={setDay} />
        {remove.error && <Banner tone="danger">{remove.error.message}</Banner>}
      </div>
    </Dialog>
  );
}

function ImportDialog({ org, project, rows, onClose }: { org: string; project: string; rows: readonly ProjectPriceView[]; onClose: () => void }) {
  const picker = useRef<HTMLInputElement>(null);
  const [file, setFile] = useState<{ name: string; text: string } | null>(null);
  const unsaved = useAskIf(!!file);
  const [now] = useState(() => new Date());
  const parsed = useMemo(() => (file ? parsePricesCsv(file.text, now, rows) : null), [file, now, rows]);
  const upload = useApiMutation({
    mutationFn: async () =>
      data(
        await api.POST("/platform/v1/orgs/{org}/projects/{project}/prices/batch", {
          params: { path: { org, project } },
          // It imports only a file that parsed.
          body: { prices: (parsed as ParsedPrices).sets },
        }),
      ),
    invalidates: projectCatalogue(org, project),
    onSuccess: (r) => {
      toast(t("models.prices.imported", "{count, plural, one {# price imported} other {# prices imported}}", { count: r.data.length }));
      onClose();
    },
  });
  const line = (param: string | null | undefined) => {
    const m = /^prices\[(\d+)\]/.exec(param ?? "");
    return m ? (parsed?.lines[Number(m[1])] ?? null) : null;
  };
  const failed = upload.error ? line(upload.error.param) : null;
  const reason = !file
    ? t("models.prices.chooseFileFirst", "Choose a file first.")
    : parsed?.problem
      ? t("models.prices.fixFile", "Fix the file first.")
      : null;
  return (
    <Dialog
      open
      unsaved={unsaved}
      onOpenChange={(o) => !o && onClose()}
      busy={upload.isPending}
      size="sm"
      title={t("models.prices.importTitle", "Import prices")}
      description={t("models.prices.importHint", "CSV in the export's columns, one model or provider a line; one bad line imports none.")}
      onSubmit={() => upload.mutate()}
      submitLabel={t("models.prices.importSubmit", "Import")}
      blockedReason={reason}
    >
      <div className="flex flex-col gap-16">
        <input
          ref={picker}
          type="file"
          accept=".csv,text/csv"
          hidden
          onChange={(e) => {
            const chosen = e.target.files?.[0];
            e.target.value = "";
            if (!chosen) return;
            upload.reset();
            void chosen.text().then((text) => setFile({ name: chosen.name, text }));
          }}
        />
        <div className="flex flex-wrap items-center gap-12">
          <Button autoFocus leadingIcon={icons.upload} onClick={() => picker.current?.click()}>
            {t("models.prices.chooseFile", "Choose file")}
          </Button>
          {file && <Text tone="secondary">{file.name}</Text>}
        </div>
        {parsed?.problem && (
          <Banner tone="danger">
            <CodeText text={t("models.prices.lineProblem", "Line {line}: {message}", { line: parsed.problem.line, message: parsed.problem.message })} />
          </Banner>
        )}
        {parsed && !parsed.problem && (
          <Text tone="secondary">
            {t("models.prices.importCount", "{count, plural, one {# price to import.} other {# prices to import.}}", { count: parsed.sets.length })}
            {parsed.unchanged > 0 &&
              ` ${t("models.prices.importUnchanged", "{count, plural, one {# line repeats a price the project has and stays as it is.} other {# lines repeat prices the project has and stay as they are.}}", { count: parsed.unchanged })}`}
          </Text>
        )}
        {upload.error && (
          <Banner tone="danger">
            {failed ? t("models.prices.lineProblem", "Line {line}: {message}", { line: failed, message: upload.error.message }) : upload.error.message}
          </Banner>
        )}
      </div>
    </Dialog>
  );
}
