import { forwardRef, useState, type CSSProperties } from "react";
import { cn } from "../../utils/cn.js";
import { lightToo } from "../../utils/light-too.js";
import { lazyModule, useLazyModule } from "../../utils/lazy-module.js";
import { useProviderMarkOf } from "../../utils/provider-marks.js";
import { BRAND_KEYS, BRAND_ROOMS } from "./brand-keys.js";
import type { ProviderMark } from "./provider-marks.js";

/** What a mark stands for: a key's provider, a model's maker, a client Kaeso is added to, a source that reports to Kaeso. */
export type BrandKind = "provider" | "maker" | "client" | "source";

/** An owner's mark: its own file, unchanged, and how it stands on a tile. */
export type BrandMark = Extract<ProviderMark, { image: string }>;

const brands = lazyModule(() => import("./brands.js"), { base: () => import.meta.url });

export const hasBrandMark = (kind: BrandKind, key: string) => BRAND_KEYS[kind].includes(` ${key} `);

export interface FoundBrandMark {
  mark: BrandMark | undefined;
  /** The mark is still on its way: the tile stays empty rather than flash an icon. */
  pending: boolean;
  /** The tile the owner asks for on a page of its own, known before its mark has loaded. */
  room: { width: number; height: number } | undefined;
  /** The table or the picture couldn't load. */
  failed: boolean;
  onError: () => void;
}

/** The owner's mark for a key, which loads the first time a tile wants one. */
export function useBrandMark(kind: BrandKind, key: string | undefined): FoundBrandMark {
  const [failed, setFailed] = useState<string>();
  const markOf = useProviderMarkOf();
  // A provider's tile asks by the provider's id itself; here its key is already the name of a mark.
  const held = (kind === "client" || kind === "source") && key !== undefined && markOf(key) === null;
  const wanted = key !== undefined && !held && failed !== key && hasBrandMark(kind, key);
  const onError = () => setFailed(key);
  const table = useLazyModule(brands, wanted, onError);
  return {
    mark: wanted ? table?.brandMarks()[kind][key] : undefined,
    pending: wanted && !table,
    room: wanted ? BRAND_ROOMS[`${kind} ${key}`] : undefined,
    failed: failed !== undefined && failed === key,
    onError,
  };
}

/** The mark as a tile of `tile` pixels can show it: below the owner's minimum size its site icon, or nothing. */
export const fitting = (mark: BrandMark | undefined, tile: number): BrandMark | undefined =>
  mark?.from === undefined || (mark.from > 0 && tile >= mark.from) ? mark : mark.small;

/** Whether the picture may cover the tile's edge, which is then drawn over it in place of the tile's own ring. */
export const coversEdge = (mark: BrandMark | undefined) => !mark?.alone && (!!mark?.fill || !!mark?.on);

// In forced colors and in print a tile keeps the background its mark is drawn for, and a mark that stands alone gets it there only; without it a dark mark vanishes on black.
const KEEPS_COLORS = { forcedColorAdjust: "none", printColorAdjust: "exact" } as const;

// Contained, because the clear space in a file reaches past the tile and would move the line it stands in and a scroll area's end.
const ALONE = "contain-layout forced-colors:bg-raised print:bg-raised";

/** What a mark needs of its tile: a theme of its own where only that background shows it, the tile's corners where it fills it, and no tile where it stands alone. */
export const tileFor = (mark: BrandMark | undefined) => ({
  ...(mark?.on ? { "data-theme": mark.on } : {}),
  ...(mark ? { style: KEEPS_COLORS } : {}),
  className: coversEdge(mark) ? "relative overflow-hidden bg-raised" : mark?.alone ? ALONE : "bg-raised shadow-ring",
});

// Whole pixels on both sides of the middle, so an edge falls on the screen's grid.
const even = (n: number) => 2 * Math.round(n / 2);

const DARK_ONLY = "theme-dark-only";
const WHOLE = [100, 100] as const;
const USUAL = [68, 68] as const;

interface BrandPictureProps {
  mark: BrandMark;
  /** The tile's size in pixels. */
  tile: number;
  /** The picture's height, on a tile with the clear space its owner asks for. */
  height?: number | undefined;
  onError: () => void;
}

/** An owner's picture on a tile. The name stands beside it or labels the tile, so the picture itself is silent. */
export const BrandPicture = forwardRef<HTMLImageElement, BrandPictureProps>(function BrandPicture({ mark, tile, height, onError }, ref) {
  const styleOf = ([w, h, right, down]: NonNullable<BrandMark["size"]>) => {
    if (height) return { height };
    const move = right || down ? { translate: `${((right ?? 0) * tile) / 100}px ${((down ?? 0) * tile) / 100}px` } : {};
    return { width: even((tile * w) / 100), height: even((tile * h) / 100), ...move };
  };
  const size = mark.fill ? WHOLE : (mark.size ?? USUAL);
  const behind = (color: string | undefined) => (color ? { backgroundColor: color } : {});
  const picture = (src: string, style: CSSProperties, only?: string | undefined) => (
    // A new element for a new picture: the old one would stand beside the new name until the new one has loaded.
    <img
      key={src}
      ref={ref}
      src={src}
      alt=""
      aria-hidden
      draggable={false}
      loading="lazy"
      decoding="sync"
      onError={onError}
      onLoad={only === DARK_ONLY ? (e) => lightToo(e.currentTarget) : undefined}
      style={style}
      className={cn("max-w-none shrink-0 object-contain", only)}
    />
  );
  return (
    <>
      {picture(mark.image, { ...styleOf(size), ...behind(mark.behind) }, mark.dark && "theme-light-only")}
      {mark.dark && picture(mark.dark, { ...styleOf(mark.darkSize ?? size), ...behind(mark.darkBehind) }, DARK_ONLY)}
      {coversEdge(mark) && <span className="absolute inset-0" style={{ borderRadius: "inherit", boxShadow: "inset 0 0 0 1px var(--k-mark-edge)" }} />}
    </>
  );
});
BrandPicture.displayName = "BrandPicture";
