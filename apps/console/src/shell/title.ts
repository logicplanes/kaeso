import { useEffect } from "react";
import { useTab } from "./tabs/context";

export function usePageTitle(page: string, context?: string): void {
  const tab = useTab();
  const title = [page, context, "Kaeso"].filter(Boolean).join(" · ");
  // A window's tab takes the title while its page renders, in front or not; the window's title follows the tab in front.
  tab?.report(page, title);
  useEffect(() => {
    if (!tab) document.title = title;
  }, [tab, title]);
}
