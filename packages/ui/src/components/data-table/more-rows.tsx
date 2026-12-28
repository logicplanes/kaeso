import { forwardRef, useLayoutEffect, useRef, useState } from "react";
import { cn } from "../../utils/cn.js";
import { Button } from "../button/button.js";
import { useUiText } from "../../i18n/context.js";

interface MoreRowsProps {
  /** The rows shown, in their order; the same array while they are the same. */
  ids: string[];
  hasMore: boolean | undefined;
  loading: boolean | undefined;
  onLoadMore: (() => void) | undefined;
  /** Moves focus to the row at this place. */
  onLand: (index: number) => void;
}

/**
 * Load more under a list or a table. A new page pushes a focused Load more out of view, so a page the button asked for
 * takes focus to its first new row. Rows are told apart by id: a sort mixes new rows in with old ones, and live rows can
 * arrive while a page loads.
 */
export function MoreRows({ ids, hasMore, loading, onLoadMore, onLand }: MoreRowsProps) {
  const t = useUiText();
  const more = useRef<HTMLElement | null>(null);
  const asked = useRef<{ seen: Set<string>; pressed: boolean } | null>(null);
  const [said, setSaid] = useState("");
  const wasLoading = useRef(false);
  const settle = useRef(() => {});
  settle.current = () => {
    const ended = wasLoading.current && !loading;
    wasLoading.current = !!loading;
    if (loading) {
      asked.current = { seen: new Set(ids), pressed: asked.current?.pressed ?? false };
      if (!asked.current.pressed) setSaid("");
      return;
    }
    const was = asked.current;
    if (!was) return;
    const fresh = ids.findIndex((id) => !was.seen.has(id));
    // A load that ends without new rows failed; rows that come later aren't its page.
    if (fresh < 0 && !ended) return;
    asked.current = null;
    if (fresh < 0) return;
    const count = ids.reduce((n, id) => (was.seen.has(id) ? n : n + 1), 0);
    setSaid(
      hasMore
        ? t("dataTable.moreRows", "{count, plural, one {# more row loaded} other {# more rows loaded}}", { count })
        : t("dataTable.moreRowsAll", "{count, plural, one {# more row loaded; all rows shown} other {# more rows loaded; all rows shown}}", { count }),
    );
    const now = document.activeElement;
    const atMore = !!more.current?.contains(now);
    if (was.pressed && (atMore || !now || now === document.body)) onLand(fresh);
    else if (atMore) more.current?.scrollIntoView({ block: "nearest" });
  };
  useLayoutEffect(() => settle.current(), [loading, ids]);
  return (
    <>
      <LoadMore
        ref={more}
        hasMore={hasMore}
        loading={loading}
        onLoadMore={
          onLoadMore &&
          (() => {
            asked.current = { seen: new Set(ids), pressed: true };
            setSaid("");
            onLoadMore();
          })
        }
      />
      {onLoadMore && (
        <span role="status" className="sr-only">
          {said}
        </span>
      )}
    </>
  );
}

interface LoadMoreProps {
  hasMore: boolean | undefined;
  loading: boolean | undefined;
  onLoadMore: (() => void) | undefined;
  className?: string | undefined;
}

export const LoadMore = forwardRef<HTMLElement, LoadMoreProps>(function LoadMore({ hasMore, loading, onLoadMore, className }, ref) {
  const t = useUiText();
  const loadMore = t("pagination.loadMore", "Load more");
  const [inside, setInside] = useState(false);
  const [ended, setEnded] = useState(false);
  const caption = useRef<HTMLParagraphElement>(null);
  if (hasMore && ended) setEnded(false);
  if (!hasMore && inside && !ended) setEnded(true);
  useLayoutEffect(() => {
    if (ended) caption.current?.focus();
  }, [ended]);
  if (!hasMore && !ended) return null;
  return (
    <nav
      ref={ref}
      aria-label={t("pagination.label", "Pagination")}
      className={cn("flex items-center justify-center py-12", className)}
      onFocus={() => setInside(true)}
      onBlur={(e) => {
        if (!e.currentTarget.contains(e.relatedTarget)) setInside(false);
      }}
    >
      {hasMore ? (
        <Button variant="secondary" size="sm" loading={loading} onClick={onLoadMore}>
          {loadMore}
        </Button>
      ) : (
        <p ref={caption} tabIndex={-1} className="flex h-32 items-center text-small text-fg-secondary outline-none">
          {t("pagination.allShown", "All rows shown")}
        </p>
      )}
    </nav>
  );
});
LoadMore.displayName = "LoadMore";
