import type { ComponentType } from "react";
import type { IconData, IconProps, IconSize } from "../src/components/icon/icon.js";

export function iconSvg(Icon: ComponentType<IconProps>, icon: IconData, options?: { size?: IconSize; filled?: boolean }): string;
