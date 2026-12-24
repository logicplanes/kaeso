import { createContext, useContext } from "react";

/** Whether menus, selects and popovers come from the foot of a phone's screen; `ThemeProvider`'s `sheetsOnPhone` sets it. */
export const PhoneSheetsContext = createContext(true);
export const usePhoneSheets = (): boolean => useContext(PhoneSheetsContext);
