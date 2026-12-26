import { useEffect } from "react";
import { useSession } from "~/auth/session";
import { change, storedChoice } from "./index";

/** Follows a language chosen elsewhere while the console is open; the first page waits for the account's (`routes/_app.tsx`). */
export function LocaleSync() {
  const { locale } = useSession();
  useEffect(() => {
    if (locale !== storedChoice()) void change(locale);
  }, [locale]);
  return null;
}
