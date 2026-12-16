import { useEffect } from "react";
import { useTab } from "./tabs/context";

export function usePageTitle(page: string, context?: string, { project = false }: { project?: boolean } = {}): void {
  const tab = useTab();
  const title = [page, context, "Kaeso"].filter(Boolean).join(" · ");
  // A window's tab takes the title while its page renders, in front or not; the window's title follows the tab in front.
  // A project's name goes into its tab too, or its Overview couldn't be told from the organization's or another project's.
  tab?.report(project ? [page, context].filter(Boolean).join(" · ") : page, title);
  useEffect(() => {
    if (!tab) document.title = title;
  }, [tab, title]);
}
