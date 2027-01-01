import type { ReactNode } from "react";
import { ThemeProvider as TasoThemeProvider, createThemeScript, type ThemeProviderProps as TasoThemeProviderProps } from "@logicplanes/taso/theme";
import { STORAGE_PREFIX } from "../utils/stored-as-kaeso.js";

export const THEME_STORAGE_KEY = `${STORAGE_PREFIX}:theme`;
/** The script for the page's head that sets the stored theme before the first paint. */
export const themeScript: string = /* @__PURE__ */ createThemeScript(STORAGE_PREFIX);

export type ThemeProviderProps = Omit<TasoThemeProviderProps, "storagePrefix">;

/** What people chose is stored under Kaeso's own names, as it was before the general components moved to Taso. */
export function ThemeProvider(props: ThemeProviderProps): ReactNode {
  return <TasoThemeProvider {...props} storagePrefix={STORAGE_PREFIX} />;
}
