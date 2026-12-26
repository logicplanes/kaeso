import { forwardRef } from "react";
import { icons } from "../../icons/vocabulary.js";
import { Icon } from "../icon/icon.js";

export const DISCLOSURE_TRIGGER =
  "group/dt relative flex w-full cursor-pointer items-center gap-8 rounded-pill px-12 text-left transition-control focus-ring-inset";

export const DisclosureChevron = forwardRef<HTMLSpanElement>(function DisclosureChevron(_props, ref) {
  return (
    // The glyph sits 5px inside its 16px box, so the box is pulled out by 5px: the glyph ends 12px from the row's end, as the title starts 12px in.
    // Turned it is wider; turning around a point off its centre moves it 2px back, so it ends there open, too.
    <span ref={ref} className="-mx-5 flex shrink-0 text-fg-tertiary transition-control group-hover/dt:text-fg-secondary">
      <Icon
        icon={icons.chevronRight}
        size="sm"
        style={{ transformOrigin: "44% 44%" }}
        className="transition-transform duration-180 ease-move group-data-panel-open/dt:rotate-90"
      />
    </span>
  );
});
DisclosureChevron.displayName = "DisclosureChevron";
