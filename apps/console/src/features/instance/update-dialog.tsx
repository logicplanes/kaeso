import { useQueryClient } from "@tanstack/react-query";
import { Dialog, DialogScope, Link, Text } from "@logicplanes/kaeso-ui";
import { api, data } from "~/api/client";
import type { UpdateJobView } from "~/api/generated/types";
import { useApiMutation } from "~/auth/mutation";
import { BACKUP_DOCS } from "./update-words";
import { t } from "~/i18n";

interface UpdateDialogProps {
  version: string;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onStarted: (job: UpdateJobView) => void;
}

function Question({ version, open, onOpenChange, onStarted }: UpdateDialogProps) {
  const queryClient = useQueryClient();
  const start = useApiMutation({
    mutationFn: async () => data(await api.POST("/platform/v1/instance/updates/apply", { body: { version } })),
    invalidates: [["instance", "updates"]],
    onSuccess: (job) => {
      onStarted(job);
      onOpenChange(false);
    },
    // A newer release came in since the page loaded: show it, so the page offers that one.
    onError: (error) => {
      if (error.status !== 422 || error.param !== "version") return;
      void queryClient.invalidateQueries({ queryKey: ["instance", "updates"] });
      onOpenChange(false);
    },
  });
  return (
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      busy={start.isPending}
      title={t("instance.updates.confirmTitle", "Update to Kaeso {version}?", { version })}
      description={t("instance.updates.confirmHint", "Kaeso is unavailable for about a minute; apps get an error that asks them to try again.")}
      onSubmit={() => start.mutate()}
      submitLabel={t("instance.updates.updateNow", "Update now")}
    >
      <div className="flex flex-col gap-12">
        <Text>
          {t(
            "instance.updates.backup",
            "Back up PostgreSQL and ClickHouse first: once the new version has migrated them, going back means restoring those backups.",
          )}{" "}
          <Link variant="action" href={BACKUP_DOCS} external>
            {t("instance.updates.howBackup", "How to back up")}
          </Link>
        </Text>
        <Text tone="secondary">
          {t(
            "instance.updates.verifyNote",
            "The updater installs only images built and signed by Kaeso's release workflow; if the new version doesn't start, it goes back to this one unless the database was already migrated.",
          )}
        </Text>
        <Text tone="secondary">{t("instance.updates.signInFirst", "When your last sign-in isn't recent, Kaeso asks you to sign in again first.")}</Text>
      </div>
    </Dialog>
  );
}

/** What Update now asks first; the page behind it shows the notes, and then the steps. */
export function UpdateDialog(props: UpdateDialogProps) {
  return (
    <DialogScope open={props.open}>
      <Question {...props} />
    </DialogScope>
  );
}
