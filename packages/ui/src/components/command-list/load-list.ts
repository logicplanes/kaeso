import { lazyModule, preload } from "../../utils/lazy-module.js";

export const commandList = lazyModule(() => import("./command-list.js"), { base: () => import.meta.url });

/** Fetches the code of the searchable lists. The buttons that open one do it themselves; a dialog that starts with one asks for it early. */
export const preloadCommandList = (): void => preload(commandList);
