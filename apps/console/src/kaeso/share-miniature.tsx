import { useState } from "react";
import { Button, Skeleton, Text, icons, useTheme } from "@logicplanes/kaeso-ui";
import type { SharedView } from "~/api/generated/types";
import { SharedBody } from "~/features/share/shared-body";
import { periodWords } from "~/features/share/shared-view";
import { t } from "~/i18n";

/** The page a link opens, drawn small from the same component: what somebody sees here is what the other person gets. */
export function ShareMiniature({ v, picture, failed }: { v: SharedView | undefined; picture?: string | undefined; failed: boolean }) {
  const { resolvedTheme } = useTheme();
  const [theme, setTheme] = useState(resolvedTheme);
  const other = theme === "dark" ? "light" : "dark";
  return (
    <figure className="relative h-full min-w-0">
      <div className="shared-miniature" data-theme={theme}>
        {v ? (
          <div inert>
            <SharedBody v={v} picture={picture} />
          </div>
        ) : failed ? (
          <div className="flex h-full items-center justify-center">
            <Text variant="small" tone="secondary">
              {t("kaeso.share.noMiniature", "The page can't be shown here right now")}
            </Text>
          </div>
        ) : (
          <Skeleton className="h-full w-full" />
        )}
      </div>
      <figcaption className="sr-only">
        {v && t("kaeso.share.miniature", "What the other person sees: {title}, {period}", { title: v.title, period: periodWords(v) })}
      </figcaption>
      <Button
        size="sm"
        variant="secondary"
        icon={other === "dark" ? icons.themeDark : icons.themeLight}
        aria-label={other === "dark" ? t("kaeso.share.dark", "Show it in the dark") : t("kaeso.share.light", "Show it in the light")}
        className="absolute top-12 right-12 z-10"
        onClick={() => setTheme(other)}
      />
    </figure>
  );
}
