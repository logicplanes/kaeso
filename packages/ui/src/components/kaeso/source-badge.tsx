import { forwardRef } from "react";
import { cn } from "../../utils/cn.js";
import { icons } from "../../icons/vocabulary.js";
import { Icon, type IconData } from "../icon/icon.js";
import { BrandPicture, coversEdge, fitting, hasBrandMark, tileFor, useBrandMark } from "./brand-mark.js";
import { SOURCE_MARK_LOOKS, SOURCE_MARKS } from "./source-marks.js";

export { SOURCE_MARK_LOOKS, SOURCE_MARKS };

/** The tile is a provider tile, in the same four sizes. */
export const KAESO_SOURCE_BADGE_VARIANTS = {
  size: {
    sm: { classes: "size-16 rounded-cell", description: "16px, inside table cells" },
    md: { classes: "size-20 rounded-avatar", description: "20px (default)" },
    lg: { classes: "size-28 rounded-org", description: "28px" },
    xl: { classes: "size-40 rounded-textarea", description: "40px: a source's own page" },
  },
} as const;
export const KAESO_SOURCE_BADGE_DEFAULT_VARIANTS = { size: "md" } as const;

const SOURCE_ICONS: Readonly<Record<string, IconData>> = {
  litellm: icons.gateway,
  openrouter: icons.gateway,
  http: icons.api,
};

/** Each kind's product name, which no language translates. */
export const SOURCE_NAMES: Readonly<Record<string, string>> = {
  claude_code: "Claude Code",
  codex: "Codex",
  gemini_cli: "Gemini CLI",
  antigravity: "Antigravity",
  opentelemetry: "OpenTelemetry",
  http: "HTTP",
  litellm: "LiteLLM",
  openrouter: "OpenRouter",
  grok: "Grok Build TUI",
};

const TILE = { sm: 16, md: 20, lg: 28, xl: 40 } as const;
const ICON_SIZE = { sm: "size-10", md: "size-12", lg: "size-16", xl: "size-24" } as const;

export interface SourceBadgeProps {
  /** The source's kind, such as `claude_code`, or a client app's id; one without a mark shows the source icon. */
  kind: string;
  /** The name beside the tile, or the tile's accessible name; the kind's product name by default. */
  name?: string | undefined;
  size?: keyof typeof KAESO_SOURCE_BADGE_VARIANTS.size | undefined;
  /** Shows the name beside the tile. */
  withName?: boolean | undefined;
  /** Hides the tile from assistive technology, where the text beside it already names the client. */
  decorative?: boolean | undefined;
  className?: string | undefined;
}

/** A source's client as a tile the size of a provider's, with its owner's mark or the source icon, and its name beside it. */
export const SourceBadge = forwardRef<HTMLSpanElement, SourceBadgeProps>(function SourceBadge(
  { kind, name, size = "md", withName, decorative, className },
  ref,
) {
  const label = name?.trim() || SOURCE_NAMES[kind] || kind;
  const { mark: found, pending, onError } = useBrandMark(hasBrandMark("source", kind) ? "source" : "client", kind);
  const mark = fitting(found, TILE[size]);
  const { className: corners, ...theme } = tileFor(mark);
  const tile = (
    <span
      aria-hidden={withName || decorative || undefined}
      {...(!withName && !decorative ? { role: "img", "aria-label": label } : {})}
      data-source={kind}
      {...theme}
      className={cn(
        "inline-flex shrink-0 items-center justify-center text-fg",
        !coversEdge(mark) && "shadow-ring",
        "bg-raised",
        KAESO_SOURCE_BADGE_VARIANTS.size[size].classes,
        corners,
      )}
    >
      {mark ? (
        <BrandPicture mark={mark} tile={TILE[size]} onError={onError} />
      ) : pending ? null : (
        <Icon icon={SOURCE_ICONS[kind] ?? icons.source} className={ICON_SIZE[size]} />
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
SourceBadge.displayName = "SourceBadge";
