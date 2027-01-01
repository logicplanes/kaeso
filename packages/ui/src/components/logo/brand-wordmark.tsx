import type { ReactNode } from "react";
import { BrandWordmark as TasoBrandWordmark, type BrandWordmarkProps as TasoBrandWordmarkProps } from "@logicplanes/taso/parts";
import { NavWordmark } from "./nav-wordmark.js";

export type BrandWordmarkProps = Omit<TasoBrandWordmarkProps, "children">;

/** Kaeso's wordmark where an app's bar starts, a link when it has an address. */
export function BrandWordmark({ href, label = "Kaeso", ...props }: BrandWordmarkProps): ReactNode {
  return (
    <TasoBrandWordmark href={href} label={label} {...props}>
      {href ? <NavWordmark decorative /> : <NavWordmark title={label} className="text-fg" />}
    </TasoBrandWordmark>
  );
}
