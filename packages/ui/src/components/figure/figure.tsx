import { forwardRef, useLayoutEffect, useRef, type ReactNode } from "react";
import { cn } from "@logicplanes/taso/utils";
import { observeResize } from "@logicplanes/taso/parts";
import { ScrollArea } from "../scroll-area/scroll-area.js";

export const KAESO_FIGURE_VARIANTS = {
  surface: {
    well: {
      classes: "overflow-hidden rounded-group bg-fill-1",
      description: "A flat plate like a code block's: a fill, no ring, the caption at its foot (default)",
    },
    plain: { classes: "", description: "No surface, for a figure that brings its own" },
  },
  fit: {
    scroll: { classes: "", description: "Keeps what it shows at a readable width and scrolls sideways when the column is narrower, for a diagram (default)" },
    shrink: { classes: "", description: "Shrinks what it shows to the column and never scrolls, for a screenshot" },
  },
} as const;
export const KAESO_FIGURE_DEFAULT_VARIANTS = { surface: "well", fit: "scroll" } as const;

export interface FigureProps {
  children: ReactNode;
  label: string;
  caption?: ReactNode | undefined;
  surface?: keyof typeof KAESO_FIGURE_VARIANTS.surface | undefined;
  fit?: keyof typeof KAESO_FIGURE_VARIANTS.fit | undefined;
  focus?: number | undefined;
  className?: string | undefined;
}

const TOUCHED = ["pointerdown", "wheel", "keydown"] as const;

function useFocused(focus: number) {
  const content = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const inner = content.current;
    const viewport = inner?.parentElement;
    if (!inner || !viewport) return;
    let touched = false;
    const touch = () => {
      touched = true;
    };
    const centre = () => {
      const room = viewport.scrollWidth - viewport.clientWidth;
      if (!touched) viewport.scrollLeft = Math.min(room, Math.max(0, focus * viewport.scrollWidth - viewport.clientWidth / 2));
    };
    centre();
    for (const name of TOUCHED) viewport.addEventListener(name, touch, { passive: true });
    const stop = observeResize([viewport, inner], centre);
    return () => {
      stop();
      for (const name of TOUCHED) viewport.removeEventListener(name, touch);
    };
  }, [focus]);
  return content;
}

/** Used inside Kaeso; no component to choose. */
export const Figure = forwardRef<HTMLElement, FigureProps>(function Figure(
  { children, label, caption, surface = "well", fit = "scroll", focus = 0.5, className },
  ref,
) {
  const content = useFocused(focus);
  return (
    <figure
      ref={ref}
      {...(fit === "shrink" ? { "aria-label": label } : {})}
      className={cn("flex min-w-0 flex-col", KAESO_FIGURE_VARIANTS.surface[surface].classes, className)}
    >
      {fit === "shrink" ? (
        <div className="flex min-w-0 justify-center p-8 sm:p-12">{children}</div>
      ) : (
        <ScrollArea orientation="horizontal" aria-label={label}>
          <div ref={content} className="mx-auto flex w-fit min-w-full justify-center p-16 sm:p-24">
            {children}
          </div>
        </ScrollArea>
      )}
      {caption && (
        <figcaption className={cn("text-small text-pretty text-fg-secondary hairline-t-strong", surface === "well" ? "px-16 py-12 sm:px-24" : "pt-12")}>
          {caption}
        </figcaption>
      )}
    </figure>
  );
});
Figure.displayName = "Figure";
