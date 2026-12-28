import { forwardRef, useContext, type MouseEvent } from "react";
import { cn } from "../../utils/cn.js";
import { useUiText } from "../../i18n/context.js";
import { icons } from "../../icons/vocabulary.js";
import { Icon } from "../icon/icon.js";
import { Tooltip } from "../tooltip/tooltip.js";
import { SidebarSheetContext } from "./sidebar-context.js";
import { useSidebar } from "./sidebar-state.js";

export const CollapseToggle = forwardRef<HTMLButtonElement, { className?: string | undefined }>(function SidebarCollapseToggle({ className }, ref) {
  const { collapsed, setCollapsed, shortcut, railed, peeking, overlaid } = useSidebar();
  const sheet = useContext(SidebarSheetContext);
  const t = useUiText();
  const label =
    sheet && !sheet.peek
      ? t("sidebar.closeNavigation", "Close navigation")
      : sheet || (railed && collapsed && !overlaid)
        ? t("sidebar.keepOpen", "Keep sidebar open")
        : collapsed && !overlaid
          ? t("sidebar.expand", "Expand sidebar")
          : t("sidebar.collapse", "Collapse sidebar");
  const onClick = (e: MouseEvent<HTMLButtonElement>) => {
    if (sheet?.peek) setCollapsed(false, { animate: false });
    else if (sheet) sheet.close();
    // A panel that already lies over the page has nowhere to slide in from.
    else setCollapsed(overlaid ? peeking : !collapsed, { animate: e.detail > 0 && !(collapsed && peeking) });
  };
  return (
    <Tooltip content={label} {...(shortcut && !(sheet && !sheet.peek) ? { shortcut: ["["] } : {})}>
      <button
        ref={ref}
        type="button"
        data-sidebar-collapse=""
        aria-label={label}
        {...(sheet ? {} : { "aria-expanded": !collapsed || (overlaid && peeking) })}
        onClick={onClick}
        className={cn(
          "relative inline-flex size-32 cursor-pointer items-center justify-center rounded-sidebar text-fg-secondary transition-control tap-target hover:bg-fill-2 hover:text-fg active:bg-fill-3 focus-ring",
          className,
        )}
      >
        <Icon icon={sheet && !sheet.peek ? icons.close : icons.sidebar} size="sm" />
      </button>
    </Tooltip>
  );
});
CollapseToggle.displayName = "SidebarCollapseToggle";
