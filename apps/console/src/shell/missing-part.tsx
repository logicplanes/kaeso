import { useEffect, useEffectEvent, useState, useTransition } from "react";
import { Button, DashboardCell, Empty, icons } from "@logicplanes/kaeso-ui";
import { reloadPage } from "~/kaeso/entered";
import { t } from "~/i18n";
import { wasUpdated } from "./newer";

/** The shell's notice about a missing part, so that whoever caused it can take it back once the part is there after all. */
export const MISSING_PART = "late-part";

export const missingTitle = () => t("shell.late.title", "Part of the console couldn't load");

/** What to do about it: after an update its files are gone for good, and otherwise it is worth another try. */
export const missingHint = (updated: boolean) =>
  updated
    ? t("shell.late.updated", "Kaeso was updated since you opened it. Reload to use the new version.")
    : t("shell.late.connection", "Check your connection and try again. If that doesn't help, reload the page.");

/**
 * Stands where a part that is a page's content couldn't load; a notice alone would leave its place blank. `again` asks for
 * it anew, which also happens by itself once the device is online again. `cell` is for an overview's row.
 */
export function MissingPart({ again, cell, size = cell ? "sm" : "lg" }: { again: () => void; cell?: boolean; size?: "sm" | "lg" }) {
  const [updated, setUpdated] = useState(false);
  // What is on the page stays until the part is in, or another failure: a page that shows its parts together would else give
  // way to its loading shape, also under whoever is typing.
  const [asking, start] = useTransition();
  const ask = () => start(again);
  const online = useEffectEvent(ask);
  useEffect(() => {
    let here = true;
    void wasUpdated().then((is) => here && setUpdated(is));
    const back = () => online();
    window.addEventListener("online", back);
    return () => {
      here = false;
      window.removeEventListener("online", back);
    };
  }, []);
  const reload = (
    <Button variant={updated ? "secondary" : "quiet"} onClick={reloadPage}>
      {t("shell.late.reload", "Reload")}
    </Button>
  );
  const says = (
    <Empty
      size={size}
      tone="error"
      icon={icons.warning}
      title={missingTitle()}
      description={missingHint(updated)}
      actions={
        updated ? (
          reload
        ) : (
          <>
            <Button size="sm" leadingIcon={icons.retry} loading={asking} onClick={ask}>
              {t("common.tryAgain", "Try again")}
            </Button>
            {reload}
          </>
        )
      }
    />
  );
  return cell ? <DashboardCell className="col-span-full">{says}</DashboardCell> : says;
}
