import { forwardRef } from "react";
import { icons } from "../../icons/vocabulary.js";
import type { IconData } from "../icon/icon.js";
import { fitting, hasBrandMark, useBrandMark } from "./brand-mark.js";
import { MARK_TILE, MarkTile } from "./mark-tile.js";
import { SOURCE_MARK_LOOKS, SOURCE_MARKS } from "./source-marks.js";

export { SOURCE_MARK_LOOKS, SOURCE_MARKS };

/** The tile is a provider tile, in the same four sizes. */
export const KAESO_SOURCE_BADGE_VARIANTS = {
  size: {
    sm: { classes: MARK_TILE.sm.classes, description: "16px, inside table cells" },
    md: { classes: MARK_TILE.md.classes, description: "20px (default)" },
    lg: { classes: MARK_TILE.lg.classes, description: "28px" },
    xl: { classes: MARK_TILE.xl.classes, description: "40px: a source's own page" },
  },
} as const;
export const KAESO_SOURCE_BADGE_DEFAULT_VARIANTS = { size: "md" } as const;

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

const SOURCE_ICONS: Readonly<Record<string, IconData>> = {
  litellm: icons.gateway,
  openrouter: icons.gateway,
  http: icons.api,
};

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
  const { mark, pending, onError } = useBrandMark(hasBrandMark("source", kind) ? "source" : "client", kind);
  return (
    <MarkTile
      ref={ref}
      size={size}
      label={label}
      name={withName ? label : undefined}
      decorative={decorative}
      mark={fitting(mark, MARK_TILE[size].px)}
      pending={pending}
      icon={SOURCE_ICONS[kind] ?? icons.source}
      onError={onError}
      source={kind}
      className={className}
    />
  );
});
SourceBadge.displayName = "SourceBadge";
