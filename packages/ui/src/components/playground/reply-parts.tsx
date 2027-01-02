import { forwardRef, useEffect, useRef, useState, type MouseEvent, type ReactNode } from "react";
import { cn } from "@logicplanes/taso/utils";
import { useUiText } from "@logicplanes/taso/i18n";
import { Banner } from "@logicplanes/taso/banner";
import { Button } from "@logicplanes/taso/button";
import { Markdown } from "../markdown/markdown.js";

// What a reply in words, in media and in decisions has in common: how it fails, what stands under it, how it says that it ended.

/** Runs an action whose button goes with the state it stands in; the reply takes the focus, so Tab goes on from there. */
export const keepingFocus = (run: () => void) => (e: MouseEvent<HTMLElement>) => {
  e.currentTarget.closest("article")?.focus({ preventScroll: true });
  run();
};

export function useEndAnnouncement(live: boolean, ended: string) {
  const [said, setSaid] = useState("");
  const was = useRef(live);
  useEffect(() => {
    if (live) setSaid("");
    else if (was.current) setSaid(ended);
    was.current = live;
  }, [live, ended]);
  return said;
}

interface ReplyFailureProps {
  title: string;
  error?: string | undefined;
  actions?: ReactNode | undefined;
  onRetry?: (() => void) | undefined;
  className?: string | undefined;
}

export const ReplyFailure = forwardRef<HTMLDivElement, ReplyFailureProps>(function ReplyFailure({ title, error, actions, onRetry, className }, ref) {
  const t = useUiText();
  return (
    <Banner
      ref={ref}
      tone="danger"
      title={title}
      className={cn("px-12", className)}
      actions={
        actions || onRetry ? (
          <>
            {onRetry && (
              <Button size="sm" variant="secondary" onClick={keepingFocus(onRetry)}>
                {t("responseView.retry", "Retry")}
              </Button>
            )}
            {actions}
          </>
        ) : undefined
      }
    >
      {error && <Markdown text={error} size="small" tone="secondary" />}
    </Banner>
  );
});
ReplyFailure.displayName = "ReplyFailure";

interface ReplyFootProps {
  children?: ReactNode | undefined;
  actions?: ReactNode | undefined;
}

/** The numbers stand where the words begin and stay there as the reply ends; the actions join the last line of them, or stand on one of their own. */
export const ReplyFoot = forwardRef<HTMLDivElement, ReplyFootProps>(function ReplyFoot({ children, actions }, ref) {
  if (!children && !actions) return null;
  return (
    <div
      ref={ref}
      data-reply-tools=""
      className="flex min-h-32 min-w-0 flex-wrap items-center gap-x-16 gap-y-4 px-12 py-6 text-small text-fg-secondary reply-foot"
    >
      {children}
      {actions && (
        <span
          data-reply-actions=""
          // As high as a line of numbers, so that the line doesn't grow as they come.
          className={cn("-my-6 flex items-center gap-4 transition-arrive reduced:transition-none starting:opacity-0", children ? "-me-8 ms-auto" : "-ms-8")}
        >
          {actions}
        </span>
      )}
    </div>
  );
});
ReplyFoot.displayName = "ReplyFoot";
