import { useQueryClient } from "@tanstack/react-query";
import { Fragment, useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { apply, change, load, showsWith, storedChoice, type Loaded, type Locale } from "./index";

export function I18nProvider({ initial, children }: { initial: Loaded; children: ReactNode }) {
  const [loaded, setLoaded] = useState(initial);
  const shown = useRef(initial.locale);
  const latest = useRef(0);
  const queryClient = useQueryClient();
  const show = useCallback(
    async (locale: Locale, instead?: "en") => {
      const ask = ++latest.current;
      const next = await load(locale, instead);
      if (ask !== latest.current) return;
      apply(next);
      if (shown.current === next.locale) return;
      shown.current = next.locale;
      setLoaded(next);
      void queryClient.invalidateQueries();
    },
    [queryClient],
  );
  useEffect(() => showsWith(show), [show]);

  useEffect(() => {
    const follow = () => {
      if (storedChoice() === "auto") void change("auto");
    };
    window.addEventListener("languagechange", follow);
    return () => window.removeEventListener("languagechange", follow);
  }, []);

  const page = <Fragment key={loaded.locale}>{children}</Fragment>;
  return loaded.provider ? (
    <loaded.provider locale={loaded.locale} messages={loaded.ui}>
      {page}
    </loaded.provider>
  ) : (
    page
  );
}
