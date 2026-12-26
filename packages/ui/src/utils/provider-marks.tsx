import { createContext, useContext, type ReactNode } from "react";

/** The mark for an id; `undefined` is no opinion, `null` is no logo at all. */
type MarkOf = (provider: string) => string | null | undefined;

const ProviderMarksContext = createContext<MarkOf>(() => undefined);

/**
 * Names the marks of providers whose id isn't one. Where `markOf` answers `null`, no company's logo is shown or loaded, a
 * model maker's, a client's and a source's included: the tile keeps the neutral icon and its name.
 */
export function ProviderMarksProvider({ markOf, children }: { markOf: MarkOf; children: ReactNode }) {
  return <ProviderMarksContext.Provider value={markOf}>{children}</ProviderMarksContext.Provider>;
}
ProviderMarksProvider.displayName = "ProviderMarksProvider";

export function useProviderMarkOf(): MarkOf {
  return useContext(ProviderMarksContext);
}
