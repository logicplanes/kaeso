import { forwardRef, useMemo, type HTMLAttributes, type Ref } from "react";
import { cn } from "../../utils/cn.js";
import { mergeRefs } from "../../utils/merge-refs.js";
import { useUiText } from "../../i18n/context.js";
import { useDelayedLoading } from "../../hooks/use-delayed-loading.js";

export const KAESO_SKELETON_VARIANTS = {
  shape: {
    block: {
      classes: "skeleton-plate rounded-well",
      description: "A plate for any area without a shape of its own here, as high and wide as you make it (default)",
    },
    line: { classes: "h-12 rounded-bar", description: "A bar for a line of text of its own, as wide as you make it" },
    word: {
      classes: "inline-block h-12 rounded-bar align-middle",
      description: "A bar inside a line of text, such as a title or a note still loading: it sits on the text's line, so the line keeps its height",
    },
    text: {
      classes: "rounded-bar skeleton-text",
      description: "A bar on each line of a text known before the rest, given as `text`: it breaks where the text will, so nothing moves when it comes",
    },
    circle: { classes: "skeleton-plate rounded-pill", description: "A person's picture" },
    control: { classes: "skeleton-plate h-36 rounded-pill", description: "A field, a button or a switch, 36px high as in a form" },
    field: { classes: "skeleton-plate h-32 rounded-pill", description: "A field, a button or a select on a page, 32px high" },
    trend: { classes: "skeleton-plate h-48 rounded-well", description: "A trend line under a figure, 48px high" },
    chart: { classes: "skeleton-plate h-220 rounded-well", description: "A page's lead chart, 220px high" },
    fields: {
      classes: "-my-6 grid grid-cols-kv content-start gap-x-16",
      description: "Label and value pairs in KeyValue's columns, for a sheet or a details panel still loading; `lines` sets how many (5 by default)",
    },
  },
} as const;
export const KAESO_SKELETON_DEFAULT_VARIANTS = { shape: "block" } as const;

export interface SkeletonProps extends HTMLAttributes<HTMLDivElement> {
  shape?: keyof typeof KAESO_SKELETON_VARIANTS.shape | undefined;
  lines?: number | undefined;
  text?: string | undefined;
  announce?: boolean | string | undefined;
}

const BASE = "skeleton-tone animate-skeleton forced-colors:outline forced-colors:-outline-offset-1";
const FIELD_WIDTHS = ["w-3/5", "w-2/5", "w-1/2", "w-1/3", "w-2/3"];

export const Skeleton = forwardRef<HTMLDivElement, SkeletonProps>(function Skeleton({ shape = "block", lines, text, announce, className, ...props }, ref) {
  const t = useUiText();
  const refs = useMemo(() => mergeRefs(goesOn, ref), [ref]);
  const shapes = skeletonShapes(text === undefined ? shape : "text", lines, className, text === undefined ? props : { ...props, "data-text": text }, refs);
  if (!announce) return shapes;
  return (
    <>
      {shapes}
      <Said text={announce === true ? t("skeleton.loading", "Loading") : announce} />
    </>
  );
});
Skeleton.displayName = "Skeleton";

// When the last skeleton people could see went away, and since when it, or the one it took over from, had been in view.
let last = { gone: -Infinity, since: 0 };
const SAME_MOMENT = 100;

// A skeleton often gives way to another: a page's to those of its parts, a sheet's to its content's. The next one goes on in
// the same breath; were it to wait unseen again, the page would blink.
function goesOn(shape: HTMLElement | null) {
  if (!shape) return;
  const now = performance.now();
  let since = now - last.gone < SAME_MOMENT ? last.since : undefined;
  if (since !== undefined) shape.style.setProperty("--k-skeleton-delay", `${Math.round(since - now)}ms`);
  // One that was told to go on from an earlier moment counts from there. Its event wouldn't say so: it knows no more than the time of
  // the first animation, which is short.
  const seen = ({ target }: AnimationEvent) => {
    const told = target instanceof HTMLElement ? parseFloat(target.style.getPropertyValue("--k-skeleton-delay")) : 0;
    since ??= performance.now() + Math.min(0, told || 0);
  };
  shape.addEventListener("animationstart", seen, { once: true });
  return () => {
    shape.removeEventListener("animationstart", seen);
    if (since !== undefined) last = { gone: performance.now(), since };
  };
}

// The shapes are always hidden from screen readers: a region around them sets aria-busy, or `announce` speaks for them.
function skeletonShapes(
  shape: NonNullable<SkeletonProps["shape"]>,
  lines: number | undefined,
  className: string | undefined,
  props: HTMLAttributes<HTMLDivElement> & { "data-text"?: string | undefined },
  ref: Ref<HTMLDivElement>,
) {
  if (shape === "fields") {
    return (
      <div ref={ref} aria-hidden className={cn(KAESO_SKELETON_VARIANTS.shape.fields.classes, className)} {...props}>
        {Array.from({ length: lines ?? 5 }, (_, i) => (
          <div key={i} className="contents">
            <div className="flex h-32 items-center">
              <div className={cn(BASE, KAESO_SKELETON_VARIANTS.shape.line.classes, "w-80")} />
            </div>
            <div className="flex h-32 items-center">
              <div className={cn(BASE, KAESO_SKELETON_VARIANTS.shape.line.classes, FIELD_WIDTHS[i % FIELD_WIDTHS.length])} />
            </div>
          </div>
        ))}
      </div>
    );
  }
  if (lines !== undefined) {
    return (
      <div ref={ref} aria-hidden className={cn("flex flex-col gap-8", className)} {...props}>
        {Array.from({ length: lines }, (_, i) => (
          <div key={i} className={cn(BASE, KAESO_SKELETON_VARIANTS.shape.line.classes, i === lines - 1 && lines > 1 ? "w-3/5" : "w-full")} />
        ))}
      </div>
    );
  }
  const classes = cn(BASE, KAESO_SKELETON_VARIANTS.shape[shape].classes, className);
  // A word or a text stands inside text, often a <p> or a heading, where a <div> isn't allowed. The text is an attribute the
  // style sheet draws, so nobody finds or copies it before it is really there.
  if (shape === "word" || shape === "text") return <span ref={ref as Ref<HTMLSpanElement>} aria-hidden className={classes} {...props} />;
  return <div ref={ref} aria-hidden className={classes} {...props} />;
}

// A polite status that is in the page before its words, so screen readers speak them when they arrive. It isn't busy, which
// would hold them back. Like Loader, it waits 300 ms first, so a load faster than that says nothing.
function Said({ text }: { text: string }) {
  const shown = useDelayedLoading(true);
  return (
    <span role="status" className="sr-only">
      {shown ? text : ""}
    </span>
  );
}
