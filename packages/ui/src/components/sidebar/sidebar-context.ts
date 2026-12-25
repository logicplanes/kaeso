import { createContext, useContext } from "react";

export const SidebarFloatingContext = createContext(false);
export const SidebarSheetContext = createContext<{ close: () => void; peek: boolean; open?: boolean | undefined } | null>(null);

/** Whether an app's sidebar is being drawn in the sheet a phone opens, where a menu made for a phone takes its place. */
export const useInNavigationSheet = (): boolean => useContext(SidebarFloatingContext);

const noSheet = { open: false, close: () => undefined };

/** That sheet: whether it is open, since its content is built before and starts anew each time, and how to close it. */
export function useNavigationSheet(): { open: boolean; close: () => void } {
  const sheet = useContext(SidebarSheetContext);
  return sheet ? { open: sheet.open ?? false, close: sheet.close } : noSheet;
}
