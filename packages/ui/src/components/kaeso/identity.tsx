import { forwardRef } from "react";
import { cn } from "../../utils/cn.js";
import { icons } from "../../icons/vocabulary.js";
import { Icon, type IconData } from "../icon/icon.js";
import { TruncatedText } from "../text/truncated.js";
import { Tooltip } from "../tooltip/tooltip.js";
import { Badge } from "../badge/badge.js";
import { CopyButton } from "../copy-button/copy-button.js";
import { OWN_ICONS } from "./own-drawings.js";
import type { ProviderMark } from "./provider-marks.js";
import { modelMaker } from "./model-makers.js";
import { fitting, hasBrandMark, useBrandMark, type FoundBrandMark } from "./brand-mark.js";
import { MARK_TILE, MarkTile } from "./mark-tile.js";
import { useProviderMarkOf } from "../../utils/provider-marks.js";
import { useUiText, type UiText } from "../../i18n/context.js";
import { useFormatters } from "../../i18n/formatters.js";

export { MarkGlyph } from "./mark-glyph.js";

export const KAESO_PROVIDER_BADGE_VARIANTS = {
  size: {
    sm: { classes: MARK_TILE.sm.classes, description: "16px, inside table cells" },
    md: { classes: MARK_TILE.md.classes, description: "20px (default)" },
    lg: { classes: MARK_TILE.lg.classes, description: "28px" },
    xl: { classes: MARK_TILE.xl.classes, description: "40px: a list of providers" },
    page: { classes: MARK_TILE.page.classes, description: "40px, or as wide as the owner's clear space asks: a provider's own page or card" },
  },
} as const;
export const KAESO_PROVIDER_BADGE_DEFAULT_VARIANTS = { size: "md" } as const;
/** @deprecated `KAESO_PROVIDER_BADGE_VARIANTS` says the same by the prop's name; goes with the next minor release. */
export const KAESO_IDENTITY_VARIANTS = { provider: KAESO_PROVIDER_BADGE_VARIANTS.size } as const;
/** @deprecated `KAESO_PROVIDER_BADGE_DEFAULT_VARIANTS` says the same by the prop's name; goes with the next minor release. */
export const KAESO_IDENTITY_DEFAULT_VARIANTS = { provider: "md" } as const;

export const providerName = (id: string, name?: string | undefined) => name?.trim() || id;

export interface ProviderTile {
  mark: ProviderMark | undefined;
  /** The tile's accessible name: the provider's, or the model's maker on the provider when the tile shows the maker's mark. */
  label: string;
  /** The mark is still loading: the tile stays empty rather than flash another mark or an icon. */
  pending: boolean;
}

function useTile({
  provider,
  name,
  mark: chosen,
  model,
}: {
  provider: string;
  name?: string | undefined;
  mark?: string | null | undefined;
  model?: string | undefined;
}): ProviderTile & { room: FoundBrandMark["room"]; onError: () => void } {
  const t = useUiText();
  const markOf = useProviderMarkOf();
  const named = markOf(provider);
  const held = named === null;
  const own = chosen ?? named ?? provider;
  const found = model ? modelMaker(model) : undefined;
  const maker = found && found.mark !== own ? found : undefined;
  const label = providerName(provider, name);
  // A maker whose mark Kaeso doesn't show keeps its name; the tile shows the provider's mark.
  const makers = useBrandMark(maker && hasBrandMark("maker", maker.mark) ? "maker" : "provider", held ? undefined : maker?.mark);
  const makerDrawing = maker && !held ? OWN_ICONS[maker.mark] : undefined;
  const ofMaker = !!makers.mark || makers.pending || !!makerDrawing;
  const owns = useBrandMark("provider", ofMaker || held ? undefined : own);
  const shown = ofMaker ? makers : owns;
  return {
    mark: shown.pending || held ? undefined : (shown.mark ?? (ofMaker ? makerDrawing : OWN_ICONS[own])),
    label:
      maker && (!makers.failed || makerDrawing)
        ? t("providerBadge.makerOnProvider", "{maker} model on {provider}", { maker: maker.name, provider: label })
        : label,
    pending: shown.pending,
    room: shown.room,
    onError: shown.onError,
  };
}

/**
 * The mark a provider's tile shows and what it is called. Given the `model` a row is about, the tile names the model's
 * maker, read from the model id (`openai.gpt-6.2-astra` on Amazon Bedrock is an OpenAI model on Amazon Bedrock), and shows
 * the maker's mark where Kaeso shows it, else the provider's own.
 */
export function useProviderTile(about: Parameters<typeof useTile>[0]): ProviderTile {
  const { mark, label, pending } = useTile(about);
  return { mark, label, pending };
}

