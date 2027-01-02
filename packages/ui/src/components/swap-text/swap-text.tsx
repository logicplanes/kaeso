import { forwardRef, type HTMLAttributes, type ReactNode } from "react";
import { SwapText as TasoSwapText } from "@logicplanes/taso/parts";

export interface SwapTextProps extends Omit<HTMLAttributes<HTMLSpanElement>, "children"> {
  children: ReactNode;
  reserve: ReactNode[];
  align?: "center" | "start" | undefined;
  wrap?: boolean | undefined;
}

/** Used inside Kaeso; no component to choose. */
export const SwapText = forwardRef<HTMLSpanElement, SwapTextProps>(function SwapText({ align = "center", wrap = false, ...props }, ref) {
  return <TasoSwapText ref={ref} align={align} wrap={wrap} {...props} />;
});
SwapText.displayName = "SwapText";
