import { createContext } from "react";
import type { CommandListHeight } from "./command-list.js";

/** The height the frame around a list gives it. Apart from the list, so that a frame doesn't bring the list's code. */
export const CommandListHeightContext = createContext<CommandListHeight | null>(null);
