import type { Capability } from "@logicplanes/kaeso-ui";
import { formatContext, formatNumber } from "@logicplanes/kaeso-ui/format";
import type { CatalogueModelView, DecisionFields, Fields } from "~/api/generated/types";
import type { Prices } from "~/format/prices";
import { t } from "~/i18n";

export function capabilities(f: Fields): Capability[] {
  const out: Capability[] = [];
  if (f.tool_call) out.push("tools");
  if (f.reasoning) out.push("reasoning");
  if (f.structured_output) out.push("structuredOutput");
  if (f.input_modalities?.includes("image")) out.push("vision");
  if (f.input_modalities?.includes("pdf")) out.push("pdf");
  return out;
}

export function capabilityOptions(): { value: Capability; label: string }[] {
  return [
    { value: "tools", label: t("models.cap.tools", "Tool calling") },
    { value: "reasoning", label: t("models.cap.reasoning", "Reasoning") },
    { value: "structuredOutput", label: t("models.cap.structuredOutput", "Structured output") },
    { value: "vision", label: t("models.cap.vision", "Image input") },
    { value: "pdf", label: t("models.cap.pdf", "PDF input") },
  ];
}

export function contextLabel(tokens: number | null | undefined): string {
  return tokens ? formatContext(tokens) : "—";
}

/** Whether every price a model names is 0, and it names one; a model without prices costs an unknown amount. */
export function isFree(f: Fields): boolean {
  const own = Object.entries(f).filter(([key]) => key.endsWith("_price"));
  const tiers = (f.price_tiers ?? []).flatMap((tier) => Object.entries(tier).filter(([key]) => key.endsWith("_price")));
  const named = [...own, ...tiers].map(([, value]) => value).concat((f.unit_prices ?? []).map((u) => u.usd));
  const known = named.filter((value) => value !== null && value !== undefined);
  return known.length > 0 && known.every((value) => Number(value) === 0);
}

export const freeLabel = () => t("models.free", "Free");

export function priceLabel(f: Pick<Fields, "input_price" | "output_price">, prices: Prices, free: boolean): string {
  if (free) return freeLabel();
  if (!f.input_price && !f.output_price) return "—";
  const short = (v: string | null | undefined) => (v ? prices.short(v) : "—");
  if (f.input_price && f.output_price && Number(f.output_price) === 0) return short(f.input_price);
  return `${short(f.input_price)} / ${short(f.output_price)}`;
}

export function tierLabels(f: Fields, prices: Prices): string[] {
  const price = (v: string | null | undefined) => (v ? prices.price(v) : "—");
  return (f.price_tiers ?? []).map((tier) =>
    t("models.priceTier", "Above {context}: {input} / {output}", {
      context: formatContext(tier.context_above),
      input: price(tier.input_price ?? f.input_price),
      output: price(tier.output_price ?? f.output_price),
    }),
  );
}

