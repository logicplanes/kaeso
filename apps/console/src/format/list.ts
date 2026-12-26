import { locale } from "~/i18n";

/** "a, b, and c" in the console's language. */
export const listOf = (items: string[]): string => new Intl.ListFormat(locale(), { type: "conjunction" }).format(items);
