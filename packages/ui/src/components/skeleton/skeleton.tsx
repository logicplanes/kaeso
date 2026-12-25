import { forwardRef, type HTMLAttributes, type Ref } from "react";
import { cn } from "../../utils/cn.js";
import { useUiText } from "../../i18n/context.js";
import { useDelayedLoading } from "../../hooks/use-delayed-loading.js";

export const KAESO_SKELETON_VARIANTS = {
  shape: {
    block: { classes: "rounded-well", description: "A cut plate for charts and wells (default)" },
    line: { classes: "h-12 rounded-bar", description: "A bar for a line of text, cut like a plate" },
    word: {
      classes: "inline-block h-12 rounded-bar align-middle",
      description: "A bar inside a line of text, such as a title or a note still loading: it sits on the text's line, so the line keeps its height",
    },
    text: {
      classes: "rounded-bar box-decoration-clone text-transparent before:content-[attr(data-text)]",
      description: "A bar on each line of a text known before the rest, given as `text`: it breaks where the text will, so nothing moves when it comes",
    },
    circle: { classes: "rounded-pill", description: "Avatars and icons" },
    control: { classes: "h-36 rounded-pill", description: "The shape of a 36px control" },
    field: { classes: "h-32 rounded-pill", description: "The shape of a 32px control, such as a settings row's small field or button" },
    trend: { classes: "h-48 rounded-well", description: "The plate of a 48px trend line, such as a dashboard cell's fluid Sparkline" },
    chart: { classes: "h-260 rounded-well", description: "The plate of a dashboard's lead chart while its code loads" },
    fields: {
      classes: "grid grid-cols-kv content-start",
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

const BASE = "bg-fill-2 animate-skeleton forced-colors:outline forced-colors:-outline-offset-1";
const FIELD_WIDTHS = ["w-3/5", "w-2/5", "w-1/2", "w-1/3", "w-2/3"];

export const Skeleton = forwardRef<HTMLDivElement, SkeletonProps>(function Skeleton({ shape = "block", lines, text, announce, className, ...props }, ref) {
  const t = useUiText();
  const shapes = skeletonShapes(text === undefined ? shape : "text", lines, className, text === undefined ? props : { ...props, "data-text": text }, ref);
  if (!announce) return shapes;
  return (
    <>
      {shapes}
      <Said text={announce === true ? t("skeleton.loading", "Loading") : announce} />
    </>
  );
});
Skeleton.displayName = "Skeleton";

// The shapes are always hidden from screen readers: a region around them sets aria-busy, or `announce` speaks for them.
function skeletonShapes(
  shape: NonNullable<SkeletonProps["shape"]>,
  lines: number | undefined,
  className: string | undefined,
  props: HTMLAttributes<HTMLDivElement> & { "data-text"?: string },
  ref: Ref<HTMLDivElement>,
) {
  if (shape === "fields") {
    return (
      <div ref={ref} aria-hidden className={cn(KAESO_SKELETON_VARIANTS.shape.fields.classes, className)} {...props}>
        {Array.from({ length: lines ?? 5 }, (_, i) => (
          <div key={i} className="contents">
            <div className="flex h-36 items-center">
              <div className={cn(BASE, KAESO_SKELETON_VARIANTS.shape.line.classes, "w-80")} />
            </div>
            <div className="flex h-36 items-center">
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
