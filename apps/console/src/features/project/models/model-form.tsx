import { useQuery } from "@tanstack/react-query";
import { Checkbox, CheckboxGroup, Field, Input, NumberInput, Select, Switch, Text } from "@logicplanes/kaeso-ui";
import type { DecisionFields, ExchangeRates, Fields } from "~/api/generated/types";
import { formatContext } from "@logicplanes/kaeso-ui/format";
import { moneyIn, USD } from "~/format/currency";
import { fullDayLabel } from "~/format/period";
import { currencyName, currencySymbol } from "~/format/prices";
import { dialectLabel } from "~/format/labels";
import { t } from "~/i18n";
import { exchangeRatesQuery } from "~/api/queries/exchange-rates";
import { perSearch, searchPriceLabel, searchPriceOf, maySearch, withSearchPrice } from "./search-price";

export interface ListedValues {
  provider: string;
  /** The fields the list gave, by their names. */
  names: readonly string[];
  /** The draft as the list filled it. */
  start: FieldDraft;
}

export interface FieldDraft {
  display_name: string;
  input_modalities: string[];
  output_modalities: string[];
  context_limit: string;
  output_limit: string;
  input_price: string;
  output_price: string;
  cache_read_price: string;
  cache_write_price: string;
  cache_write_1h_price: string;
  search_price: string;
  /** Prices for long prompts, which only a custom provider's own list fills in; the editor keeps or drops them whole. */
  price_tiers: NonNullable<Fields["price_tiers"]>;
  currency: string;
  egress_dialect: string;
  tool_call: boolean;
  reasoning: boolean;
  structured_output: boolean;
  temperature: boolean;
  adaptive_thinking: boolean;
  thinking_binding: boolean;
  forced_tool_choice: boolean;
  efforts: string[];
  timeout_seconds: string;
  upstream_model: string;
  decision_limits: DecisionFields | null;
}

const adaptiveThinking = (dialects: readonly string[]) => dialects.includes("anthropic_messages");

const INPUTS = ["text", "image", "pdf", "audio", "video"];
const OUTPUTS = ["text", "image", "audio", "embedding", "decisions"];
const EFFORTS = ["none", "minimal", "low", "medium", "high", "xhigh", "max"];

const num = (v: number | null | undefined) => (v === null || v === undefined ? "" : String(v));

export function draftFrom(f: Fields): FieldDraft {
  return {
    display_name: f.display_name ?? "",
    input_modalities: f.input_modalities ?? [],
    output_modalities: [...(f.output_modalities ?? []), ...(f.decisions ? ["decisions"] : [])],
    context_limit: num(f.context_limit),
    output_limit: num(f.output_limit),
    input_price: f.input_price ?? "",
    output_price: f.output_price ?? "",
    cache_read_price: f.cache_read_price ?? "",
    cache_write_price: f.cache_write_price ?? "",
    cache_write_1h_price: f.cache_write_1h_price ?? "",
    search_price: searchPriceOf(f.unit_prices),
    price_tiers: f.price_tiers ?? [],
    currency: f.currency ?? USD,
    egress_dialect: f.egress_dialect ?? "",
    tool_call: !!f.tool_call,
    reasoning: !!f.reasoning,
    structured_output: !!f.structured_output,
    temperature: !!f.temperature,
    adaptive_thinking: !!f.adaptive_thinking,
    thinking_binding: !!f.thinking_binding,
    forced_tool_choice: f.forced_tool_choice !== false,
    efforts: f.efforts ?? [],
    timeout_seconds: num(f.timeout_seconds),
    upstream_model: f.upstream_model ?? "",
    decision_limits: f.decisions ?? null,
  };
}

// The same decisions object however it was written: its keys in one order, `only` left out when false.
export function decisionsOf(d: DecisionFields | null | undefined): DecisionFields | null {
  if (!d) return null;
  const out: DecisionFields = {};
  if (d.only) out.only = true;
  if (d.question_types) out.question_types = d.question_types;
  for (const key of ["max_questions", "max_options", "max_levels", "max_images"] as const) {
    const v = d[key];
    if (v !== null && v !== undefined) out[key] = v;
  }
  return out;
}

