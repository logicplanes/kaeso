import { forwardRef, useLayoutEffect, useMemo, useRef, useSyncExternalStore, type ReactNode } from "react";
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
        "52px, the title alone at 17/600; a hairline at its foot only while the page scrolls under it (default); where no sidebar stands beside the page it is its one bar: 48px, the menu button, the title at 16/600 over its place, and the actions, while the tabs scroll away with the page",
    },
  },
} as const;
export const KAESO_PAGE_HEADER_DEFAULT_VARIANTS = { size: "md" } as const;

export interface PageHeaderProps {
  title?: ReactNode | undefined;
  place?: ReactNode | undefined;
  /** @deprecated The next minor release removes it; the page's entry in the sidebar shows its icon. */
  icon?: IconData | undefined;
  tabs?: ReactNode | undefined;
  actions?: ReactNode | undefined;
  start?: ReactNode | undefined;
  className?: string | undefined;
}

export const PageHeader = forwardRef<HTMLElement, PageHeaderProps>(function PageHeader({ title, place, icon, tabs, actions, start, className }, ref) {
  const Heading = useAppFrame().embedded ? "h2" : "h1";
  const wide = useWide();
  const heading = (
    <Heading className="flex items-center gap-8 text-title-sm font-semibold text-fg">
      {icon && <Icon icon={icon} size="sm" className="shrink-0 text-fg-secondary" />}
      <Text truncate variant="title-sm" tone="inherit">
        {title}
      </Text>
    </Heading>
  );
  return (
    <header
      ref={ref}
      data-page-bar={start ? "" : undefined}
      className={cn("flex shrink-0 items-center", KAESO_PAGE_HEADER_VARIANTS.size.md.classes, className)}
    >
      {start}
      {title &&
        (wide ? (
          heading
        ) : (
          <div className="flex min-w-0 flex-auto flex-col">
            {heading}
            {place && (
              <Text truncate variant="caption" tone="secondary" weight="regular">
                {place}
              </Text>
            )}
          </div>
        ))}
      {tabs && <HeaderTabs wide={wide}>{tabs}</HeaderTabs>}
      {/* In the bar `phone-ends-flush` gives a last quiet button's padding back. */}
      <div data-line-end={wide ? "" : undefined} className="page-head-actions rings-quiet ml-auto flex shrink-0 items-center justify-end gap-8">
        {actions}
      </div>
    </header>
  );
});
PageHeader.displayName = "PageHeader";

const never = () => () => undefined;
const useInBrowser = () =>
  useSyncExternalStore(
    never,
    () => true,
    () => false,
  );

// The tabs stand in an element of their own, which AppFrame.Body takes in where no sidebar stands beside the page; on a page without one, and beside
// the sidebar, it stays in the header. It is the same one at every width, so a turned tablet keeps the tab that is chosen.
function HeaderTabs({ wide, children }: { wide: boolean; children: ReactNode }) {
  const { tops } = useAppFrame();
  const home = useRef<HTMLDivElement | null>(null);
  const inBrowser = useInBrowser();
  const host = useMemo(() => (inBrowser ? document.createElement("div") : null), [inBrowser]);
  useLayoutEffect(() => {
    if (host) host.className = wide ? "contents" : "phone-tabs";
  }, [host, wide]);
  useLayoutEffect(() => (host && home.current ? tops.head(host, home.current) : undefined), [tops, host]);
  return (
    <div ref={home} className={wide ? "ml-8 tabs-room" : "order-last basis-full empty:hidden"}>
      {host ? createPortal(children, host) : children}
    </div>
  );
}
HeaderTabs.displayName = "PageHeader.Tabs";
