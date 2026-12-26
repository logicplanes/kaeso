import { forwardRef, useId, useState } from "react";
import { cn } from "../../utils/cn.js";
import { icons } from "../../icons/vocabulary.js";
import { Icon, type IconData } from "../icon/icon.js";
import { Tooltip } from "../tooltip/tooltip.js";
import { Badge } from "../badge/badge.js";
import { CopyButton } from "../copy-button/copy-button.js";
import { PROVIDER_MARKS, type ProviderMark } from "./provider-marks.js";
import { modelMaker } from "./model-makers.js";
import { VENDOR_MARK_KEYS } from "./vendor-mark-keys.js";
import { lazyModule, useLazyModule } from "../../utils/lazy-module.js";
import { useProviderMarkOf } from "../../utils/provider-marks.js";
import { useUiText, type UiText } from "../../i18n/context.js";
import { useFormatters } from "../../i18n/formatters.js";

export const KAESO_IDENTITY_VARIANTS = {
  provider: {
    sm: { classes: "size-16 rounded-cell", description: "16px, inside table cells" },
    md: { classes: "size-20 rounded-avatar", description: "20px (default)" },
    lg: { classes: "size-28 rounded-org", description: "28px" },
    xl: { classes: "size-40 rounded-textarea", description: "40px: a list of providers" },
    page: { classes: "size-40 rounded-textarea", description: "40px, or as wide as the owner's clear space asks: a provider's own page or card" },
  },
} as const;
export const KAESO_IDENTITY_DEFAULT_VARIANTS = { provider: "md" } as const;

export const providerName = (id: string, name?: string | undefined) => name?.trim() || id;

const MARK_SIZE = { sm: "size-10", md: "size-12", lg: "size-16", xl: "size-24", page: "size-24" } as const;
// A mark twice as wide as tall looks smaller than the others in the same box, so its box is a step larger.
const WIDE_MARK_SIZE = { sm: "size-12", md: "size-16", lg: "size-20", xl: "size-28", page: "size-28" } as const;

/** A mark's glyph on its canvas: one path in the tile's colour, coloured parts, or the owner's picture. */
export const MarkGlyph = forwardRef<SVGSVGElement, { mark: ProviderMark; className: string }>(function MarkGlyph({ mark, className }, ref) {
  // useId's characters aren't all valid in a url(#…) reference.
  const uid = useId().replace(/[^\w-]/g, "");
  return (
    <svg ref={ref} viewBox={mark.viewBox ?? "0 0 24 24"} fill="currentColor" fillRule="evenodd" aria-hidden focusable="false" className={className}>
      {mark.image ? (
        <image href={mark.image} width="100%" height="100%" />
      ) : mark.parts ? (
        <>
          <defs>
            {mark.parts.map((part, i) =>
              part.gradient ? (
                <linearGradient
                  key={i}
                  id={`${uid}-${i}`}
                  gradientUnits={part.gradient.canvas ? "userSpaceOnUse" : undefined}
                  gradientTransform={part.gradient.transform}
                  x1={part.gradient.x1}
                  y1={part.gradient.y1}
                  x2={part.gradient.x2}
                  y2={part.gradient.y2}
                >
                  {part.gradient.stops.map((stop) => (
                    <stop key={stop.offset} offset={stop.offset} stopColor="currentColor" className={stop.color} />
                  ))}
                </linearGradient>
              ) : null,
            )}
          </defs>
          {mark.parts.map((part, i) =>
            part.gradient ? <path key={i} d={part.d} fill={`url(#${uid}-${i})`} /> : <path key={i} d={part.d} className={part.color} />,
          )}
        </>
      ) : (
        <path d={mark.d} />
      )}
    </svg>
  );
});
MarkGlyph.displayName = "MarkGlyph";

export interface ProviderTile {
  mark: ProviderMark | undefined;
  /** The tile's accessible name: the provider's, or the model's maker on the provider when the tile shows the maker's mark. */
  label: string;
  /** The maker's mark is still loading: the tile stays empty rather than flash the provider's mark or a letter. */
  pending: boolean;
}

const vendorMarks = lazyModule(() => import("./vendor-marks.js"), { base: () => import.meta.url });
const isVendorMark = (key: string) => VENDOR_MARK_KEYS.has(key);

/**
 * The mark a provider's tile shows and what it is called. Given the `model` a row is about, the tile names the model's
 * maker, read from the model id (`openai.gpt-6.2-astra` on Amazon Bedrock is an OpenAI model on Amazon Bedrock), and shows
 * the maker's mark where Kaeso may show it, else the provider's own.
 */