const decides = (d: FieldDraft) => d.output_modalities.includes("decisions");
const decidesOnly = (d: FieldDraft) => decides(d) && !d.output_modalities.some((m) => m !== "decisions");

function fieldsOf(d: FieldDraft, dialects: readonly string[]): Fields {
  const int = (v: string) => (v.trim() === "" ? null : Number(v));
  const text = (v: string) => (v.trim() === "" ? null : v.trim());
  return {
    display_name: text(d.display_name),
    input_modalities: d.input_modalities,
    output_modalities: d.output_modalities.filter((m) => m !== "decisions"),
    context_limit: int(d.context_limit),
    output_limit: int(d.output_limit),
    input_price: text(d.input_price),
    output_price: text(d.output_price),
    cache_read_price: text(d.cache_read_price),
    cache_write_price: text(d.cache_write_price),
    cache_write_1h_price: text(d.cache_write_1h_price),
    unit_prices: d.search_price.trim() ? withSearchPrice([], d.search_price) : null,
    currency: d.currency === USD ? null : d.currency,
    egress_dialect: text(d.egress_dialect),
    tool_call: d.tool_call,
    reasoning: d.reasoning,
    structured_output: d.structured_output,
    temperature: d.temperature,
    adaptive_thinking: adaptiveThinking(dialects) ? d.adaptive_thinking : null,
    thinking_binding: adaptiveThinking(dialects) ? d.thinking_binding : null,
    forced_tool_choice: d.forced_tool_choice,
    efforts: d.efforts,
    timeout_seconds: int(d.timeout_seconds),
    upstream_model: text(d.upstream_model),
    decisions: decides(d) ? decisionsOf({ ...d.decision_limits, only: decidesOnly(d) }) : null,
  };
}

const same = (a: unknown, b: unknown) => JSON.stringify(a ?? null) === JSON.stringify(b ?? null);
const samePrice = (a: string | null | undefined, b: string | null | undefined) => (a && b ? Number(a) === Number(b) : same(a || null, b || null));
const TOKEN_PRICES = ["input_price", "output_price", "cache_read_price", "cache_write_price", "cache_write_1h_price"] as const;
const EDITED_PRICES = [...TOKEN_PRICES, "search_price"] as const;
const PRICES = new Set<string>(TOKEN_PRICES);
const asBool = (v: unknown) => !!v;
const BOOLS = new Set(["tool_call", "reasoning", "structured_output", "temperature", "adaptive_thinking", "thinking_binding"]);
const accepts = (v: unknown) => v !== false;
const ACCEPTED_UNLESS_FALSE = new Set(["forced_tool_choice"]);
const asList = (v: unknown) => (Array.isArray(v) ? [...(v as string[])].sort() : []);
const LISTS = new Set(["input_modalities", "output_modalities", "efforts"]);

function sameValue(key: string, v: unknown, b: unknown): boolean {
  if (key === "decisions") return same(decisionsOf(v as DecisionFields | null), decisionsOf(b as DecisionFields | null));
  if (PRICES.has(key)) return samePrice(v as string | null, b as string | null);
  if (key === "unit_prices") return samePrice(searchPriceOf(v as Fields["unit_prices"]), searchPriceOf(b as Fields["unit_prices"]));
  if (BOOLS.has(key)) return asBool(v) === asBool(b);
  if (ACCEPTED_UNLESS_FALSE.has(key)) return accepts(v) === accepts(b);
  if (LISTS.has(key)) return same(asList(v), asList(b));
  return same(v, b);
}

/** The editor's first draft: in the organization's currency when the install has its rate, so prices read as everywhere else. */
export function startDraft(f: Fields, code: string, rates: ExchangeRates | undefined): FieldDraft {
  const d = draftFrom(f);
  if (f.currency || code === USD || !rates?.rates.some((r) => r.currency === code)) return d;
  return inCurrency(d, code, rates);
}