export interface ProviderBadgeProps {
  provider: string;
  name?: string | undefined;
  mark?: string | null | undefined;
  model?: string | undefined;
  icon?: IconData | undefined;
  size?: keyof typeof KAESO_PROVIDER_BADGE_VARIANTS.size | undefined;
  withName?: boolean | undefined;
  decorative?: boolean | undefined;
  className?: string | undefined;
}

export const ProviderBadge = forwardRef<HTMLSpanElement, ProviderBadgeProps>(function ProviderBadge(
  { provider, name, mark: chosen, model, icon, size = "md", withName, decorative, className },
  ref,
) {
  const { mark: found, label, pending, room: asked, onError } = useTile({ provider, name, mark: chosen, model });
  const picture = found?.image === undefined ? undefined : found;
  const room = size === "page" ? picture?.room : undefined;
  return (
    <MarkTile
      ref={ref}
      size={size}
      label={label}
      name={withName ? providerName(provider, name) : undefined}
      decorative={decorative}
      // A mark its owner wants larger than this tile, or with more room around it, isn't shrunk to fit.
      mark={room ? picture : fitting(picture, MARK_TILE[size].px)}
      drawing={found?.d === undefined ? undefined : found}
      pending={pending}
      icon={icon ?? icons.provider}
      space={size === "page" ? (room?.tile ?? asked) : undefined}
      ground={room?.ground}
      height={room && 24}
      onError={onError}
      className={className}
    />
  );
});
ProviderBadge.displayName = "ProviderBadge";

export type Capability = "tools" | "reasoning" | "vision" | "pdf" | "structuredOutput";
const CAP_ICON: Record<Capability, IconData> = {
  tools: icons.tools,
  reasoning: icons.reasoning,
  vision: icons.vision,
  pdf: icons.pdf,
  structuredOutput: icons.structuredOutput,
};
function capabilityLabels(t: UiText): Record<Capability, string> {
  return {
    tools: t("modelLabel.toolCalling", "Tool calling"),
    reasoning: t("modelLabel.reasoning", "Reasoning"),
    vision: t("modelLabel.imageInput", "Image input"),
    pdf: t("modelLabel.pdfInput", "PDF input"),
    structuredOutput: t("modelLabel.structuredOutput", "Structured output"),
  };
}

const SHORT_ID = 14;

const lettersAndDigits = (text: string) => text.toLowerCase().replace(/[^\p{L}\p{N}]/gu, "");
/** Whether a model's id says no more than its name: `gpt-5.4-mini` beside "GPT-5.4 mini". */
const repeatsName = (name: string, model: string) => lettersAndDigits(name) === lettersAndDigits(model);

export interface ModelLabelProps {
  provider: string;
  providerName?: string | undefined;
  model: string;
  name?: string | undefined;
  capabilities?: Capability[] | undefined;
  mark?: boolean | undefined;
  stacked?: boolean | undefined;
  wrap?: boolean | undefined;
  keepId?: boolean | undefined;
  className?: string | undefined;
}

export const ModelLabel = forwardRef<HTMLSpanElement, ModelLabelProps>(function ModelLabel(
  { provider, providerName: providerDisplayName, model, name, capabilities = [], mark = true, stacked = false, wrap = false, keepId = false, className },
  ref,
) {
  const said = !!name && !keepId && repeatsName(name, model);
  const id = name && !said ? model : undefined;
  const under = id !== undefined && stacked && <TruncatedText className="mono text-small font-regular text-fg-secondary">{id}</TruncatedText>;
  return (
    <span ref={ref} className={cn("inline-flex max-w-full min-w-0 items-center gap-8", className)}>
      {mark && <ProviderBadge provider={provider} name={providerDisplayName} model={model} />}
      {wrap ? (
        // Two lines: the name's, and its id's under it where the name leaves one free. An id alone breaks anywhere, so two hold most.
        <span className="flex min-w-0 flex-col overflow-hidden text-body" style={{ maxHeight: "2lh" }}>
          <span className={cn("line-clamp-2 min-w-0 shrink-0 text-wrap text-fg", name ? "wrap-anywhere" : "mono text-small break-all")}>{name ?? model}</span>
          {under}
        </span>
      ) : (
        <span className={cn("flex min-w-0 self-baseline", !name ? "h-20 items-center" : stacked ? "flex-col" : "items-baseline gap-8")}>
          <TruncatedText hint={said ? model : undefined} className={cn("min-w-0 text-fg", name ? "text-body" : "mono text-small")}>
            {name || model}
          </TruncatedText>
          {under}
          {id !== undefined && !stacked && (
            <span className="flex h-18 min-w-0 flex-1 basis-0 flex-wrap content-start items-baseline overflow-hidden mono text-small font-regular text-fg-secondary">
              {/* Holds the line, and its baseline, when the id goes to the next one, out of sight. */}
              <span aria-hidden className="h-18 w-0">
                <br />
              </span>
              <TruncatedText className={cn("flex-1", id.length <= SHORT_ID ? "min-w-max" : "min-w-96")}>{id}</TruncatedText>
            </span>
          )}
        </span>
      )}
      {capabilities.length > 0 && <CapabilityIcons capabilities={capabilities} className="hidden sm:flex" />}
    </span>
  );
});
ModelLabel.displayName = "ModelLabel";

