import { Button, icons } from "@logicplanes/kaeso-ui";
import { t } from "~/i18n";
import { useBar, usePhone } from "~/shell/use-phone";
import { PhoneActions } from "./phone-actions";
import type { ShareTarget } from "./share-button";
import { Late } from "~/shell/late";
import { lazyReady } from "~/shell/lazy-ready";

// The button loads with its page's other lazy parts, so the pages that offer it keep their bundle budgets.
const ShareButton = lazyReady(() => import("./share-button").then((m) => m.ShareButton));

export function ShareTrigger({
  compact,
  quiet,
  disabled,
  disabledReason,
  onClick,
}: {
  compact?: boolean | undefined;
  quiet?: boolean | undefined;
  disabled: boolean;
  disabledReason?: string | undefined;
  onClick?: (() => void) | undefined;
}) {
  const bar = useBar();
  const small = usePhone();
  // In the bar of a small window sharing waits behind "…", with whatever else a page can do.
  if (bar && (compact || quiet))
    return (
      <PhoneActions
        items={[
          {
            label: t("kaeso.share.share", "Share"),
            icon: icons.alias,
            disabled,
            ...(disabledReason ? { reason: disabledReason } : {}),
            onClick,
          },
        ]}
      />
    );
  const state = { disabled, ...(disabledReason ? { disabledReason } : {}), ...(onClick ? { onClick } : {}) };
  // Beside the rail of a small window its picture is enough, so the page keeps its name.
  return quiet || (small && !bar) ? (
    <Button size="sm" variant="quiet" icon={icons.alias} aria-label={t("kaeso.share.share", "Share")} {...state} />
  ) : (
    <Button size="sm" leadingIcon={icons.alias} {...state}>
      {t("kaeso.share.share", "Share")}
    </Button>
  );
}

export function Share({ org, target, ...look }: { org: string; target: ShareTarget; compact?: boolean | undefined; quiet?: boolean | undefined }) {
  return (
    // While its code loads, the button stands disabled in its place, as it does until the link policy is in, so the header doesn't move.
    <Late stays fallback={<ShareTrigger {...look} disabled />}>
      <ShareButton org={org} target={target} {...look} />
    </Late>
  );
}

/** The last `days` days up to today, UTC, as a period to share. */
export function lastDays(days: number, now = new Date()): { from: string; to: string } {
  const to = now.toISOString().slice(0, 10);
  const from = new Date(Date.parse(`${to}T00:00:00Z`) - (days - 1) * 86_400_000).toISOString().slice(0, 10);
  return { from, to };
}
