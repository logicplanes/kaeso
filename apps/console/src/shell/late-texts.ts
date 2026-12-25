import { locale } from "~/i18n";

/** A window of the frame that opens late, once its texts are in too: they load with the first of these windows, not with every page. */
export async function withLateTexts<T>(part: Promise<T>): Promise<T> {
  if (locale() !== "en" && !(await (await import("~/i18n/translated")).lateTexts())) throw new Error("The texts couldn't be fetched.");
  return part;
}
