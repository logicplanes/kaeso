import { cloneElement, createContext, useContext, useMemo, type ReactElement, type ReactNode } from "react";
import { Popover as BasePopover } from "@base-ui/react/popover";
import { usePhoneSheet } from "../../hooks/use-phone.js";
import { usePhoneSheets } from "../../theme/theme-provider.js";

export interface PopoverProps {
  children: ReactNode;
  open?: boolean | undefined;
  defaultOpen?: boolean | undefined;
  onOpenChange?: ((open: boolean) => void) | undefined;
  trapFocus?: boolean | undefined;
  inline?: boolean | undefined;
}

/** What the content has to know of its popover. */
export const PopoverContext = createContext<{ inline: boolean; trapFocus: boolean }>({ inline: false, trapFocus: false });

export function PopoverRoot({ inline = false, open, defaultOpen, onOpenChange, trapFocus = false, children }: PopoverProps) {
  const sheet = usePhoneSheets();
  const phone = usePhoneSheet() && sheet;
  const context = useMemo(() => ({ inline, trapFocus }), [inline, trapFocus]);
  const content = <PopoverContext value={context}>{children}</PopoverContext>;
  if (inline) return content;
  return (
    <BasePopover.Root
      {...(open !== undefined ? { open } : {})}
      {...(defaultOpen !== undefined ? { defaultOpen } : {})}
      {...(onOpenChange ? { onOpenChange: (o: boolean) => onOpenChange(o) } : {})}
      modal={trapFocus && !phone ? "trap-focus" : phone}
    >
      {content}
    </BasePopover.Root>
  );
}
PopoverRoot.displayName = "Popover";

export function PopoverTrigger({ children }: { children: ReactElement }) {
  // Drawn open in its place there is nothing to open: the button only looks as it does then.
  if (useContext(PopoverContext).inline) return cloneElement(children as ReactElement<{ "data-popup-open"?: string | undefined }>, { "data-popup-open": "" });
  return <BasePopover.Trigger render={children} />;
}
PopoverTrigger.displayName = "Popover.Trigger";

export function PopoverClose({ children }: { children: ReactElement }) {
  return useContext(PopoverContext).inline ? children : <BasePopover.Close render={children} />;
}
PopoverClose.displayName = "Popover.Close";
