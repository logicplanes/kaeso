import { forwardRef, type SVGAttributes } from "react";
import { cn } from "@logicplanes/taso/utils";
import * as geometry from "./paths.js";
import { NavWordmark } from "./nav-wordmark.js";

export const KAESO_LOGO_VARIANTS = {
  markSize: {
    sm: { classes: "h-20", description: "20px high: the smallest" },
    md: { classes: "h-24", description: "24px (default)" },
    lg: { classes: "h-32", description: "32px" },
    xl: { classes: "h-48", description: "48px: alone on a page" },
  },
  lockupSize: {
    sm: { classes: "h-28", description: "28px high, 139px wide: the smallest (default)" },
    md: { classes: "h-32", description: "32px" },
    lg: { classes: "h-40", description: "40px" },
  },
  wordmarkSize: {
    nav: { classes: "h-12 w-60", description: "12px high, 60px wide: every page and app, top left" },
    sm: { classes: "h-24 w-auto", description: "24px (default)" },
    md: { classes: "h-32 w-auto", description: "32px" },
    lg: { classes: "h-40 w-auto", description: "40px: the head of an About page" },
  },
} as const;
export const KAESO_LOGO_DEFAULT_VARIANTS = { markSize: "md", lockupSize: "sm", wordmarkSize: "sm" } as const;

type Geometry = { readonly viewBox: string; readonly paths: readonly string[]; readonly wordmarkTransform?: string | undefined };
interface BaseLogoProps extends Omit<SVGAttributes<SVGSVGElement>, "children"> {
  title?: string | undefined;
  decorative?: boolean | undefined;
}

function makeSvg(name: string, g: Geometry) {
  const C = forwardRef<SVGSVGElement, BaseLogoProps & { sizeClass: string }>(function LogoSvg(
    { title = "Kaeso", decorative, sizeClass, className, ...props },
    ref,
  ) {
    return (
      <svg
        ref={ref}
        viewBox={g.viewBox}
        fill="currentColor"
        xmlns="http://www.w3.org/2000/svg"
        className={cn("block w-auto shrink-0", sizeClass, className)}
        {...(decorative ? { "aria-hidden": true, focusable: false } : { role: "img", "aria-label": title })}
        {...props}
      >
        {g.paths.map((d) => (
          <path key={d} d={d} />
        ))}
        {g.wordmarkTransform && (
          <g transform={g.wordmarkTransform}>
            {geometry.wordmark.paths.map((d) => (
              <path key={d} d={d} />
            ))}
          </g>
        )}
      </svg>
    );
  });
  C.displayName = name;
  return C;
}

const MarkSvg = makeSvg("Logo.Mark", geometry.mark);
const IconSvg = makeSvg("Logo.Icon", geometry.markIcon);
const LockupSvg = makeSvg("Logo.Lockup", geometry.lockup);

export interface LogoMarkProps extends BaseLogoProps {
  size?: keyof typeof KAESO_LOGO_VARIANTS.markSize | undefined;
}
export interface LogoLockupProps extends BaseLogoProps {
  size?: keyof typeof KAESO_LOGO_VARIANTS.lockupSize | undefined;
}

const Mark = forwardRef<SVGSVGElement, LogoMarkProps>(function Mark({ size = "md", ...props }, ref) {
  return <MarkSvg ref={ref} sizeClass={KAESO_LOGO_VARIANTS.markSize[size].classes} {...props} />;
});
Mark.displayName = "Logo.Mark";

const IconMark = forwardRef<SVGSVGElement, LogoMarkProps>(function IconMark({ size = "md", ...props }, ref) {
  return <IconSvg ref={ref} sizeClass={KAESO_LOGO_VARIANTS.markSize[size].classes} {...props} />;
});
IconMark.displayName = "Logo.Icon";

const Lockup = forwardRef<SVGSVGElement, LogoLockupProps>(function Lockup({ size = "sm", ...props }, ref) {
  return <LockupSvg ref={ref} sizeClass={KAESO_LOGO_VARIANTS.lockupSize[size].classes} {...props} />;
});
Lockup.displayName = "Logo.Lockup";

export interface LogoWordmarkProps extends BaseLogoProps {
  size?: keyof typeof KAESO_LOGO_VARIANTS.wordmarkSize | undefined;
}

const Wordmark = forwardRef<SVGSVGElement, LogoWordmarkProps>(function Wordmark({ size = "sm", className, ...props }, ref) {
  return <NavWordmark ref={ref} className={cn(KAESO_LOGO_VARIANTS.wordmarkSize[size].classes, className)} {...props} />;
});
Wordmark.displayName = "Logo.Wordmark";

export const Logo = Object.assign(
  forwardRef<SVGSVGElement, LogoLockupProps>(function Logo(props, ref) {
    return <Lockup ref={ref} {...props} />;
  }),
  { Mark, Icon: IconMark, Lockup, Wordmark },
);
Logo.displayName = "Logo";
