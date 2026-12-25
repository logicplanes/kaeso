export const MENU_POPUP =
  "group/menu z-50 flex min-w-160 max-w-menu flex-col overflow-y-auto overscroll-contain rounded-menu layer-tone bg-raised p-6 text-body text-fg shadow-raised outline-none popup-motion away scrollbar-quiet max-h-(--available-height)";

export const MENU_ITEM =
  "group/item relative flex min-h-34 w-full shrink-0 cursor-default items-center gap-10 rounded-item foot:rounded-menu px-10 text-left text-body font-regular text-fg outline-none select-none coarse:min-h-44 highlighted:bg-item-hover active:bg-item-pressed disabled:pointer-events-none disabled:text-fg-disabled";

export const MENU_ICON = "text-fg-secondary group-data-highlighted/item:text-fg group-data-disabled/item:text-fg-disabled forced-colors:text-current";

export const MENU_DANGER = "text-danger-text highlighted:bg-danger-tint active:bg-danger-tint";

export const MENU_LABEL = "flex h-28 items-center px-10 text-caption font-medium text-fg-secondary";

// Room parts the groups; where the colours are forced a line does.
export const MENU_SEPARATOR = "h-10 shrink-0 forced-colors:my-4 forced-colors:h-1 forced-line";

export const MENU_HINT =
  "ml-auto flex shrink-0 items-center gap-4 pl-16 text-caption font-medium text-fg-tertiary group-data-highlighted/item:text-fg-secondary forced-colors:text-current";
