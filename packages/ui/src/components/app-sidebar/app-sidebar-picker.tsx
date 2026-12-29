import { forwardRef, type RefObject } from "react";
import { Popover } from "@base-ui/react/popover";
import { pageBoundary, usePortalContainer } from "../../utils/portal-context.js";
import { icons } from "../../icons/vocabulary.js";
import { moveFocus } from "../../utils/move-focus.js";
import { useSidebar } from "../sidebar/sidebar-state.js";
import { CommandList } from "../command-list/command-list.js";
import { Highlight } from "../combobox/highlight.js";
import { Icon } from "../icon/icon.js";
import { useLinkComponent } from "../../utils/link-provider.js";
import type { AppSidebarOption, AppSidebarPicker } from "./app-sidebar.js";

export interface AppSidebarPickerPopupProps extends AppSidebarPicker {
  anchor: RefObject<HTMLButtonElement | null>;
  /** The page on screen is in the area whose name this is. */
  here: boolean;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onPicked: () => void;
}

const ALL = "\u0000all";

// The app's own link, so that a row loads its page ahead where the app's other links do.
const asLink = (LinkComp: ReturnType<typeof useLinkComponent>, { label, href }: AppSidebarOption) =>
  href === undefined
    ? {}
    : {
        render: ({ query }: { query: string }) => (
          <LinkComp
            href={href}
            tabIndex={-1}
            className="flex min-w-0 flex-1 items-center self-stretch"
            onClick={(e) => {
              if (e.metaKey || e.ctrlKey || e.shiftKey) e.stopPropagation();
              else e.preventDefault();
            }}
          >
            <span className="truncate">
              <Highlight text={label} query={query} />
            </span>
          </LinkComp>
        ),
      };

export const AppSidebarPickerPopup = forwardRef<HTMLDivElement, AppSidebarPickerPopupProps>(function AppSidebarPickerPopup(
  { label, placeholder, options, value, onValueChange, all, anchor, here, open, onOpenChange, onPicked },
  ref,
) {
  const container = usePortalContainer();
  const { setPeeking } = useSidebar();
  // Where the panel is gone by then, its name can't be reached any more: the focus goes to the area it belongs to.
  const back = () => {
    const name = anchor.current;
    if (name?.isConnected && !name.closest("[inert]")) return name;
    // Once the list is gone from the page, as the name would get it.
    queueMicrotask(() => moveFocus(document.querySelector<HTMLElement>("[data-sidebar-rail] [data-area][aria-current]")));
    return false;
  };
  const LinkComp = useLinkComponent();
  return (
    <Popover.Root
      open={open}
      onOpenChange={(next, details) => {
        // A press on the name closes the list itself; closing it here first would open it again.
        if (details.reason === "outside-press" && anchor.current?.contains(details.event.target as Node)) return;
        onOpenChange(next);
      }}
    >
      <Popover.Portal container={container}>
        <Popover.Positioner
          anchor={anchor}
          positionMethod="fixed"
          collisionBoundary={pageBoundary()}
          side="bottom"
          align="start"
          sideOffset={6}
          collisionPadding={8}
          className="z-50 outline-none"
        >
          <Popover.Popup
            ref={ref}
            aria-label={label}
            finalFocus={back}
            className="flex w-320 max-w-(--available-width) flex-col overflow-hidden rounded-popover layer-tone bg-raised text-fg shadow-raised outline-none popup-motion away"
          >
            <CommandList
              aria-label={label}
              placeholder={placeholder}
              autoFocus
              loading={!options}
              value={value}
              counts={false}
              groups={[
                { id: "options", items: (options ?? []).map((o) => ({ value: o.value, label: o.label, leading: o.leading, ...asLink(LinkComp, o) })) },
                ...(all
                  ? [{ id: "all", items: [{ value: ALL, label: all.label, leading: <Icon icon={icons.list} size="sm" className="mx-2 text-fg-secondary" /> }] }]
                  : []),
              ]}
              onSelect={(next) => {
                onPicked();
                if (next === ALL) all?.onSelect();
                // From another area's page even the place that is named leads there.
                else if (next !== value || !here) onValueChange(next);
                // People are there already: a panel over the page has nothing to wait for.
                else setPeeking(false);
              }}
            />
          </Popover.Popup>
        </Popover.Positioner>
      </Popover.Portal>
    </Popover.Root>
  );
});
AppSidebarPickerPopup.displayName = "AppSidebar.PickerPopup";
