import type { ReactNode } from "react";
import { PhoneMarkupContext } from "../hooks/use-compact.js";

/**
 * What a server draws for a phone. A server knows no window, so components take their wide form there and a phone's once the
 * page runs, which moves a list's rows. Around markup that only a phone gets to see, they have a phone's form from the start.
 */
export function PhoneMarkup({ children }: { children: ReactNode }) {
  return <PhoneMarkupContext value>{children}</PhoneMarkupContext>;
}
PhoneMarkup.displayName = "PhoneMarkup";
