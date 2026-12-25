import { forwardRef, useCallback, useEffect, useRef, useState } from "react";
import { cn } from "../../utils/cn.js";
import { useUiText } from "../../i18n/context.js";
import { SIDEBAR_MAX, SIDEBAR_MIN, clampWidth, useSidebar } from "./sidebar-state.js";

const strong = (text: string) =>
  text.split("**").map((part, i) =>
    i % 2 ? (
      <span key={i} className="font-semibold text-fg">
        {part}
      </span>
    ) : (
      part
    ),
  );

const HINT_DELAY = 500;

export interface ResizeEdgeProps {
  /** Moves the column while the pointer drags it; React hears of the width once, when the drag ends. */
  follow: (width: number) => void;
  className?: string | undefined;
}

/** The sidebar's right edge: drag it to resize, press it to collapse. */
export const ResizeEdge = forwardRef<HTMLDivElement, ResizeEdgeProps>(function SidebarResizeEdge({ follow, className }, ref) {
  const { width, setWidth, setCollapsed } = useSidebar();
  const t = useUiText();
  const [hint, setHint] = useState<number | null>(null);
  const hintTimer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useEffect(() => () => clearTimeout(hintTimer.current), []);
  const [dragging, setDragging] = useState(false);
  const endDrag = useRef<(() => void) | null>(null);
  useEffect(() => () => endDrag.current?.(), []);
  const onPointerDown = useCallback(
    (e: React.PointerEvent<HTMLDivElement>) => {
      if (e.button !== 0) return;
      e.preventDefault();
      endDrag.current?.();
      const handle = e.currentTarget;
      const startX = e.clientX;
      const startW = width;
      let moved = false;
      let last = startW;
      const move = (ev: PointerEvent) => {
        if (!moved && Math.abs(ev.clientX - startX) > 3) {
          moved = true;
          setDragging(true);
          document.body.style.cursor = "col-resize";
          document.body.style.userSelect = "none";
        }
        if (!moved) return;
        last = clampWidth(startW + ev.clientX - startX);
        follow(last);
      };
      const end = () => {
        handle.removeEventListener("pointermove", move);
        handle.removeEventListener("pointerup", up);
        handle.removeEventListener("pointercancel", end);
        if (moved) {
          document.body.style.cursor = "";
          document.body.style.userSelect = "";
        }
        endDrag.current = null;
        setDragging(false);
        if (moved) setWidth(last);
      };
      const up = () => {
        end();
        if (!moved) setCollapsed(true);
      };
      handle.setPointerCapture(e.pointerId);
      handle.addEventListener("pointermove", move);
      handle.addEventListener("pointerup", up);
      handle.addEventListener("pointercancel", end);
      endDrag.current = end;
    },
    [width, setWidth, setCollapsed, follow],
  );
  return (
    <div
      ref={ref}
      role="separator"
      aria-orientation="vertical"
      aria-label={t("sidebar.resizeOrCollapse", "Resize sidebar; press Enter to collapse")}
      aria-valuemin={SIDEBAR_MIN}
      aria-valuemax={SIDEBAR_MAX}
      aria-valuenow={width}
      aria-valuetext={`${width} px`}
      tabIndex={0}
      onPointerDown={onPointerDown}
      onPointerEnter={(e) => {
        const top = Math.round(e.clientY - e.currentTarget.getBoundingClientRect().top);
        clearTimeout(hintTimer.current);
        hintTimer.current = setTimeout(() => setHint(top), HINT_DELAY);
      }}
      onPointerLeave={() => {
        clearTimeout(hintTimer.current);
        setHint(null);
      }}
      onKeyDown={(e) => {
        const to =
          e.key === "ArrowLeft" ? width - 8 : e.key === "ArrowRight" ? width + 8 : e.key === "Home" ? SIDEBAR_MIN : e.key === "End" ? SIDEBAR_MAX : null;
        if (to !== null) {
          e.preventDefault();
          setWidth(clampWidth(to));
        }
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          setCollapsed(true, { animate: false });
        }
      }}
      className={cn("group/edge absolute top-0 right-0 z-10 h-full w-8 cursor-col-resize rounded-pill focus-ring-inset", className)}
    >
      <span aria-hidden className="absolute inset-y-0 right-0 w-1 bg-fg-tertiary opacity-0 transition-control group-hover/edge:opacity-100 forced-line" />
      {hint !== null && !dragging && (
        <span
          aria-hidden
          data-theme="dark"
          className="pointer-events-none absolute left-16 flex w-max flex-col gap-2 rounded-tooltip-lg bg-tooltip px-12 py-8 text-small text-fg-secondary shadow-xs"
          style={{ top: Math.max(8, hint - 24) }}
        >
          <span>{strong(t("sidebar.dragToResize", "**Drag** to resize"))}</span>
          <span>{strong(t("sidebar.clickToCollapse", "**Click** to collapse"))}</span>
        </span>
      )}
    </div>
  );
});
ResizeEdge.displayName = "SidebarResizeEdge";
