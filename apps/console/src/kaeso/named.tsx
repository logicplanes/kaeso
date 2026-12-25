import type { ReactNode } from "react";
import { Text } from "@logicplanes/kaeso-ui";

/** What a dialog is about, by its name, in the sentence under the title: a title says the act, so a long name never fills it. */
export function Named({ children }: { children: ReactNode }) {
  return (
    <Text weight="medium" className="wrap-anywhere">
      {children}
    </Text>
  );
}