// Prices the editor only showed in another currency stay as they were: saving them converted would pin KPMR's prices.
function untouched(d: FieldDraft, base: Fields, start: FieldDraft | undefined): FieldDraft {
  if (!start || start.currency === (base.currency ?? USD) || d.currency !== start.currency || EDITED_PRICES.some((k) => d[k] !== start[k])) return d;
  const original = draftFrom(base);
  return {
    ...d,
    currency: original.currency,
    price_tiers: d.price_tiers.length ? original.price_tiers : [],
    ...Object.fromEntries(EDITED_PRICES.map((k) => [k, original[k]])),
  };
}

export function changedFields(draft: FieldDraft, base: Fields, dialects: readonly string[], start?: FieldDraft): Partial<Fields> {
  const d = untouched(draft, base, start);
  const next = fieldsOf(d, dialects);
  // Prices in another currency than the saved ones are all sent again, in the new currency.
  const recurrency = d.currency !== (base.currency ?? USD);
  // Searches are billed beside the tokens: token prices nobody touched, only shown converted, stay KPMR's when the price per search changes.
  const tokensShown = !!start && d.currency === start.currency && TOKEN_PRICES.every((k) => d[k] === start[k]);
  const out: Record<string, unknown> = {};
  for (const [k, v] of Object.entries(next)) {
    if (recurrency && tokensShown && PRICES.has(k)) continue;
    if ((recurrency && (k === "currency" || k === "unit_prices" || PRICES.has(k))) || !sameValue(k, v, base[k as keyof Fields])) out[k] = v;
  }
  return out as Partial<Fields>;
}

/** Every value of a draft. `base` and `start`, what it was filled with, keep prices nobody touched in their own currency. */
export function allFields(draft: FieldDraft, dialects: readonly string[], base: Fields = {}, start?: FieldDraft): Partial<Fields> {
  const d = untouched(draft, base, start);
  const unset = (k: string, v: unknown) => v === null || (Array.isArray(v) && v.length === 0) || (ACCEPTED_UNLESS_FALSE.has(k) && v === true);
  const fields = { ...fieldsOf(d, dialects), price_tiers: d.price_tiers };
  return Object.fromEntries(Object.entries(fields).filter(([k, v]) => !unset(k, v))) as Partial<Fields>;
}

/** What the editor starts from: the values in use, and the prices as entered when they are in another currency. */
export function editBase(inUse: Fields, overrides: Fields): Fields {
  const code = overrides.currency;
  if (!code) return inUse;
  return { ...inUse, ...Object.fromEntries([...TOKEN_PRICES, "unit_prices" as const].map((k) => [k, overrides[k] ?? null])), currency: code };
}

export function draftProblem(d: FieldDraft, custom: boolean): string | null {
  const price = (v: string) => v.trim() === "" || (/^\d+(\.\d+)?$/.test(v.trim()) && Number.isFinite(Number(v)));
  const whole = (v: string) => v.trim() === "" || /^\d+$/.test(v.trim());
  if (!EDITED_PRICES.every((k) => price(d[k]))) return t("models.problem.price", "Prices are decimal amounts, like 3.00.");
  if (![d.context_limit, d.output_limit, d.timeout_seconds].every(whole)) return t("models.problem.whole", "Limits and the timeout are whole numbers.");
  if (/\s/.test(d.upstream_model.trim())) return t("models.problem.upstreamModel", "The provider model ID can't contain spaces.");
  if (custom && decidesOnly(d)) {
    if (!d.input_modalities.length) return t("models.problem.modalities", "A custom model needs its inputs and outputs.");
    if (!d.input_price) return t("models.problem.decisionPrice", "A custom decision model needs its input price.");
  } else if (custom) {
    if (!d.input_modalities.length || !d.output_modalities.length) return t("models.problem.modalities", "A custom model needs its inputs and outputs.");
    const embeds = d.egress_dialect === "openai_embeddings" || d.egress_dialect === "gemini_embeddings";
    if (d.output_modalities.includes("embedding") && d.egress_dialect && !embeds)
      return t("models.problem.embeddingsFormat", "An embeddings model needs an embeddings format, such as OpenAI Embeddings.");
    if (embeds && !d.context_limit) return t("models.problem.contextLimit", "A custom embeddings model needs its context limit.");
    if (!embeds && (!d.context_limit || !d.output_limit)) return t("models.problem.limits", "A custom model needs its context and output limits.");
    if (!d.input_price || !d.output_price) return t("models.problem.prices", "A custom model needs its input and output prices.");
    if (!d.egress_dialect) return t("models.problem.format", "A custom model needs the format Kaeso sends it.");
  }
  return null;
}

