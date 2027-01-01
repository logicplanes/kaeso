import type { ComponentType } from "react";
import type { IconData, IconProps, IconSize } from "@logicplanes/taso/icon";

export function iconSvg(Icon: ComponentType<IconProps>, icon: IconData, options?: { size?: IconSize; filled?: boolean }): string;
