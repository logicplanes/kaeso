import { forwardRef, useContext, useState, type ReactNode } from "react";
import { cn } from "@logicplanes/taso/utils";
import { Icon, type IconData } from "@logicplanes/taso/icon";
import { SidebarSheetContext } from "@logicplanes/taso/parts";
import { MenuButton } from "../sidebar/sidebar-menu-button.js";
import { Tooltip } from "@logicplanes/taso/tooltip";

export interface AppSidebarSectionActionProps {
  icon: IconData;
  /** What it does, read by screen readers and shown in its tooltip, such as "Create key". */
  label: string;
  onClick?: (() => void) | undefined;
  /** The menu it opens instead, as `Menu.Item`s, when there is more than one thing to do. */
  children?: ReactNode | undefined;
  className?: string | undefined;
}

// A component of its own, so an app loads it with the menus it opens and not with the rail.
export const KAESO_APP_SIDEBAR_SECTION_ACTION_VARIANTS = {
  size: { md: { classes: "h-30 w-32 coarse:size-44", description: "As high as the heading's line, 44px for a finger (default)" } },
} as const;
export const KAESO_APP_SIDEBAR_SECTION_ACTION_DEFAULT_VARIANTS = { size: "md" } as const;

/** The one button on the line of an app sidebar's heading: it does one thing, or opens a menu of several. */
export const AppSidebarSectionAction = forwardRef<HTMLButtonElement, AppSidebarSectionActionProps>(function AppSidebarSectionAction(
  { icon, label, onClick, children, className },
  ref,
) {
  const sheet = useContext(SidebarSheetContext);
  const [open, setOpen] = useState(false);
  const common = {
    ref,
    "aria-label": label,
    className: cn(
      "relative inline-flex shrink-0 cursor-pointer items-center justify-center rounded-sidebar text-fg-tertiary transition-control hover:bg-fill-1 hover:text-fg active:bg-fill-2 open:bg-fill-2 open:text-fg focus-ring-inset",
      KAESO_APP_SIDEBAR_SECTION_ACTION_VARIANTS.size.md.classes,
      className,
    ),
  };
  const glyph = <Icon icon={icon} size="sm" />;
  return (
    <Tooltip content={label} disabled={open}>
      {children ? (
        <MenuButton {...common} side="bottom" align="end" menu={children} onOpenChange={setOpen}>
          {glyph}
        </MenuButton>
      ) : (
        <button
          type="button"
          {...common}
          onClick={() => {
            onClick?.();
            if (sheet && !sheet.peek) sheet.close();
          }}
        >
          {glyph}
        </button>
      )}
    </Tooltip>
  );
});
AppSidebarSectionAction.displayName = "AppSidebarSectionAction";