export function ModelForm({
  value,
  onChange,
  dialects,
  orgCurrency,
  overrideNote = true,
  prices: withPrices = true,
  listed,
}: {
  value: FieldDraft;
  onChange: (d: FieldDraft) => void;
  dialects: readonly string[];
  /** The currency the organization shows money in, which a price in another currency is also shown in. */
  orgCurrency: string;
  overrideNote?: boolean;
  /** Whether it edits prices; a model in the catalogue gets its prices under Models › Prices. */
  prices?: boolean;
  /** What a custom provider's own list gave: a field says so for as long as it holds that value. */
  listed?: ListedValues | undefined;
}) {
  const set = (patch: Partial<FieldDraft>) => onChange({ ...value, ...patch });
  const rates = useQuery(exchangeRatesQuery).data;
  const fromList = (key: "context_limit" | "output_limit" | (typeof EDITED_PRICES)[number]) =>
    listed?.names.includes(key === "search_price" ? "unit_prices" : key) &&
    value[key] !== "" &&
    value[key] === inCurrency(listed.start, value.currency, rates)[key]
      ? t("models.fromList", "From {provider}'s list", { provider: listed.provider })
      : undefined;
  const price = (key: (typeof EDITED_PRICES)[number], label: string, unit = t("models.unit.perMillionTokens", "per M tokens")) => (
    <NumberInput
      loneMark="decimal"
      label={label}
      value={value[key]}
      onValueChange={(v) => set({ [key]: v })}
      hideStepper
      min="0"
      step="0.01"
      prefix={currencySymbol(value.currency)}
      unit={unit}
      description={[fromList(key), inOrgCurrency(value[key], value.currency, orgCurrency, rates)].filter(Boolean).join(" · ") || undefined}
    />
  );
  return (
    <div className="flex flex-col gap-16">
      <Input
        label={t("models.field.displayName", "Display name")}
        value={value.display_name}
        onChange={(e) => set({ display_name: e.target.value })}
        maxLength={200}
      />
      <div className="grid grid-cols-2 gap-16">
        <Field label={t("models.field.inputs", "Inputs")}>
          <CheckboxGroup value={value.input_modalities} onValueChange={(v) => set({ input_modalities: v })}>
            {INPUTS.map((m) => (
              <Checkbox key={m} value={m} label={modalityLabel(m)} />
            ))}
          </CheckboxGroup>
        </Field>
        <Field label={t("models.field.outputs", "Outputs")}>
          <CheckboxGroup value={value.output_modalities} onValueChange={(v) => set({ output_modalities: v })}>
            {OUTPUTS.map((m) => (
              <Checkbox key={m} value={m} label={modalityLabel(m)} />
            ))}
          </CheckboxGroup>
        </Field>
      </div>
      <div className="grid grid-cols-1 gap-16 sm:grid-cols-2">
        <NumberInput
          loneMark="thousands"
          label={t("models.field.context", "Context")}
          value={value.context_limit}
          onValueChange={(v) => set({ context_limit: v })}
          hideStepper
          min="0"
          step="1000"
          unit={t("models.unit.tokens", "tokens")}
          description={fromList("context_limit")}
        />
        <NumberInput
          loneMark="thousands"
          label={t("models.field.outputLimit", "Output limit")}
          value={value.output_limit}
          onValueChange={(v) => set({ output_limit: v })}
          hideStepper
          min="0"
          step="1000"
          unit={t("models.unit.tokens", "tokens")}
          description={fromList("output_limit")}
        />
      </div>
      {withPrices && (
        <>
          <CurrencyField value={value.currency} rates={rates} onChange={(currency) => onChange(inCurrency(value, currency, rates))} />
          <div className="grid grid-cols-1 gap-16 sm:grid-cols-2">
            {price("input_price", t("models.field.inputPrice", "Input price"))}
            {price("output_price", t("models.field.outputPrice", "Output price"))}
            {price("cache_read_price", t("models.field.cacheReadPrice", "Cache read price"))}
            {price("cache_write_price", t("models.field.cacheWritePrice", "Cache write price"))}
            {price("cache_write_1h_price", t("models.field.cacheWrite1hPrice", "1-hour cache write price"))}
            {(maySearch(value) || value.search_price) && price("search_price", searchPriceLabel(), perSearch())}
          </div>
          {listed && listed.start.price_tiers.length > 0 && (
            <Checkbox
              label={t("models.longPrompts", "Long prompts cost more")}
              description={longPromptLabels(inCurrency(listed.start, value.currency, rates)).join(" · ")}
              checked={value.price_tiers.length > 0}
              onCheckedChange={(on) => set({ price_tiers: on ? inCurrency(listed.start, value.currency, rates).price_tiers : [] })}
            />
          )}
        </>
      )}
      <Select
        label={t("models.field.sendsAs", "Sends as")}
        description={t("models.sendsAsHint", "The format Kaeso sends to the provider.")}
        fullWidth
        placeholder={t("models.chooseFormat", "Choose a format")}
        value={value.egress_dialect || null}
        onValueChange={(v) => set({ egress_dialect: v })}
        options={dialects.map((d) => ({ value: d, label: dialectLabel(d) }))}
      />
      <Input
        label={t("models.field.upstreamModel", "Provider model ID")}
        description={t(
          "models.upstreamModelHint",
          "The ID the provider gets instead of the model's, such as an Azure deployment name. Empty sends the model's ID.",
        )}
        value={value.upstream_model}
        onChange={(e) => set({ upstream_model: e.target.value })}
        maxLength={256}
        autoComplete="off"
        spellCheck={false}
      />
      <div className="flex flex-col gap-12">
        <Switch label={t("models.cap.tools", "Tool calling")} checked={value.tool_call} onCheckedChange={(tool_call) => set({ tool_call })} />
        <Switch label={t("models.cap.reasoning", "Reasoning")} checked={value.reasoning} onCheckedChange={(reasoning) => set({ reasoning })} />
        <Switch
          label={t("models.cap.structuredOutput", "Structured output")}
          checked={value.structured_output}
          onCheckedChange={(structured_output) => set({ structured_output })}
        />
        <Switch
          label={t("models.acceptsTemperature", "Accepts temperature")}
          checked={value.temperature}
          onCheckedChange={(temperature) => set({ temperature })}
        />
        {adaptiveThinking(dialects) && (
          <Switch
            label={t("models.field.adaptiveThinking", "Adaptive thinking")}
            checked={value.adaptive_thinking}
            onCheckedChange={(adaptive_thinking) => set({ adaptive_thinking })}
          />
        )}
        {adaptiveThinking(dialects) && (
          <Switch
            label={t("models.field.thinkingBinding", "Thinking binding")}
            description={t("models.thinkingBindingHint", "Replayed thinking must come from the same conversation.")}
            checked={value.thinking_binding}
            onCheckedChange={(thinking_binding) => set({ thinking_binding })}
          />
        )}
        <Switch
          label={t("models.acceptsForcedToolChoice", "Accepts a forced tool choice")}
          checked={value.forced_tool_choice}
          onCheckedChange={(forced_tool_choice) => set({ forced_tool_choice })}
        />
      </div>
      <Select
        label={t("models.effortLevels", "Effort levels")}
        description={t("models.effortLevelsHint", "The levels requests may send; none means the model takes no effort setting.")}
        multiple
        fullWidth
        placeholder={t("models.noEffortLevels", "No effort levels")}
        value={value.efforts}
        onValueChange={(efforts) => set({ efforts })}
        options={EFFORTS.map((e) => ({ value: e, label: e }))}
      />
      <NumberInput
        loneMark="decimal"
        label={t("models.field.timeout", "Timeout")}
        description={t("models.timeoutHint", "Empty uses the instance's request timeout.")}
        value={value.timeout_seconds}
        onValueChange={(v) => set({ timeout_seconds: v })}
        min="1"
        step="1"
        unit={t("models.unit.seconds", "seconds")}
      />
      {overrideNote && (
        <Text variant="small" tone="secondary">
          {t("models.overrideNote", "Saved values override KPMR for this project only.")}
        </Text>
      )}
    </div>
  );
}