export function unitPriceLabels(f: Fields, prices: Prices): string[] {
  return (f.unit_prices ?? []).map((u) => {
    const units: Record<string, () => string> = {
      image: () => t("models.unit.image", "image"),
      megapixel: () => t("models.unit.megapixel", "megapixel"),
      second: () => t("models.unit.second", "second"),
      minute: () => t("models.unit.minute", "minute"),
      hour: () => t("models.unit.hour", "hour"),
      million_characters: () => t("models.unit.millionCharacters", "million characters"),
      video: () => t("models.unit.video", "video"),
      million_video_tokens: () => t("models.unit.millionVideoTokens", "million video tokens"),
    };
    const unit = units[u.per]?.() ?? u.per;
    const sides: Record<string, () => string> = {
      input: () => t("models.unit.input", "input"),
      output: () => t("models.unit.output", "output"),
      session: () => t("models.unit.session", "session"),
    };
    const side = sides[u.of]?.() ?? u.of;
    const sound = u.audio === true ? t("models.unit.withSound", "with sound") : u.audio === false ? t("models.unit.withoutSound", "without sound") : undefined;
    const voices =
      u.voice_control === true
        ? t("models.unit.withVoices", "with voice control")
        : u.voice_control === false
          ? t("models.unit.withoutVoices", "without voice control")
          : undefined;
    const video =
      u.input_video === true
        ? t("models.unit.withVideo", "with an input video")
        : u.input_video === false
          ? t("models.unit.withoutVideo", "without an input video")
          : undefined;
    const minimum = u.minimum_seconds ? t("models.unit.minimumSeconds", "at least {seconds} s", { seconds: formatNumber(u.minimum_seconds) }) : undefined;
    const length = u.duration ? t("models.unit.duration", "{seconds} s long", { seconds: formatNumber(u.duration) }) : undefined;
    const pixels = u.max_pixels ? t("models.unit.maxPixels", "up to {megapixels} MP", { megapixels: formatNumber(u.max_pixels / 1_000_000) }) : undefined;
    const longer =
      u.duration_above !== null && u.duration_above !== undefined
        ? t("models.unit.longerThan", "longer than {seconds} s", { seconds: formatNumber(u.duration_above) })
        : undefined;
    const conditions = [u.size, u.quality, u.resolution, u.mode, u.style, length, longer, pixels, sound, voices, video, minimum].filter(
      (c): c is string => !!c,
    );
    const label =
      u.per === "search"
        ? t("models.unitPriceSearch", "{price} per web search", { price: prices.price(u.usd) })
        : u.per === "query"
          ? t("models.unitPriceQuery", "{price} per rerank query", { price: prices.price(u.usd) })
          : t("models.unitPrice", "{price} per {unit} of {side}", { price: prices.price(u.usd), unit, side });
    const shown = conditions.length
      ? t("models.unitPriceConditions", "{price} ({conditions})", { price: label, conditions: conditions.join(t("models.listSeparator", ", ")) })
      : label;
    return u.estimate ? t("models.unitPriceEstimate", "{price}, estimated", { price: shown }) : shown;
  });
}

// Prices live in the project's prices; overrides keep a copy of those in force for earlier releases, which isn't an override.
const PRICE_FIELDS = new Set<string>([
  "currency",
  "input_price",
  "output_price",
  "cache_read_price",
  "cache_write_price",
  "cache_write_1h_price",
  "price_tiers",
  "input_image_price",
  "output_image_price",
  "cache_read_image_price",
  "input_audio_price",
  "output_audio_price",
  "cache_read_audio_price",
  "reasoning_price",
  "unit_prices",
]);

/** The values a project overrides on a model, its prices left out. */
export function overriddenFields(m: CatalogueModelView): string[] {
  return Object.entries(m.overrides)
    .filter(([k, v]) => v !== null && v !== undefined && !PRICE_FIELDS.has(k))
    .map(([k]) => k);
}

export function questionTypeLabel(type: string): string {
  switch (type) {
    case "predicate":
      return t("models.question.predicate", "Yes/no");
    case "choice":
      return t("models.question.choice", "Choice");
    case "score":
      return t("models.question.score", "Score");
    case "box":
      return t("models.question.box", "Box");
    default:
      return type;
  }
}

/** What a decision model answers, as the model sheet lists it: what it does, its question types, then its limits. */
export function decisionLabels(d: DecisionFields): string[] {
  const types = (d.question_types ?? ["predicate", "choice", "score"]).map(questionTypeLabel).join(t("models.listSeparator", ", "));
  const limits = [
    d.max_questions ? t("models.decisions.maxQuestions", "At most {count} questions", { count: formatNumber(d.max_questions) }) : null,
    d.max_options ? t("models.decisions.maxOptions", "At most {count} options per choice", { count: formatNumber(d.max_options) }) : null,
    d.max_levels ? t("models.decisions.maxLevels", "At most {count} levels per score", { count: formatNumber(d.max_levels) }) : null,
    d.max_images ? t("models.decisions.maxImages", "At most {count} images", { count: formatNumber(d.max_images) }) : null,
  ].filter((l): l is string => !!l);
  return [d.only ? t("models.decisions.only", "Decisions only") : t("models.decisions.also", "Decisions and generation"), types, ...limits];
}

