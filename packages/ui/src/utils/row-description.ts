import { createContext, useContext } from "react";
import { useInDialog } from "./inset.js";

/** The id of a settings row's description: its control is described by it, so a screen reader says both. */
export const RowDescription = createContext<string | undefined>(undefined);

// A dialog the control opens is no longer the row's control.
export function useRowDescription(): string | undefined {
  const id = useContext(RowDescription);
  return useInDialog() ? undefined : id;
}
