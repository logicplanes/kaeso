import type { ReactElement, ReactNode } from "react";
import { Popover as BasePopover } from "@base-ui/react/popover";
import { usePhoneSheet } from "../../hooks/use-phone.js";
import { usePhoneSheets } from "../../theme/theme-provider.js";

export interface PopoverProps {
  children: ReactNode;
  open?: boolean | undefined;
  defaultOpen?: boolean | undefined;
  onOpenChange?: ((open: boolean) => void) | undefined;
  trapFocus?: boolean | undefined;
}

export function PopoverRoot({ open, defaultOpen, onOpenChange, trapFocus, children }: PopoverProps) {
  const sheet = usePhoneSheets();
  const phone = usePhoneSheet() && sheet;
  return (
    <BasePopover.Root
      {...(open !== undefined ? { open } : {})}
      {...(defaultOpen !== undefined ? { defaultOpen } : {})}
      {...(onOpenChange ? { onOpenChange: (o: boolean) => onOpenChange(o) } : {})}
      modal={trapFocus && !phone ? "trap-focus" : phone}
    >
      {children}
    </BasePopover.Root>
  );
}
PopoverRoot.displayName = "Popover";

export function PopoverTrigger({ children }: { children: ReactElement }) {
  return <BasePopover.Trigger render={children} />;
}
PopoverTrigger.displayName = "Popover.Trigger";

export function PopoverClose({ children }: { children: ReactElement }) {
  return <BasePopover.Close render={children} />;
}
PopoverClose.displayName = "Popover.Close";
