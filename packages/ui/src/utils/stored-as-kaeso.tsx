import type { ReactNode } from "react";
import { StoragePrefixProvider } from "@logicplanes/taso/parts";

export const STORAGE_PREFIX = "kaeso";

/** What the parts inside remember is stored under Kaeso's own names, with or without a `ThemeProvider` around them. */
export const StoredAsKaeso = ({ children }: { children: ReactNode }): ReactNode => (
  <StoragePrefixProvider value={STORAGE_PREFIX}>{children}</StoragePrefixProvider>
);
