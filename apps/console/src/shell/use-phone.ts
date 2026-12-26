import { isPhone, useCompact, useMediaQuery, usePhone as useOnPhone } from "@logicplanes/kaeso-ui/utils";

/** Whether the window is narrower than 640px, where a row's content takes two lines: a phone, or a small window beside its rail. */
export const usePhone = useCompact;

/** How long after a page is drawn what other parts need loads: on a phone everything still loads and draws by then. */
export const later = () => (isPhone() ? 5000 : 1500);

/** On a phone a page has one bar, which holds two controls at most; everywhere else its header stands beside the sidebar. */
export const useBar = useOnPhone;

export const useBelowTablet = () => useMediaQuery("(max-width: 767px)");

export const useBelowDesktop = () => useMediaQuery("(max-width: 1279px)");

/** Where the keys' names need the room of a column more than it does: of when each key ends, and of its owner's name. Both come a little later
    than the window's own steps, since in the app for Mac the page is narrower than in a browser. */
export const useBelowExpiry = () => useMediaQuery("(max-width: 819px)");
export const useBelowOwners = () => useMediaQuery("(max-width: 1319px)");

export const useBelowWide = () => useMediaQuery("(max-width: 1439px)");