export function useProviderTile({
  provider,
  name,
  mark: chosen,
  model,
}: {
  provider: string;
  name?: string | undefined;
  mark?: string | null | undefined;
  model?: string | undefined;
}): ProviderTile {
  const t = useUiText();
  const markOf = useProviderMarkOf();
  const [failed, setFailed] = useState(false);
  const own = chosen ?? markOf(provider) ?? provider;
  const found = model ? modelMaker(model) : undefined;
  const maker = found && found.mark !== own ? found : undefined;
  const label = providerName(provider, name);
  // A maker whose mark Kaeso may not show keeps its name; the tile shows the provider's mark.
  const makerMark = maker && (PROVIDER_MARKS[maker.mark] || isVendorMark(maker.mark)) ? maker.mark : undefined;
  const lost = failed && !!makerMark && isVendorMark(makerMark);
  const shown = makerMark && !lost ? makerMark : own;
  const wanted = isVendorMark(shown) && !failed;
  const vendors = useLazyModule(vendorMarks, wanted, () => setFailed(true));
  return {
    mark: PROVIDER_MARKS[shown] ?? vendors?.VENDOR_MARKS[shown],
    label: maker && !lost ? t("providerBadge.makerOnProvider", "{maker} model on {provider}", { maker: maker.name, provider: label }) : label,
    pending: wanted && !vendors,
  };
}

export const ProviderBadge = forwardRef<
  HTMLSpanElement,
  {
    provider: string;
    name?: string | undefined;
    mark?: string | null | undefined;
    model?: string | undefined;
    icon?: IconData | undefined;
    size?: keyof typeof KAESO_IDENTITY_VARIANTS.provider | undefined;
    withName?: boolean | undefined;
    className?: string | undefined;
  }
>(function ProviderBadge({ provider, name, mark: chosen, model, icon, size = "md", withName, className }, ref) {
  const { mark: found, label: tileLabel, pending } = useProviderTile({ provider, name, mark: chosen, model });
  const room = size === "page" ? found?.room : undefined;
  // A mark its owner wants larger than this tile, or with more room around it, isn't shrunk to fit.
  const mark = found?.room && !room ? undefined : found;
  const label = providerName(provider, name);
  const tile = (
    <span
      aria-hidden={withName || undefined}
      {...(!withName ? { role: "img", "aria-label": tileLabel } : {})}
      className={cn(
        "inline-flex shrink-0 items-center justify-center shadow-ring",
        mark ? (mark.color ?? "text-fg") : "text-fg-secondary",
        room ? cn("rounded-textarea", room.ground) : cn("bg-raised", KAESO_IDENTITY_VARIANTS.provider[size].classes),
      )}
      {...(room ? { style: room.tile } : {})}
    >
      {mark ? (
        <MarkGlyph mark={mark} className={room ? "h-24 w-auto" : mark.wide ? WIDE_MARK_SIZE[size] : MARK_SIZE[size]} />
      ) : pending ? null : (
        <Icon icon={icon ?? icons.provider} className={MARK_SIZE[size]} />
      )}
    </span>
  );
  if (!withName)
    return (
      <span ref={ref} className={cn("inline-flex", className)}>
        {tile}
      </span>
    );
  return (
    <span ref={ref} className={cn("inline-flex max-w-full min-w-0 items-center gap-8 text-body text-fg", className)}>
      {tile}
      <span className="min-w-0 truncate">{label}</span>
    </span>
  );
});
ProviderBadge.displayName = "ProviderBadge";

// Beside a model's name a tile stands for the maker or the provider, which the row may not write out, so a tooltip names it.
function NamedTile({ provider, name, model }: { provider: string; name: string | undefined; model: string }) {
  const { label } = useProviderTile({ provider, name, model });
  return (
    <Tooltip content={label}>
      <span className="flex shrink-0">
        <ProviderBadge provider={provider} name={name} model={model} />
      </span>
    </Tooltip>
  );
}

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

export interface ModelLabelProps {
  provider: string;
  providerName?: string | undefined;
  model: string;
  name?: string | undefined;
  capabilities?: Capability[] | undefined;
  mark?: boolean | undefined;
  stacked?: boolean | undefined;
  wrap?: boolean | undefined;
  className?: string | undefined;
}

