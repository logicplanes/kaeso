import { forwardRef } from "react";
import { cn } from "../../utils/cn.js";
import { icons } from "../../icons/vocabulary.js";
import { useUiText } from "../../i18n/context.js";
import { Icon } from "../icon/icon.js";

// A component of its own, so it is there before the palette's code is.
export const KAESO_COMMAND_PALETTE_PENDING_VARIANTS = {
  size: { md: { classes: "w-640", description: "Where the palette will stand, and as large (default)" } },
} as const;
export const KAESO_COMMAND_PALETTE_PENDING_DEFAULT_VARIANTS = { size: "md" } as const;

export interface CommandPalettePendingProps {
  /** What was typed so far. */
  query?: string | undefined;
  className?: string | undefined;
}

/** What stands in the place of a `CommandPalette` while its code loads: its window, with what is typed meanwhile. */
export const CommandPalettePending = forwardRef<HTMLDivElement, CommandPalettePendingProps>(function CommandPalettePending({ query, className }, ref) {
  const t = useUiText();
  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-overlay px-16">
      <div
        ref={ref}
        role="dialog"
        aria-busy
        aria-label={t("commandPalette.label", "Command palette")}
        className={cn(
          "palette-room max-w-full rounded-palette layer-tone bg-raised text-fg shadow-dialog foot:phone-picker foot:phone-plate foot:pt-20",
          KAESO_COMMAND_PALETTE_PENDING_VARIANTS.size.md.classes,
          className,
        )}
      >
        <div className="flex h-52 items-center gap-10 px-18 text-body-lg font-regular hairline-b-strong foot:px-20">
          <Icon icon={icons.search} size="sm" className="text-fg-tertiary" />
          <span className="truncate whitespace-pre">{query}</span>
        </div>
      </div>
    </div>
  );
});
CommandPalettePending.displayName = "CommandPalettePending";
