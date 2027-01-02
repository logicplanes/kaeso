import { forwardRef, type ReactNode } from "react";
import { Sidebar as TasoSidebar, type SidebarBrandProps as TasoSidebarBrandProps, type SidebarProviderProps } from "@logicplanes/taso/sidebar";
import { NavWordmark } from "../logo/nav-wordmark.js";
import { StoredAsKaeso } from "../../utils/stored-as-kaeso.js";

export interface SidebarBrandProps extends Omit<TasoSidebarBrandProps, "wordmark"> {
  /** What stands in the wordmark's place, such as the switcher of the place the app is in. */
  lead?: ReactNode | undefined;
  /** Without a lead, Kaeso's wordmark stands first (default); `false` leaves the row to its children, at its end. */
  wordmark?: boolean | undefined;
}

const Brand = forwardRef<HTMLDivElement, SidebarBrandProps>(function SidebarBrand({ label = "Kaeso", wordmark = true, href, ...props }, ref) {
  const name = href ? <NavWordmark decorative /> : <NavWordmark title={label} className="text-fg" />;
  return <TasoSidebar.Brand ref={ref} {...props} href={href} label={label} wordmark={wordmark ? name : undefined} />;
});
Brand.displayName = "Sidebar.Brand";

const Provider = (props: SidebarProviderProps): ReactNode => (
  <StoredAsKaeso>
    <TasoSidebar.Provider {...props} />
  </StoredAsKaeso>
);
Provider.displayName = "Sidebar.Provider";

const Root = forwardRef<HTMLElement, Parameters<typeof TasoSidebar>[0]>(function Sidebar(props, ref) {
  return <TasoSidebar {...props} ref={ref} />;
});
Root.displayName = "Sidebar";

/** Taso's sidebar under Kaeso's wordmark. */
export const Sidebar = Object.assign(Root, {
  Switcher: TasoSidebar.Switcher,
  Content: TasoSidebar.Content,
  Footer: TasoSidebar.Footer,
  Group: TasoSidebar.Group,
  Item: TasoSidebar.Item,
  Search: TasoSidebar.Search,
  Filter: TasoSidebar.Filter,
  Loading: TasoSidebar.Loading,
  RailToggle: TasoSidebar.RailToggle,
  CollapseToggle: TasoSidebar.CollapseToggle,
  Trigger: TasoSidebar.Trigger,
  Provider,
  Brand,
});
