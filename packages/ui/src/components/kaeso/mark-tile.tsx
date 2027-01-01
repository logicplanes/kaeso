import { forwardRef, type CSSProperties } from "react";
import { cn } from "@logicplanes/taso/utils";
import { Icon, type IconData } from "@logicplanes/taso/icon";
import { TruncatedText } from "@logicplanes/taso/parts";
import { Tooltip } from "@logicplanes/taso/tooltip";
import { BrandPicture, tileFor, type BrandMark } from "./brand-mark.js";
import type { ProviderMark } from "./provider-marks.js";

// By name, as a table that reads another table's classes keeps both in every bundle, used or not.
export const TILE_SM = "size-16 rounded-cell";
export const TILE_MD = "size-20 rounded-avatar";
export const TILE_LG = "size-28 rounded-org";
export const TILE_XL = "size-40 rounded-textarea";

export const MARK_TILE = {
  sm: { px: 16, classes: TILE_SM, icon: "size-10" },
  md: { px: 20, classes: TILE_MD, icon: "size-12" },
  lg: { px: 28, classes: TILE_LG, icon: "size-16" },
  xl: { px: 40, classes: TILE_XL, icon: "size-24" },
  page: { px: 40, classes: TILE_XL, icon: "size-24" },
} as const;

export interface MarkTileProps {
  size: keyof typeof MARK_TILE;
  /** What the tile is called where no name stands beside it. */
  label: string;
  /** The name to write beside the tile. */
  name?: string | undefined;
  decorative?: boolean | undefined;
  mark: BrandMark | undefined;
  drawing?: Extract<ProviderMark, { d: string }> | undefined;
  /** The mark is on its way: the tile stays empty. */
  pending: boolean;
  icon: IconData;
  /** The room the owner asks for around its mark, and the picture's height in it. */
  space?: { width: number; height: number } | undefined;
  ground?: string | undefined;
  height?: number | undefined;
  onError: () => void;
  source?: string | undefined;
  className?: string | undefined;
}

/** The one tile every provider, model, client and source stands on, with its name beside it or as its tooltip. */
export const MarkTile = forwardRef<HTMLSpanElement, MarkTileProps>(function MarkTile(
  { size, label, name, decorative, mark, drawing, pending, icon, space, ground, height, onError, source, className },
  ref,
) {
  const { px, classes, icon: glyph } = MARK_TILE[size];
  const { className: own, style, ...theme } = tileFor(mark);
  const silent = decorative || name !== undefined;
  const tile = (
    <span
      {...(name === undefined ? { ref } : {})}
      {...(silent ? { "aria-hidden": true } : { role: "img", "aria-label": label })}
      {...(source ? { "data-source": source } : {})}
      {...theme}
      className={cn(
        "inline-flex shrink-0 items-center justify-center",
        drawing ? drawing.color : "text-fg-secondary",
        space ? cn("rounded-textarea shadow-ring", ground ?? "bg-raised") : cn(classes, own),
        name === undefined && className,
      )}
      style={{ ...style, ...space } as CSSProperties}
    >
      {mark ? (
        <BrandPicture mark={mark} tile={px} height={height} onError={onError} />
      ) : drawing ? (
        <svg viewBox="0 0 24 24" fill="currentColor" fillRule="evenodd" aria-hidden focusable="false" className={glyph}>
          <path d={drawing.d} />
        </svg>
      ) : pending ? null : (
        <Icon icon={icon} className={glyph} />
      )}
    </span>
  );
  if (name === undefined) return silent ? tile : <Tooltip content={label}>{tile}</Tooltip>;
  return (
    <span ref={ref} className={cn("inline-flex max-w-full min-w-0 items-center text-body text-fg", px === 40 ? "gap-12" : "gap-8", className)}>
      {tile}
      {/* The line the name stands on is the whole's: the tile's would be its picture's lower edge, another one for every owner. */}
      <TruncatedText className={cn("min-w-0", px <= 20 && "self-baseline")}>{name}</TruncatedText>
    </span>
  );
});
MarkTile.displayName = "MarkTile";
