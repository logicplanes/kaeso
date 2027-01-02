import { instanceOrigin } from "~/auth/addresses";
import { openLink, opensInBrowser } from "~/shell/desktop";

/** Where a sign-in to another service goes on. `show` is false when nothing opened, and the person needs a link. */
export interface SignInTab {
  show: (url: string) => boolean;
  close: () => void;
}

/** False where the page has to open it: in a browser, in an earlier app, and for an address of this install. */
export function openInBrowser(url: string): boolean {
  if (!opensInBrowser() || new URL(url).origin === instanceOrigin()) return false;
  openLink(url);
  return true;
}

// A browser opens a tab only on the click itself, before the gateway has named the page; a Kaeso app needs none.
export function openSignInTab(): SignInTab {
  if (opensInBrowser()) return { show: openInBrowser, close: () => undefined };
  const tab = window.open("about:blank", "_blank");
  if (tab) tab.opener = null;
  return {
    show: (url) => {
      if (tab) tab.location.href = url;
      return !!tab;
    },
    close: () => tab?.close(),
  };
}
