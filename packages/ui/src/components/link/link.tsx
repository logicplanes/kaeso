import { forwardRef, type AnchorHTMLAttributes, type ReactNode } from "react";
import { cn } from "../../utils/cn.js";
import { NewTabNote, isExternalHref, useLinkComponent } from "../../utils/link-provider.js";
import { Icon } from "../icon/icon.js";
import { icons } from "../../icons/vocabulary.js";

const LINE = "underline decoration-1 underline-offset-3 hover:decoration-current";
const UNDERLINED = `${LINE} text-inherit decoration-fg-tertiary`;

export const KAESO_LINK_VARIANTS = {
  variant: {
    inline: {
      classes: UNDERLINED,
      description: "In a sentence: the sentence's own color with a grey underline that turns to the text color on hover",
    },
    action: {
      classes: UNDERLINED,
      description: "On a line of its own, under a form or beside a button (“Forgot your password?”): inline's underline, with a touch target a finger can hit",
    },
    quiet: {
      classes: `${LINE} text-fg-secondary decoration-transparent hover:text-fg`,
      description: "In a foot, beside facts or on a heading's line, where it isn't what one came for: grey, underlined on hover",
    },
    standalone: {
      classes: `${LINE} font-medium text-fg decoration-transparent`,
      description: "The name of a thing that leads to its page, in a list, a table or alone: full text, underlined on hover",
    },
    heading: {
      classes: "group/heading text-inherit no-underline",
      description: "A heading's link to itself: the heading's own look, with a # beside it on hover and keyboard focus",
    },
    card: {
      classes:
        "mx-0 flex flex-col gap-4 rounded-group bg-fill-1 p-16 text-body font-medium text-fg no-underline outline-offset-2 hover:bg-fill-2 active:bg-fill-3 forced-colors:outline forced-colors:-outline-offset-1 second-line-regular",
      description: "A page to read next: a flat plate with the page's name in medium weight and one sentence about it in secondary text; darker on hover",
    },
  },
} as const;
export const KAESO_LINK_DEFAULT_VARIANTS = { variant: "inline" } as const;

export interface LinkProps extends Omit<AnchorHTMLAttributes<HTMLAnchorElement>, "href"> {
  href: string;
  variant?: keyof typeof KAESO_LINK_VARIANTS.variant | undefined;
  external?: boolean | undefined;
  mark?: boolean | undefined;
  children: ReactNode;
}

export const Link = forwardRef<HTMLAnchorElement, LinkProps>(function Link(
  { href, variant = "inline", external, mark = true, className, children, ...props },
  ref,
) {
  const LinkComp = useLinkComponent();
  // A mail address opens the mail app, and a tab opened for it would stay behind empty.
  const isExternal = external ?? (isExternalHref(href) && !href.startsWith("mailto:"));
  return (
    <LinkComp
      ref={ref}
      href={href}
      className={cn(
        "relative -mx-2 box-decoration-clone rounded-code px-2 outline-offset-0 transition-control focus-ring",
        variant !== "inline" && "tap-target",
        // The padding sits inside the negative margins: measured with it, a width limit such as a row of actions'
        // max-w-full would take the padding from the text and wrap its last word. In a column a link is as wide as its
        // words, or an empty half of the page would lead away, and never wider than the column: one that is cut off
        // stays on one line, which `w-fit` alone would make as long as all its words.
        variant !== "card" && "box-content w-fit max-w-full active:opacity-60",
        KAESO_LINK_VARIANTS.variant[variant].classes,
        variant === "card" && isExternal && "pe-36",
        className,
      )}
      {...(isExternal ? { target: "_blank", rel: "noopener noreferrer" } : {})}
      {...props}
    >
      {children}
      {isExternal && mark && (
        <span aria-hidden="true" className={cn("whitespace-nowrap select-none", variant === "card" && "absolute end-16 top-16 flex h-20 items-center")}>
          {"\u2060"}
          <Icon icon={icons.externalLink} size="xs" className={cn("inline-block align-middle", variant === "inline" ? "ms-2" : "ms-4")} />
        </span>
      )}
      {variant === "heading" && (
        <span
          aria-hidden="true"
          // Inline, not a block, so that it stays on the last word's line. A finger never sees it, and room kept for it
          // would break a heading that fits.
          className="ms-8 text-fg-tertiary opacity-0 coarse:hidden transition-control select-none group-hover/heading:opacity-100 group-focus-visible/heading:opacity-100"
        >
          #
        </span>
      )}
      {isExternal && <NewTabNote />}
    </LinkComp>
  );
});
Link.displayName = "Link";
