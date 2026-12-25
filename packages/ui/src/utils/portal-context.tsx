import { createContext, use, useCallback, useState, type ReactNode } from "react";

const PortalCtx = createContext<HTMLElement | null>(null);

export function PortalContainer({ children, className }: { children: ReactNode; className?: string | undefined }) {
  const [el] = useState<HTMLDivElement | null>(() => {
    if (typeof document === "undefined") return null;
    const node = document.createElement("div");
    node.setAttribute("data-portal-container", "");
    return node;
  });
  const attach = useCallback(
    (host: HTMLDivElement | null) => {
      if (host && el && el.parentNode !== host) host.appendChild(el);
    },
    [el],
  );
  return (
    <PortalCtx.Provider value={el}>
      {children}
      <div ref={attach} className={className ?? "absolute top-0 left-0 size-0"} data-portal-host="" />
    </PortalCtx.Provider>
  );
}
PortalContainer.displayName = "PortalContainer";

export function usePortalContainer(): HTMLElement | undefined {
  return use(PortalCtx) ?? undefined;
}

export interface BoundaryRect {
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
}

// In the app for Mac the window's title bar lies over the page's top: what hangs on a control stays under it, as a dialog does,
// with the 8px every popup keeps from an edge taken off.
const top = () => Math.max(0, (parseFloat(getComputedStyle(document.documentElement).getPropertyValue("--k-shell-titlebar")) || 0) - 8);

const viewportRect: BoundaryRect = {
  x: 0,
  get y() {
    return top();
  },
  get width() {
    return document.documentElement.clientWidth;
  },
  get height() {
    return document.documentElement.clientHeight - top();
  },
};

export function pageBoundary(): BoundaryRect | "clipping-ancestors" {
  return typeof document === "undefined" ? "clipping-ancestors" : viewportRect;
}