const CAPABILITIES = ["tools", "reasoning", "structuredOutput", "vision", "pdf"] as const satisfies readonly Capability[];

export interface CapabilityIconsProps {
  capabilities: Capability[];
  aligned?: boolean | undefined;
  className?: string | undefined;
}

export const CapabilityIcons = forwardRef<HTMLSpanElement, CapabilityIconsProps>(function CapabilityIcons({ capabilities, aligned, className }, ref) {
  const t = useUiText();
  const capLabel = capabilityLabels(t);
  const none = capabilities.length === 0;
  if (none && !aligned) return null;
  return (
    <span
      ref={ref}
      {...(none
        ? { "aria-hidden": true }
        : {
            role: "img",
            "aria-label": t("modelLabel.capabilities", "Capabilities: {list}", {
              list: capabilities.map((c) => capLabel[c]).join(t("modelLabel.listSeparator", ", ")),
            }),
          })}
      className={cn("flex shrink-0 items-center", !aligned && "gap-2", className)}
    >
      {(aligned ? CAPABILITIES : capabilities).map((c) =>
        capabilities.includes(c) ? (
          <Tooltip key={c} content={capLabel[c]}>
            <span className={cn("inline-flex h-20 items-center justify-center text-fg-secondary hover:text-fg", aligned ? "w-18" : "w-20")}>
              <Icon icon={CAP_ICON[c]} size="xs" />
            </span>
          </Tooltip>
        ) : (
          <span key={c} className="w-18" />
        ),
      )}
    </span>
  );
});
CapabilityIcons.displayName = "CapabilityIcons";

export type KeyState = "active" | "disabled" | "expired" | "archived";
const KEY_TONE: Record<KeyState, "success" | "neutral" | "warning"> = { active: "success", disabled: "neutral", expired: "warning", archived: "neutral" };

export interface KeyDisplayProps {
  redacted: string;
  state?: KeyState | undefined;
  access?: "inference" | "platform" | "both" | undefined;
  copy?: boolean | undefined;
  className?: string | undefined;
  stateBadge?: boolean | undefined;
}

function accessLabels(t: UiText) {
  return {
    inference: t("keyDisplay.inference", "Models"),
    platform: t("keyDisplay.platform", "Platform API"),
    both: t("keyDisplay.inferenceAndPlatform", "Models and Platform API"),
  };
}

function stateLabels(t: UiText): Record<KeyState, string> {
  return {
    active: t("keyDisplay.active", "Active"),
    disabled: t("keyDisplay.disabled", "Disabled"),
    expired: t("keyDisplay.expired", "Expired"),
    archived: t("keyDisplay.archived", "Archived"),
  };
}

export const KAESO_KEY_DISPLAY_VARIANTS = {} as const;
export const KAESO_KEY_DISPLAY_DEFAULT_VARIANTS = {} as const;

export const KeyDisplay = forwardRef<HTMLSpanElement, KeyDisplayProps>(function KeyDisplay(
  { redacted, state = "active", stateBadge = true, access, copy = true, className },
  ref,
) {
  const t = useUiText();
  return (
    <span ref={ref} className={cn("group/key inline-flex max-w-full min-w-0 items-center gap-8", className)}>
      <span className={cn("min-w-0 truncate mono text-small", state === "active" ? "text-fg" : "text-fg-secondary")}>{redacted}</span>
      {stateBadge && state !== "active" && <Badge tone={KEY_TONE[state] === "warning" ? "warning" : "neutral"}>{stateLabels(t)[state]}</Badge>}
      {access && <Badge>{accessLabels(t)[access]}</Badge>}
      {copy && (
        <span className="opacity-0 transition-control group-hover/key:opacity-100 coarse:opacity-100 focus-within:opacity-100">
          <CopyButton value={redacted} size="xs" label={t("keyDisplay.copyRedactedKey", "Copy redacted key")} />
        </span>
      )}
    </span>
  );
});
KeyDisplay.displayName = "KeyDisplay";

