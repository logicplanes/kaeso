import { forwardRef, type ButtonHTMLAttributes, type ReactNode } from "react";
import { LazyMenu } from "@logicplanes/taso/parts";

// Its own component, so the tooltip and the menu each hand their props to the one button.
export const MenuButton = forwardRef<
  HTMLButtonElement,
  ButtonHTMLAttributes<HTMLButtonElement> & {
    side: "bottom" | "right";
    align: "start" | "end";
    header?: ReactNode | undefined;
    menu: ReactNode;
    onOpenChange: (open: boolean) => void;
    "data-force"?: string | undefined;
  }
>(function AppSidebarMenuButton({ side, align, header, menu, onOpenChange, ...button }, ref) {
  return (
    <LazyMenu
      side={side}
      align={align}
      width="auto"
      header={header}
      footer={undefined}
      onOpenChange={onOpenChange}
      trigger={<button ref={ref} type="button" {...button} />}
    >
      {menu}
    </LazyMenu>
  );
});
MenuButton.displayName = "AppSidebar.MenuButton";
