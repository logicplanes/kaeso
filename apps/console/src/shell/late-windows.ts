import { locale } from "~/i18n";
import { lateWindows } from "~/i18n/late";

/** A window of the frame that opens late, once its texts are in too: they load with the first of these windows, not with every page. */
export async function withLateTexts<T>(part: Promise<T>): Promise<T> {
  lateWindows.opened = true;
  if (locale() !== "en" && !(await (await import("~/i18n/translated")).lateTexts())) throw new Error("The texts couldn't be fetched.");
  return part;
}

// In a file of their own, so a host that is part of the first load names this one alone.
export const palette = () => withLateTexts(import("./palette-ui"));
export const phoneSearch = () => withLateTexts(import("./phone-search"));
export const feedbackDialog = () => withLateTexts(import("./feedback-dialog"));
export const shortcutSheet = () => withLateTexts(import("./shortcut-sheet"));
export const usageReportNotice = () => withLateTexts(import("./usage-report-notice"));
export const whatsNewDialog = () => withLateTexts(import("./whats-new-dialog"));
export const announcements = () => withLateTexts(import("./announcements-dialog"));
export const shareDialog = () => withLateTexts(import("~/kaeso/share-dialog"));
