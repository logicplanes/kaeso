import { useState } from "react";
import { Button, Dialog, DialogScope, Input, SettingsGroup, SettingsRow, Section, Text } from "@logicplanes/kaeso-ui";
import { api, data } from "~/api/client";
import type { SettingsView } from "~/api/generated/types";
import { useApiMutation } from "~/auth/mutation";
import { toast } from "~/shell/toast";
import { disabledUntil } from "~/shell/disabled-until";
import { t } from "~/i18n";
import { useEdited } from "~/kaeso/unsaved";

const transportName = (transport: string) =>
  transport === "smtp" ? t("instance.transportSmtp", "SMTP server") : transport === "log" ? t("instance.transportLog", "None") : transport;

const transportHint = (transport: string) =>
  transport === "log" ? t("instance.transportLogHint", "No email leaves this install; the gateway's log only names the kind of each.") : undefined;

export function Mail({ settings }: { settings: SettingsView }) {
  const [open, setOpen] = useState(false);
  const mail = settings.mail;
  return (
    <Section spacing="settings" title={t("instance.mail", "Mail")} description={t("instance.setInConfig", "Set in the gateway's configuration.")}>
      <SettingsGroup>
        <SettingsRow
          title={t("instance.transport", "Transport")}
          description={transportHint(mail.transport)}
          control={<Text tone="secondary">{transportName(mail.transport)}</Text>}
        />
        {mail.host && <SettingsRow title={t("instance.host", "Host")} control={<Text tone="secondary">{`${mail.host}:${mail.port}`}</Text>} />}
        <SettingsRow title={t("instance.from", "From")} control={<Text tone="secondary">{mail.from}</Text>} />
        <SettingsRow
          title={t("instance.sendTestEmail", "Send test email")}
          description={t("instance.sendTestEmailHint", "To you, or to an address you enter.")}
          control={
            <Button
              size="sm"
              aria-label={t("instance.sendTestEmail", "Send test email")}
              {...disabledUntil(mail.transport === "log" ? t("instance.testEmailNeedsSmtp", "Set KAESO_MAIL_TRANSPORT and KAESO_SMTP_HOST first") : undefined)}
              onClick={() => setOpen(true)}
            >
              {t("instance.sendTestEmailShort", "Send")}
            </Button>
          }
        />
      </SettingsGroup>
      <DialogScope open={open}>
        <TestEmailDialog open={open} onOpenChange={setOpen} />
      </DialogScope>
    </Section>
  );
}

function TestEmailDialog({ open, onOpenChange: setOpen }: { open: boolean; onOpenChange: (open: boolean) => void }) {
  const [to, setTo] = useState("");
  const unsaved = useEdited([to]);
  const send = useApiMutation({
    mutationFn: async () => data(await api.POST("/platform/v1/instance/settings/test-email", { body: to.trim() ? { to: to.trim() } : {} })),
    onSuccess: (r) => {
      setOpen(false);
      toast.success(t("instance.testEmailSent", "Test email sent to {email}", { email: r.to }));
    },
  });
  const reason =
    to.trim() && !/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(to.trim()) ? t("instance.emailOrEmpty", "Enter an email address, or leave it empty") : undefined;
  return (
    <Dialog
      busy={send.isPending}
      open={open}
      unsaved={unsaved}
      onOpenChange={setOpen}
      size="sm"
      title={t("instance.sendTestEmail", "Send test email")}
      onSubmit={() => !reason && send.mutate()}
      footer={
        <>
          <Dialog.Close>
            <Button>{t("common.cancel", "Cancel")}</Button>
          </Dialog.Close>
          <Button variant="primary" disabled={!!reason} {...(reason ? { disabledReason: reason } : {})} loading={send.isPending} onClick={() => send.mutate()}>
            {t("instance.sendTestEmail", "Send test email")}
          </Button>
        </>
      }
    >
      <Input
        label={t("instance.recipient", "Recipient")}
        optional
        description={t("instance.recipientHint", "Leave it empty to send it to yourself.")}
        type="email"
        autoComplete="off"
        value={to}
        onChange={(e) => setTo(e.target.value)}
        autoFocus
      />
    </Dialog>
  );
}