export const ModelLabel = forwardRef<HTMLSpanElement, ModelLabelProps>(function ModelLabel(
  { provider, providerName: providerDisplayName, model, name, capabilities = [], mark = true, stacked = false, wrap = false, className },
  ref,
) {
  return (
    <span ref={ref} className={cn("inline-flex max-w-full min-w-0 items-center gap-8", className)}>
      {mark && <NamedTile provider={provider} name={providerDisplayName} model={model} />}
      {wrap ? (
        // Two lines: the name's, and its id's under it where the name leaves one free. An id alone breaks anywhere, so two hold most.
        <span className="flex min-w-0 flex-col overflow-hidden text-body" style={{ maxHeight: "2lh" }}>
          <span className={cn("line-clamp-2 min-w-0 shrink-0 text-wrap text-fg", name ? "wrap-anywhere" : "mono text-small break-all")}>{name ?? model}</span>
          {name && stacked && <span className="shrink-0 truncate mono text-caption text-fg-secondary">{model}</span>}
        </span>
      ) : name && stacked ? (
        <span className="flex min-w-0 flex-col">
          <span className="truncate text-body text-fg">{name}</span>
          <span className="truncate mono text-caption text-fg-secondary">{model}</span>
        </span>
      ) : name ? (
        <>
          <span className="min-w-0 truncate text-body text-fg">{name}</span>
          <span className="flex h-20 min-w-0 flex-1 basis-0 flex-wrap content-start items-center overflow-hidden">
            <span aria-hidden className="h-20 w-0" />
            <span className={cn("flex-1 truncate mono text-small text-fg-secondary", model.length <= SHORT_ID ? "min-w-max" : "min-w-96")}>{model}</span>
          </span>
        </>
      ) : (
        <span className="min-w-0 truncate mono text-small text-fg">{model}</span>
      )}
      {capabilities.length > 0 && <CapabilityIcons capabilities={capabilities} className="hidden sm:flex" />}
    </span>
  );
});
ModelLabel.displayName = "ModelLabel";

export const CapabilityIcons = forwardRef<HTMLSpanElement, { capabilities: Capability[]; className?: string | undefined }>(function CapabilityIcons(
  { capabilities, className },
  ref,
) {
  const t = useUiText();
  const capLabel = capabilityLabels(t);
  if (capabilities.length === 0) return null;
  return (
    <span
      ref={ref}
      role="img"
      className={cn("flex shrink-0 items-center gap-2", className)}
      aria-label={t("modelLabel.capabilities", "Capabilities: {list}", {
        list: capabilities.map((c) => capLabel[c]).join(t("modelLabel.listSeparator", ", ")),
      })}
    >
      {capabilities.map((c) => (
        <Tooltip key={c} content={capLabel[c]}>
          <span className="inline-flex size-20 items-center justify-center rounded-pill text-fg-tertiary hover:text-fg">
            <Icon icon={CAP_ICON[c]} size="xs" />
          </span>
        </Tooltip>
      ))}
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
  const start = /^sk-kso-/.exec(redacted)?.[0] ?? "";
  return (
    <span ref={ref} className={cn("group/key inline-flex max-w-full min-w-0 items-center gap-8", className)}>
      <span className={cn("min-w-0 truncate mono text-small key-whole", state === "active" ? "text-fg" : "text-fg-secondary")}>
        {start && <span className="key-start">{start}</span>}
        {redacted.slice(start.length)}
      </span>
      {stateBadge && state !== "active" && <Badge tone={KEY_TONE[state] === "warning" ? "warning" : "neutral"}>{stateLabels(t)[state]}</Badge>}
      {access && <Badge tone="outline">{accessLabels(t)[access]}</Badge>}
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
  const color = { danger: "text-danger-text", warning: "text-warning-text", neutral: code >= 200 && code < 300 ? "text-fg" : "text-fg-secondary" }[tone];
  const tooltip = !showText && !!text;
  const el = (
    <span
      ref={ref}
      tabIndex={tooltip ? 0 : undefined}
      data-force={force}
      className={cn("inline-flex items-center gap-6", tooltip && "rounded-code focus-ring", className)}
    >
      <span className={cn("mono text-small font-medium tabular", color)}>{code}</span>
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
        {ratio > 0 && <span className="h-full rounded-l-pill bg-viz-1" style={{ width: `${ratio * 100}%` }} />}
        {ratio < 1 && <span className="h-full flex-1 rounded-r-pill bg-fill-3" />}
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
