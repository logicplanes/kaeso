import { createElement, forwardRef, useId, useState, type Ref, type SVGAttributes } from "react";
import { cn } from "../../utils/cn.js";

/**
 * An icon's shapes on a 16px grid, drawn as lines in the text's color: each element's tag, its attributes and its part in the
 * filled form. There a `body` is filled, a `cut` is cut out of the bodies, and a shape without a part stays a line.
 */
export type IconData = readonly (readonly [tag: string, attrs: Readonly<Record<string, string | number | undefined>>, part?: "body" | "cut"])[];

export const KAESO_ICON_VARIANTS = {
  size: {
    xs: { classes: "size-14", description: "14px: in a small mark, in a control of 24px, or after a word" },
    sm: { classes: "size-16", description: "16px: beside text, so nearly everywhere (default)" },
    md: { classes: "size-18", description: "18px: in a control of 40px and in tiles" },
    lg: { classes: "size-20", description: "20px: in a control of 48px, in a phone's menu, and over an empty list" },
    xl: { classes: "size-24", description: "24px: over an empty page" },
  },
} as const;
export const KAESO_ICON_DEFAULT_VARIANTS = { size: "sm" } as const;
export type IconSize = keyof typeof KAESO_ICON_VARIANTS.size;

const PX: Record<IconSize, number> = { xs: 14, sm: 16, md: 18, lg: 20, xl: 24 };
// In grid units, so that every size draws a line of 1.2 to 1.5px: a fixed weight would thin out at 14px and turn heavy at 24px.
const LINE: Record<IconSize, number> = { xs: 1.35, sm: 1.25, md: 1.2, lg: 1.15, xl: 1 };
const HEAVIER = 0.5;

export interface IconProps extends Omit<SVGAttributes<SVGSVGElement>, "children" | "strokeWidth" | "color"> {
  icon: IconData;
  size?: IconSize | undefined;
  filled?: boolean | undefined;
  label?: string | undefined;
}

interface Swap {
  icon: IconData;
  last: IconData | null;
  turn: number;
}

type GlyphProps = Omit<SVGAttributes<SVGSVGElement>, "children" | "strokeWidth" | "color"> & { key?: number | undefined; ref?: Ref<SVGSVGElement> | undefined };

const draw = (shapes: IconData) => shapes.map(([tag, attrs], i) => createElement(tag, { key: i, ...attrs }));
const part = (icon: IconData, name?: "body" | "cut") => icon.filter((shape) => shape[2] === name);

function Filled({ icon }: { icon: IconData }) {
  const id = useId();
  const cut = part(icon, "cut");
  return (
    <>
      {cut.length > 0 && (
        <mask id={id} maskUnits="userSpaceOnUse">
          <path fill="white" stroke="none" d="M-1-1h18v18H-1z" />
          <g stroke="black">{draw(cut)}</g>
        </mask>
      )}
      <g fill="currentColor" mask={cut.length > 0 ? `url(#${id})` : undefined}>
        {draw(part(icon, "body"))}
      </g>
      {draw(part(icon))}
    </>
  );
}

const glyph = (icon: IconData, size: IconSize, filled: boolean, props: GlyphProps) => {
  const px = PX[size];
  const solid = filled && part(icon, "body").length > 0;
  return createElement(
    "svg",
    {
      width: px,
      height: px,
      viewBox: "0 0 16 16",
      fill: "none",
      stroke: "currentColor",
      strokeWidth: LINE[size] + (filled && !solid ? HEAVIER : 0),
      strokeLinecap: "round",
      strokeLinejoin: "round",
      "aria-hidden": true,
      focusable: false,
      ...props,
    },
    solid ? <Filled icon={icon} /> : draw(icon),
  );
};

export const Icon = forwardRef<SVGSVGElement, IconProps>(function Icon(
  { icon, size = KAESO_ICON_DEFAULT_VARIANTS.size, filled = false, label, className, ...props },
  ref,
) {
  const [swap, setSwap] = useState<Swap>({ icon, last: null, turn: 0 });
  if (swap.icon !== icon) setSwap({ icon, last: swap.icon, turn: swap.turn + 1 });
  const named = label ? { role: "img", "aria-label": label } : { "aria-hidden": true };
  // An svg keeps a color class of its own where the system sets the colors, so there it takes the color of the text around it.
  const box = cn("shrink-0 forced-colors:text-current", KAESO_ICON_VARIANTS.size[size].classes, className);
  if (!swap.last) return glyph(icon, size, filled, { ref, ...props, className: box, ...(label && { ...named, "aria-hidden": undefined }) });
  return (
    <span className={cn("relative inline-flex", box)} {...named}>
      {glyph(swap.last, size, filled, { key: -swap.turn, className: "absolute inset-0 size-full icon-swap-out" })}
      {glyph(icon, size, filled, { ref, ...props, key: swap.turn, "aria-hidden": true, className: "size-full icon-swap-in" })}
    </span>
  );
});
Icon.displayName = "Icon";
