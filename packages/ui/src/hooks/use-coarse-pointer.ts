import { useMediaQuery } from "./use-phone.js";

export const useCoarsePointer = (): boolean => useMediaQuery("(pointer: coarse)");
