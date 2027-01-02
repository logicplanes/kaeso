import { forwardRef, type ReactNode } from "react";
import { Markdown } from "../markdown/markdown.js";
import { useUiText } from "@logicplanes/taso/i18n";
import { useFormatters } from "../../i18n/formatters.js";
import { ReasoningFrame } from "./reasoning-frame.js";

export const KAESO_REASONING_VARIANTS = {
  state: {
    done: { classes: "", description: "Finished: “Thought for 4.2 s”, closed until opened (default)" },
    live: { classes: "", description: "Still reasoning: “Thinking” pulses quietly and the latest line shows beside it" },
  },
} as const;
export const KAESO_REASONING_DEFAULT_VARIANTS = { state: "done" } as const;

export interface ReasoningProps {
  text?: string | undefined;
  live?: boolean | undefined;
  duration?: number | undefined;
  title?: ReactNode | undefined;
  hint?: ReactNode | undefined;
  open?: boolean | undefined;
  defaultOpen?: boolean | undefined;
  onOpenChange?: ((open: boolean) => void) | undefined;
  children?: ReactNode | undefined;
  className?: string | undefined;
  "data-force"?: string | undefined;
}

/** More of a line than any screen shows: a model may write one without an end. */
const SHOWN = 400;

function lastLine(text: string) {
  const lines = text.trim().split("\n");
  for (let i = lines.length - 1; i >= 0; i--) {
    // Only the marks go: the # of an order and the _ of a name are part of what is thought.
    const l = (lines[i] ?? "")
      .slice(0, SHOWN)
      .replace(/^\s*(?:#{1,6}|>|[-*+])\s+/, "")
      .replace(/\*\*|`/g, "")
      .replace(/(^|\W)[*_](\S(?:.*?\S)?)[*_](?!\w)/g, "$1$2")
      .trim();
    if (l) return l;
  }
  return "";
}

/** Used inside Kaeso; no component to choose. */
export const Reasoning = forwardRef<HTMLDivElement, ReasoningProps>(function Reasoning(
  { text = "", live = false, duration, title, hint, open, defaultOpen, onOpenChange, children, className, "data-force": force },
  ref,
) {
  const t = useUiText();
  const { formatDuration } = useFormatters();
  const heading =
    title ??
    (!live && duration !== undefined
      ? t("responseView.thoughtFor", "Thought for {duration}", { duration: formatDuration(duration) })
      : t("responseView.thinking", "Thinking"));
  return (
    <ReasoningFrame
      ref={ref}
      heading={heading}
      preview={hint ?? (live ? lastLine(text) : "")}
      previewHidden={hint === undefined}
      live={live}
      open={open}
      defaultOpen={defaultOpen}
      onOpenChange={onOpenChange}
      className={className}
      data-force={force}
    >
      {children ?? <Markdown text={text} size="small" tone="secondary" streaming={live} collapseAfter={0} wrapCode className="min-w-0 text-wrap" />}
    </ReasoningFrame>
  );
});
Reasoning.displayName = "Reasoning";
