import { createContext, forwardRef, useContext, type AnchorHTMLAttributes, type ComponentType, type ReactNode, type Ref } from "react";
import { useUiText } from "../i18n/context.js";

export type LinkComponentProps = AnchorHTMLAttributes<HTMLAnchorElement> & { href: string; ref?: Ref<HTMLAnchorElement> | undefined };
export type LinkComponent = ComponentType<LinkComponentProps>;

const DefaultLink = forwardRef<HTMLAnchorElement, LinkComponentProps>(function DefaultLink(props, ref) {
  return <a ref={ref} {...props} />;
});
DefaultLink.displayName = "DefaultLink";

const LinkContext = createContext<LinkComponent>(DefaultLink);

export function LinkProvider({ component, children }: { component: LinkComponent; children: ReactNode }) {
  return <LinkContext.Provider value={component}>{children}</LinkContext.Provider>;
}
LinkProvider.displayName = "LinkProvider";

export function useLinkComponent(): LinkComponent {
  return useContext(LinkContext);
}

export function isExternalHref(href: string): boolean {
  return /^(?:https?:)?\/\//i.test(href) || href.startsWith("mailto:");
}

// Link and Button both say a new tab to screen readers; one copy keeps the text out of each component's chunk twice.
export function NewTabNote() {
  const t = useUiText();
  return <span className="sr-only">{t("link.opensInNewTab", " (opens in a new tab)")}</span>;
}
