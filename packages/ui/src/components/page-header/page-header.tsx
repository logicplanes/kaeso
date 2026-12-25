import { forwardRef, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { cn } from "../../utils/cn.js";
import { Icon, type IconData } from "../icon/icon.js";
import { useAppFrame, useWide } from "../app-frame/frame-context.js";
import { Text } from "../text/text.js";

export const KAESO_PAGE_HEADER_VARIANTS = {
  size: {
    md: {
      classes: "page-head px-gutter",
      description:
        "52px, the title alone at 17/600; a hairline at its foot only while the page scrolls under it (default); under 1024px it is the page's one bar: 48px, the menu button, the title at 16/600 over its place, and the actions, while the tabs scroll away with the page",
    },
  },
} as const;
export const KAESO_PAGE_HEADER_DEFAULT_VARIANTS = { size: "md" } as const;

export interface PageHeaderProps {
  title?: ReactNode | undefined;
  place?: ReactNode | undefined;
  icon?: IconData | undefined;
  tabs?: ReactNode | undefined;
  actions?: ReactNode | undefined;
  start?: ReactNode | undefined;
  className?: string | undefined;
}

export const PageHeader = forwardRef<HTMLElement, PageHeaderProps>(function PageHeader({ title, place, icon, tabs, actions, start, className }, ref) {
  const Heading = useAppFrame().embedded ? "h2" : "h1";
  const wide = useWide();
  return (
    <header
      ref={ref}
      {...(start ? { "data-page-bar": "" } : {})}
      className={cn("flex shrink-0 items-center", KAESO_PAGE_HEADER_VARIANTS.size.md.classes, className)}
    >
      {start}
      {title && (
        <div className="flex min-w-0 flex-auto flex-col lg:contents">
          <Heading className="flex min-w-0 items-center gap-8 text-title-sm font-semibold text-fg">
            {icon && <Icon icon={icon} size="sm" className="shrink-0 text-fg-secondary" />}
            <Text truncate variant="title-sm" tone="inherit">
              {title}
            </Text>
          </Heading>
          {place && !wide && (
            <Text truncate variant="caption" tone="secondary" weight="regular">
              {place}
            </Text>
          )}
        </div>
      )}
      {/* The tabs start at no width and take only the room the title and actions leave, so a page's name is never cut
          short to make room for a tab; they scroll from there, and only a title that would leave them under 160px (260px in a header with `wide-tabs`) gives way. */}
      {tabs && (wide ? <div className="ml-8 flex-1 tabs-room">{tabs}</div> : <PhoneTabs>{tabs}</PhoneTabs>)}
      <div className="page-head-actions ml-auto flex shrink-0 items-center justify-end gap-8">{actions}</div>
    </header>
  );
});
PageHeader.displayName = "PageHeader";

// The tabs' own element, which AppFrame.Body takes in; on a page without one it is the header's second row.
function PhoneTabs({ children }: { children: ReactNode }) {
  const { tops } = useAppFrame();
  const home = useRef<HTMLDivElement | null>(null);
  const [host] = useState(() => {
    const el = document.createElement("div");
    el.className = "phone-tabs";
    return el;
  });
  useLayoutEffect(() => (home.current ? tops.head(host, home.current) : undefined), [tops, host]);
  return (
    <div ref={home} className="order-last basis-full empty:hidden">
      {createPortal(children, host)}
    </div>
  );
}
PhoneTabs.displayName = "PageHeader.PhoneTabs";