export function dialectPill(d: string, decisionsOnly = false): string {
  if (decisionsOnly) return "decisions";
  return (
    {
      openai_responses: "responses",
      openai_chat: "chat",
      anthropic_messages: "messages",
      openai_embeddings: "embeddings",
      gemini: "gemini",
      gemini_embeddings: "embeddings",
      openai_images: "images",
      minimax_images: "images",
      openai_speech: "speech",
      minimax_speech: "speech",
      openai_transcriptions: "transcriptions",
      elevenlabs: "elevenlabs",
      deepgram: "deepgram",
      openai_videos: "videos",
      xai_videos: "videos",
      minimax_videos: "videos",
      zai_videos: "videos",
      openrouter_videos: "videos",
      veo: "videos",
      gemini_interactions: "videos",
      dashscope: "videos",
      openai_decisions: "decisions",
      system_one: "decisions",
      gemini_decisions: "decisions",
      cohere_rerank: "rerank",
      voyage_rerank: "rerank",
      jina_rerank: "rerank",
      bedrock_converse: "converse",
      fal: "fal",
      replicate: "replicate",
      cartesia: "cartesia",
      assemblyai: "assemblyai",
    }[d] ?? d
  );
}

export type FieldKind = "text" | "number" | "price" | "tiers" | "units" | "bool" | "list" | "dialect" | "date" | "decisions";

export function fieldRows(): { key: keyof Fields; label: string; kind: FieldKind }[] {
  return [
    { key: "display_name", label: t("models.field.displayName", "Display name"), kind: "text" },
    { key: "input_modalities", label: t("models.field.inputs", "Inputs"), kind: "list" },
    { key: "output_modalities", label: t("models.field.outputs", "Outputs"), kind: "list" },
    { key: "context_limit", label: t("models.field.context", "Context"), kind: "number" },
    { key: "output_limit", label: t("models.field.outputLimit", "Output limit"), kind: "number" },
    { key: "input_price", label: t("models.field.inputPrice", "Input price"), kind: "price" },
    { key: "output_price", label: t("models.field.outputPrice", "Output price"), kind: "price" },
    { key: "cache_read_price", label: t("models.field.cacheReadPrice", "Cache read price"), kind: "price" },
    { key: "cache_write_price", label: t("models.field.cacheWritePrice", "Cache write price"), kind: "price" },
    { key: "cache_write_1h_price", label: t("models.field.cacheWrite1hPrice", "1-hour cache write price"), kind: "price" },
    { key: "price_tiers", label: t("models.field.priceTiers", "Long-context prices"), kind: "tiers" },
    { key: "input_image_price", label: t("models.field.inputImagePrice", "Image input price"), kind: "price" },
    { key: "output_image_price", label: t("models.field.outputImagePrice", "Image output price"), kind: "price" },
    { key: "cache_read_image_price", label: t("models.field.cacheReadImagePrice", "Image cache read price"), kind: "price" },
    { key: "input_audio_price", label: t("models.field.inputAudioPrice", "Audio input price"), kind: "price" },
    { key: "output_audio_price", label: t("models.field.outputAudioPrice", "Audio output price"), kind: "price" },
    { key: "cache_read_audio_price", label: t("models.field.cacheReadAudioPrice", "Audio cache read price"), kind: "price" },
    { key: "reasoning_price", label: t("models.field.reasoningPrice", "Reasoning price"), kind: "price" },
    { key: "unit_prices", label: t("models.field.unitPrices", "Prices per unit"), kind: "units" },
    { key: "egress_dialect", label: t("models.field.sendsAs", "Sends as"), kind: "dialect" },
    { key: "tool_call", label: t("models.cap.tools", "Tool calling"), kind: "bool" },
    { key: "reasoning", label: t("models.cap.reasoning", "Reasoning"), kind: "bool" },
    { key: "structured_output", label: t("models.cap.structuredOutput", "Structured output"), kind: "bool" },
    { key: "temperature", label: t("models.field.temperature", "Temperature"), kind: "bool" },
    { key: "adaptive_thinking", label: t("models.field.adaptiveThinking", "Adaptive thinking"), kind: "bool" },
    { key: "thinking_binding", label: t("models.field.thinkingBinding", "Thinking binding"), kind: "bool" },
    { key: "forced_tool_choice", label: t("models.field.forcedToolChoice", "Forced tool choice"), kind: "bool" },
    { key: "efforts", label: t("models.field.efforts", "Efforts"), kind: "list" },
    { key: "timeout_seconds", label: t("models.field.timeout", "Timeout"), kind: "number" },
    { key: "upstream_model", label: t("models.field.upstreamModel", "Provider model ID"), kind: "text" },
    { key: "release_date", label: t("models.field.released", "Released"), kind: "date" },
    { key: "decisions", label: t("models.field.decisions", "Decisions"), kind: "decisions" },
  ];
}
