import { useEffect, useState } from "react";
import { Text, TextAction } from "@logicplanes/kaeso-ui";
import { formatRelative } from "@logicplanes/kaeso-ui/format";
import { api, data } from "~/api/client";
import type { UpdatesView } from "~/api/generated/types";
import { useApiMutation } from "~/auth/mutation";
import { toast } from "~/shell/toast";
import { t } from "~/i18n";

export const Dot = () => (
  <Text aria-hidden tone="tertiary">
    ·
  </Text>
);

/** The time, again every `ms` while the page stands open, so "2 min ago" stays true. */
export function useNow(ms: number): number {
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    const id = setInterval(() => setNow(Date.now()), ms);
    return () => clearInterval(id);
  }, [ms]);
  return now;
}

export function CheckNow() {
  const check = useApiMutation({
    mutationFn: async () => data(await api.POST("/platform/v1/instance/updates/check")),
    invalidates: [["instance", "updates"]],
    onSuccess: (after) => {
      if (after.check.error) toast.error(t("instance.updates.checkFailed", "The last release check failed; Kaeso tries again shortly."));
      else if (after.latest) toast.success(t("instance.updates.found", "Kaeso {version} is out", { version: after.latest.version }));
      else toast.success(t("instance.updates.noneNewer", "Kaeso is up to date"));
    },
  });
  return (
    <TextAction loading={check.isPending} onClick={() => check.mutate()}>
      {t("instance.updates.checkNow", "Check now")}
    </TextAction>
  );
}

/** When Kaeso last looked for releases, and the way to look now. */
export function CheckLine({ u, small = false }: { u: UpdatesView; small?: boolean }) {
  const now = useNow(15_000);
  const at = u.check.last_checked_at;
  // A server whose clock is ahead of the reader's hasn't checked in the future.
  const checked = at && new Date(Math.min(Date.parse(at), now));
  return (
    <Text variant={small ? "small" : "body"} tone="secondary" className="inline-flex flex-wrap items-center gap-x-8">
      <span>
        {!u.settings.check
          ? t("instance.updates.checksOff", "Release checks are off in the configuration")
          : checked
            ? t("instance.updates.checked", "Checked {when}", { when: formatRelative(checked, now) })
            : t("instance.updates.notChecked", "Not checked yet")}
      </span>
      <Dot />
      <CheckNow />
    </Text>
  );
}