const STATUS_CLASS = (code: number) => (code >= 500 ? "danger" : code >= 400 ? "warning" : "neutral") as "danger" | "warning" | "neutral";
function statusTexts(t: UiText): Record<number, string> {
  return {
    200: t("statusCode.ok", "OK"),
    201: t("statusCode.created", "Created"),
    204: t("statusCode.noContent", "No content"),
    400: t("statusCode.badRequest", "Bad request"),
    401: t("statusCode.unauthorized", "Unauthorized"),
    402: t("statusCode.paymentRequired", "Payment required"),
    403: t("statusCode.forbidden", "Forbidden"),
    404: t("statusCode.notFound", "Not found"),
    408: t("statusCode.timeout", "Timeout"),
    409: t("statusCode.conflict", "Conflict"),
    413: t("statusCode.tooLarge", "Too large"),
    422: t("statusCode.unprocessable", "Unprocessable"),
    429: t("statusCode.rateLimited", "Rate limited"),
    499: t("statusCode.clientClosed", "Client closed"),
    500: t("statusCode.serverError", "Server error"),
    502: t("statusCode.badGateway", "Bad gateway"),
    503: t("statusCode.unavailable", "Unavailable"),
    504: t("statusCode.gatewayTimeout", "Gateway timeout"),
    529: t("statusCode.overloaded", "Overloaded"),
  };
}

export const StatusCode = forwardRef<
  HTMLSpanElement,
  { code: number; showText?: boolean | undefined; className?: string | undefined; "data-force"?: string | undefined }
>(function StatusCode({ code, showText, className, "data-force": force }, ref) {
  const t = useUiText();
  const text = statusTexts(t)[code];
  const tone = STATUS_CLASS(code);
  // Most of a list is 200: only what needs a look stands out.
  const color = { danger: "font-medium text-danger-text", warning: "font-medium text-warning-text", neutral: "text-fg-secondary" }[tone];
  const tooltip = !showText && !!text;
  const el = (
    <span
      ref={ref}
      tabIndex={tooltip ? 0 : undefined}
      data-force={force}
      className={cn("inline-flex items-center gap-6", tooltip && "rounded-code focus-ring", className)}
    >
      <span className={cn("mono text-small tabular", color)}>{code}</span>
      {showText && <span className="text-small text-fg-secondary">{text ?? ""}</span>}
      <span className="sr-only">{text ?? ""}</span>
    </span>
  );
  return tooltip ? <Tooltip content={t("statusCode.tooltip", "{code} {text}", { code: String(code), text })}>{el}</Tooltip> : el;
});
StatusCode.displayName = "StatusCode";

export const RequestTimeline = forwardRef<
  HTMLDivElement,
  { ttfbMs: number; totalMs: number; width?: 160 | 240 | "full" | undefined; className?: string | undefined }
>(function RequestTimeline({ ttfbMs, totalMs, width = 240, className }, ref) {
  const t = useUiText();
  const { formatNumber } = useFormatters();
  const ratio = totalMs > 0 ? Math.min(1, ttfbMs / totalMs) : 0;
  const fmt = (ms: number) =>
    ms < 1000 ? `${Math.round(ms)} ms` : `${formatNumber(ms / 1000, { minimumFractionDigits: 1, maximumFractionDigits: 1, useGrouping: false })} s`;
  return (
    <div
      ref={ref}
      className={cn("flex flex-col gap-6", width === "full" ? "w-full" : width === 240 ? "w-240" : "w-160", className)}
      role="img"
      aria-label={t("requestTimeline.label", "Time to first byte {ttfb} of {total} total", { ttfb: fmt(ttfbMs), total: fmt(totalMs) })}
    >
      <div className="flex h-6 w-full gap-2 overflow-hidden rounded-pill">
        {ratio > 0 && <span className="h-full bg-viz-1" style={{ width: `${ratio * 100}%` }} />}
        {ratio < 1 && <span className="h-full flex-1 bg-fill-3" />}
      </div>
      <div className="flex justify-between gap-8 text-caption font-medium text-fg-tertiary">
        <span className="flex min-w-0 flex-col">
          <span className="whitespace-nowrap text-fg-secondary tabular">{fmt(ttfbMs)}</span>
          <span className="wrap-break-word">{t("requestTimeline.firstByte", "First byte")}</span>
        </span>
        <span className="flex min-w-0 flex-col items-end text-right">
          <span className="whitespace-nowrap text-fg-secondary tabular">{fmt(totalMs)}</span>
          <span className="wrap-break-word">{t("requestTimeline.totalTime", "Total")}</span>
        </span>
      </div>
    </div>
  );
});
RequestTimeline.displayName = "RequestTimeline";
