import { openInBrowser, opensInBrowser } from "~/shell/desktop";

/** Where a sign-in to another service goes on. `blocked`: the browser opened no tab for it. */
export interface SignInTab {
  show: (url: string) => void;
  close: () => void;
  blocked: boolean;
}

// A browser opens a tab only on the click itself, before the gateway has named the page; a Kaeso app needs none.
export function openSignInTab(): SignInTab {
  if (opensInBrowser()) return { show: openInBrowser, close: () => undefined, blocked: false };
  const tab = window.open("about:blank", "_blank");
  if (tab) tab.opener = null;
  return {
    show: (url) => {
      if (tab) tab.location.href = url;
    },
    close: () => tab?.close(),
    blocked: !tab,
  };
}
