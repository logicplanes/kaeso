import { forwardRef, type ReactNode } from "react";
import { cn } from "@logicplanes/taso/utils";
import { PhoneNavHead, PhoneNavLoading, SiteNavHead } from "../phone-nav/phone-nav-head.js";

// A component of its own, so it is there before the menu's code is, or when that can't be loaded.
export const KAESO_PHONE_NAV_PENDING_VARIANTS = {
  size: { md: { classes: "h-full w-full", description: "Fills the screen, as the menu does (default)" } },
} as const;
export const KAESO_PHONE_NAV_PENDING_DEFAULT_VARIANTS = { size: "md" } as const;

export interface PhoneNavPendingProps {
  "aria-label": string;
  /** Why there is no menu, once it couldn't be loaded; rows that load stand there until then. */
  children?: ReactNode | undefined;
  /** In place of a `SiteNav`: where its wordmark leads. */
  brandHref?: string | undefined;
  brandLabel?: string | undefined;
  className?: string | undefined;
}

/** What a phone's navigation shows while its `PhoneNav` loads, with the button that closes it. */
export const PhoneNavPending = forwardRef<HTMLElement, PhoneNavPendingProps>(function PhoneNavPending(
  { children, brandHref, brandLabel, className, ...props },
  ref,
) {
  return (
    <nav
      ref={ref}
      data-phone-nav=""
      {...(brandHref ? { "data-site-nav": "" } : {})}
      data-sidebar-root=""
      className={cn("flex flex-col bg-panel text-fg", KAESO_PHONE_NAV_PENDING_VARIANTS.size.md.classes, className)}
      {...props}
    >
      {brandHref ? <SiteNavHead href={brandHref} label={brandLabel} /> : <PhoneNavHead />}
      {children ? (
        <p role="alert" className="px-16 py-12 text-touch text-fg-secondary">
          {children}
        </p>
      ) : (
        <ul role="list" className="px-8 pt-56">
          <PhoneNavLoading rows={8} />
        </ul>
      )}
    </nav>
  );
});
PhoneNavPending.displayName = "PhoneNavPending";
