import { forwardRef, useContext, type ReactNode } from "react";
import { useUiText } from "@logicplanes/taso/i18n";
import { icons } from "../../icons/vocabulary.js";
import { Icon } from "@logicplanes/taso/icon";
import { SidebarSheetContext, useNavigationSheet } from "@logicplanes/taso/parts";
import { Button } from "@logicplanes/taso/button";
import { BrandWordmark, type BrandWordmarkProps } from "../logo/brand-wordmark.js";
import { Skeleton } from "@logicplanes/taso/skeleton";

/** The menu's first line: what closes it, where the button that opened it stands, and the place beside it. */
export const PhoneNavHead = forwardRef<HTMLElement, { children?: ReactNode | undefined }>(function PhoneNavHead({ children }, ref) {
  const t = useUiText();
  const sheet = useContext(SidebarSheetContext);
  return (
    <header ref={ref} className="flex h-48 shrink-0 items-center gap-4 px-8">
      <button
        type="button"
        data-sidebar-collapse=""
        aria-label={t("sidebar.closeNavigation", "Close navigation")}
        onClick={() => sheet?.close()}
        className="relative inline-flex size-32 shrink-0 cursor-pointer items-center justify-center rounded-pill text-fg transition-control tap-target active:bg-fill-2 focus-ring"
      >
        <Icon icon={icons.close} size="sm" />
      </button>
      {children}
    </header>
  );
});
PhoneNavHead.displayName = "PhoneNavHead";

/** A site's: the page's own bar, so that the cross stands where the button was that opened the menu. */
export const SiteNavHead = forwardRef<HTMLElement, BrandWordmarkProps>(function SiteNavHead(brand, ref) {
  const t = useUiText();
  const sheet = useNavigationSheet();
  return (
    <header ref={ref} className="phone-bar-line shrink-0">
      <BrandWordmark {...brand} />
      <span>
        <Button
          variant="ghost"
          size="sm"
          icon={icons.close}
          aria-label={t("sidebar.closeNavigation", "Close navigation")}
          tooltip={false}
          data-sidebar-collapse=""
          onClick={sheet.close}
        />
      </span>
    </header>
  );
});
SiteNavHead.displayName = "SiteNavHead";

export const PhoneNavLoading = forwardRef<HTMLLIElement, { rows: number }>(function PhoneNavLoading({ rows }, ref) {
  const t = useUiText();
  // Built before it is opened, the menu waits for nothing yet.
  const { open } = useNavigationSheet();
  return (
    <li ref={ref}>
      <div role="status" aria-label={t("sidebar.loading", "Loading navigation")} aria-busy={open}>
        {Array.from({ length: rows }, (_, i) => (
          <span key={i} className="flex h-44 items-center gap-8 px-8">
            <Skeleton className="size-20 rounded-avatar" />
            <Skeleton shape="line" style={{ width: `${30 + ((i * 37) % 30)}%` }} />
          </span>
        ))}
      </div>
    </li>
  );
});
PhoneNavLoading.displayName = "PhoneNavLoading";
