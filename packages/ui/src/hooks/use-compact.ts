import { createContext, useContext } from "react";
import { PHONE, useMediaQuery } from "./use-phone.js";

// Beside use-phone.ts, not in it: menus and dialogs only open in a browser, so they don't carry this along.
/** Where a sidebar without a rail stands beside the page: from 768px, but on no phone held sideways. The variant `beside` in kaeso.css. */
export const BESIDE = "(min-width: 768px) and (min-height: 480px), (min-width: 768px) and (pointer: fine)";

/** Whether a server draws this for a phone (`PhoneMarkup`). */
export const PhoneMarkupContext = createContext(false);

/** Whether this is a phone: it has a menu of its own in place of the sidebar. */
export const usePhone = (): boolean => useMediaQuery(PHONE, useContext(PhoneMarkupContext));

/** Whether the window is narrower than 640px, where a row's content takes two lines. */
export const useCompact = (): boolean => useMediaQuery("(max-width: 639px)", useContext(PhoneMarkupContext));