// The shortest price that turns back into the same one, so a currency and back again gives 0.01 and not 0.010000001.
function converted(price: number, factor: number, digits: number): string {
  const written = (n: number) => (price * factor).toFixed(n);
  for (let n = 0; n < digits; n++) if (Number((Number(written(n)) / factor).toFixed(digits)) === price) return written(n);
  return written(digits).replace(/\.?0+$/, "");
}

/** The draft with its prices turned into `to` at the latest rates, so a switch doesn't save dollars as euros. */
export function inCurrency(d: FieldDraft, to: string, rates: ExchangeRates | undefined): FieldDraft {
  const per = (code: string) => (code === USD ? 1 : Number(rates?.rates.find((r) => r.currency === code)?.per_usd ?? NaN));
  const factor = per(to) / per(d.currency);
  const next: FieldDraft = { ...d, currency: to };
  if (factor === 1) return next;
  const convert = (v: string, digits = 6) => (Number.isFinite(factor) && /^\d+(\.\d+)?$/.test(v.trim()) ? converted(Number(v), factor, digits) : v);
  for (const key of TOKEN_PRICES) next[key] = convert(d[key]);
  next.search_price = convert(d.search_price, 9);
  next.price_tiers = d.price_tiers.map((tier) => ({
    ...tier,
    ...Object.fromEntries(Object.entries(tier).flatMap(([k, v]) => (typeof v === "string" ? [[k, convert(v)]] : []))),
  }));
  return next;
}

/** Each price for long prompts of a draft, in the draft's own currency. */
function longPromptLabels(d: FieldDraft): string[] {
  const money = moneyIn(d.currency);
  return d.price_tiers.map((tier) =>
    t("models.priceTier", "Above {context}: {input} / {output}", {
      context: formatContext(tier.context_above),
      input: money.price(tier.input_price ?? d.input_price),
      output: money.price(tier.output_price ?? d.output_price),
    }),
  );
}

/** A price entered in another currency than the organization's, in the organization's at the latest rate. */
export function inOrgCurrency(amount: string, code: string, orgCode: string, rates: ExchangeRates | undefined): string | undefined {
  if (code === orgCode) return undefined;
  const per = (c: string) => (c === USD ? 1 : Number(rates?.rates.find((r) => r.currency === c)?.per_usd ?? NaN));
  if (!rates?.day || !Number.isFinite(per(code)) || !Number.isFinite(per(orgCode)))
    return t("models.noRate", "No exchange rate for this currency yet; requests at these prices show an unknown cost.");
  if (!/^\d+(\.\d+)?$/.test(amount.trim())) return undefined;
  const converted = ((Number(amount) / per(code)) * per(orgCode)).toFixed(9).replace(/0+$/, "").replace(/\.$/, "");
  return t("models.inCurrency", "≈ {price} at the ECB rate of {day}", { price: moneyIn(orgCode).price(converted), day: fullDayLabel(rates.day) });
}

function CurrencyField({ value, rates, onChange }: { value: string; rates: ExchangeRates | undefined; onChange: (code: string) => void }) {
  const codes = [USD, ...(rates?.rates ?? []).map((r) => r.currency).filter((c) => c !== USD)];
  if (!codes.includes(value)) codes.push(value);
  if (codes.length < 2) return null;
  return (
    <Select
      label={t("models.field.currency", "Currency")}
      description={t("models.currencyHint", "The prices below are in it; Kaeso costs requests in USD.")}
      fullWidth
      value={value}
      onValueChange={onChange}
      options={codes.map((code) => ({ value: code, label: code, description: currencyName(code) }))}
    />
  );
}

export function modalityLabel(m: string): string {
  switch (m) {
    case "text":
      return t("models.modality.text", "Text");
    case "image":
      return t("models.modality.image", "Images");
    case "pdf":
      return "PDF";
    case "audio":
      return t("models.modality.audio", "Audio");
    case "video":
      return t("models.modality.video", "Video");
    case "embedding":
      return t("models.modality.embedding", "Embeddings");
    case "decisions":
      return t("models.modality.decisions", "Decisions");
    default:
      return m;
  }
}
