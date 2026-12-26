import { useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { AlertDialog, Button, Dialog, DialogScope, Input, SettingsGroup, SettingsRow, Section, Text } from "@logicplanes/kaeso-ui";
import { toast } from "~/shell/toast";
import { formatDate } from "@logicplanes/kaeso-ui/format";
import { api, data } from "~/api/client";
import { memberViews } from "~/api/queries/invalidation";
import { meQuery } from "~/api/queries/me";
import { useApiMutation } from "~/auth/mutation";
import { useSendsEmail } from "~/auth/sends-email";
import { useSession } from "~/auth/session";
import { LoadFailed } from "~/features/org/load-failed";
import { fieldError } from "~/api/field-error";
import { forgetUserData } from "~/auth/user-data";
import { PictureControl, toPictureUpload } from "~/kaeso/picture";
import { CopyValue, SavedField, refusal, useDraft } from "~/kaeso/setting-controls";
import { SettingsLoading, SettingsPage } from "~/shell/settings-page";
import { disabledUntil } from "~/shell/disabled-until";
import { t } from "~/i18n";
import { NO_SECOND_FACTOR, SecondFactorField, secondFactorBody, secondFactorMissing, type SecondFactorValue } from "./second-factor";
import { useEdited } from "~/kaeso/unsaved";

export function ProfilePage() {
  const me = useQuery(meQuery);
  const m = me.data;
  return (
    <SettingsPage title={t("account.profile", "Profile")} context={t("account.title", "Account")}>
      {me.isError ? (
        <LoadFailed query={me} title={t("account.profileFailed", "Your profile couldn't load")} />
      ) : !m ? (
        <SettingsLoading
          sections={[
            {
              title: t("account.title", "Account"),
              rows: [
                { title: t("account.picture", "Picture"), control: "field" },
                { title: t("common.name", "Name"), control: "field" },
                { title: t("common.email", "Email"), hint: "@", control: "button" },
                { title: t("account.accountId", "Account id"), control: "id" },
                { title: t("common.created", "Created"), control: "value" },
              ],
            },
          ]}
        />
      ) : (
        <>
          <Section spacing="settings" title={t("account.title", "Account")}>
            <SettingsGroup>
              <PictureRow name={m.name} src={m.avatar_url} />
              <NameRow name={m.name} />
              <EmailRow email={m.email ?? ""} twoFactor={m.totp_enabled} />
              <ManagedByRow />
              <SettingsRow
                title={t("account.accountId", "Account id")}
                control={<CopyValue value={m.id} label={t("account.copyAccountId", "Copy account id")} />}
              />
              <SettingsRow title={t("common.created", "Created")} control={<Text tone="secondary">{formatDate(m.created_at)}</Text>} />
            </SettingsGroup>
          </Section>
          <DeleteAccount email={m.email ?? ""} />
        </>
      )}
    </SettingsPage>
  );
}

export function ManagedByRow() {
  const managedBy = useSession().managed_by;
  if (!managedBy) return null;
  return (
    <SettingsRow
      title={t("account.managedBy", "Managed by")}
      description={t("account.managedByHint", "Your address is at its domain; its SSO signs you in fully.")}
      control={<Text tone="secondary">{managedBy.name}</Text>}
    />
  );
}

function PictureRow({ name, src }: { name: string; src: string | null | undefined }) {
  const set = useApiMutation({
    mutationFn: async (file: File) => data(await api.PUT("/platform/v1/me/avatar", { body: await toPictureUpload(file) })),
    invalidates: [["me"], ["session"], memberViews, ["instance", "users"]],
    onSuccess: () => toast.success(t("account.pictureSaved", "Picture saved")),
  });
  const remove = useApiMutation({
    mutationFn: async () => data(await api.DELETE("/platform/v1/me/avatar")),
    invalidates: [["me"], ["session"], memberViews, ["instance", "users"]],
    onSuccess: () => toast(t("account.pictureRemoved", "Picture removed")),
  });
  return (
    <SettingsRow
      title={t("account.picture", "Picture")}
      control={<PictureControl name={name} src={src} onPick={(f) => set.mutate(f)} onRemove={() => remove.mutate()} busy={set.isPending || remove.isPending} />}
    />
  );
}

function NameRow({ name }: { name: string }) {
  const draft = useDraft(name);
  const save = useApiMutation({
    mutationFn: async (next: string) => data(await api.PATCH("/platform/v1/me", { body: { name: next } })),
    invalidates: [["me"], ["session"]],
    onSuccess: () => toast.success(t("account.nameSaved", "Name saved")),
  });
  const next = draft.value.trim();
  return (
    <SettingsRow
      title={t("common.name", "Name")}
      control={
        <SavedField
          changed={draft.changed}
          reason={next ? undefined : t("account.enterName", "Enter a name")}
          error={save.variables === next ? refusal(save.error) : undefined}
          saving={save.isPending}
          onSave={() => {
            draft.edit(next);
            if (next !== name) save.mutate(next);
          }}
          onReset={draft.reset}
        >
          <Input aria-label={t("common.name", "Name")} size="sm" value={draft.value} maxLength={100} onChange={(e) => draft.edit(e.target.value)} />
        </SavedField>
      }
    />
  );
}

function EmailRow({ email, twoFactor }: { email: string; twoFactor: boolean }) {
  const [open, setOpen] = useState(false);
  const [sent, setSent] = useState<string | null>(null);
  const mails = useSendsEmail();
  if (useSession().managed_by)
    return (
      <SettingsRow title={t("common.email", "Email")} description={t("account.emailManaged", "{email}; change it at your identity provider.", { email })} />
    );
  return (
    <>
      <SettingsRow
        title={t("common.email", "Email")}
        description={sent ? t("account.emailPending", "{email} · link sent to {next}", { email, next: sent }) : email}
        control={
          <Button
            size="sm"
            aria-label={t("account.changeEmail", "Change email")}
            {...disabledUntil(mails ? undefined : t("account.changeEmailNoMail", "This install sends no email, so a new address can't be confirmed"))}
            onClick={() => setOpen(true)}
          >
            {t("account.change", "Change")}
          </Button>
        }
      />
      <DialogScope open={open}>
        <ChangeEmailDialog
          open={open}
          twoFactor={twoFactor}
          onOpenChange={setOpen}
          onSent={(next) => {
            setSent(next);
            setOpen(false);
          }}
        />
      </DialogScope>
    </>
  );
}

function ChangeEmailDialog({
  open,
  twoFactor,
  onOpenChange: setOpen,
  onSent,
}: {
  open: boolean;
  twoFactor: boolean;
  onOpenChange: (open: boolean) => void;
  onSent: (email: string) => void;
}) {
  const [next, setNext] = useState("");
  const [factor, setFactor] = useState<SecondFactorValue>(NO_SECOND_FACTOR);
  const unsaved = useEdited([next, factor]);
  const reason = !next.trim() ? t("account.enterNewEmail", "Enter the new address") : twoFactor ? secondFactorMissing(factor) : undefined;
  const ready = !reason;
  const change = useApiMutation({
    mutationFn: async () => data(await api.POST("/platform/v1/me/email", { body: { email: next.trim(), ...(twoFactor ? secondFactorBody(factor) : {}) } })),
    onError: () => setFactor((f) => ({ ...f, code: "" })),
    onSuccess: () => {
      toast.success(t("account.emailLinkSent", "Confirmation link sent; your old address was notified"));
      onSent(next.trim());
    },
  });
  return (
    <Dialog
      busy={change.isPending}
      open={open}
      unsaved={unsaved}
      onOpenChange={setOpen}
      size="sm"
      title={t("account.changeEmail", "Change email")}
      description={t("account.changeEmailHint", "We send a confirmation link to the new address; the change takes effect when you open it.")}
      onSubmit={() => ready && change.mutate()}
      footer={
        <>
          <Dialog.Close>
            <Button>{t("common.cancel", "Cancel")}</Button>
          </Dialog.Close>
          <Button
            variant="primary"
            disabled={!ready}
            {...(reason ? { disabledReason: reason } : {})}
            loading={change.isPending}
            onClick={() => change.mutate()}
          >
            {t("account.sendConfirmation", "Send confirmation link")}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-16">
        <Input
          label={t("account.newEmail", "New email")}
          placeholder={t("org.invite.emailExample", "name@example.com")}
          type="email"
          autoComplete="email"
          value={next}
          onChange={(e) => setNext(e.target.value)}
          autoFocus
          error={fieldError(change.error, "email")}
        />
        {twoFactor && <SecondFactorField value={factor} onChange={setFactor} error={fieldError(change.error, "code")} />}
      </div>
    </Dialog>
  );
}

function DeleteAccount({ email }: { email: string }) {
  const [open, setOpen] = useState(false);
  return (
    <Section spacing="settings">
      <SettingsGroup>
        <SettingsRow
          title={t("account.deleteAccount", "Delete account")}
          description={t("account.deleteHint", "You leave every organization; this can't be undone.")}
          control={
            <Button variant="danger-secondary" size="sm" aria-label={t("account.deleteAccount", "Delete account")} onClick={() => setOpen(true)}>
              {t("common.delete", "Delete")}
            </Button>
          }
        />
      </SettingsGroup>
      <DialogScope open={open}>
        <DeleteAccountDialog email={email} open={open} onOpenChange={setOpen} />
      </DialogScope>
    </Section>
  );
}

function DeleteAccountDialog({ email, open, onOpenChange }: { email: string; open: boolean; onOpenChange: (open: boolean) => void }) {
  const orgs = useSession().memberships.length;
  const queryClient = useQueryClient();
  const remove = useApiMutation({
    mutationFn: async () => {
      await api.DELETE("/platform/v1/me");
    },
    onSuccess: () => {
      queryClient.clear();
      forgetUserData();
      window.location.assign("/sign-in");
    },
    onError: () => onOpenChange(false),
  });
  return (
    <AlertDialog
      open={open}
      onOpenChange={onOpenChange}
      tone="danger"
      title={t("account.deleteConfirm", "Delete your account?")}
      description={t(
        "account.deleteConfirmHint",
        "You leave {count, plural, =0 {every organization} one {# organization} other {# organizations}}, your keys are archived, and history shows “Deleted user”.",
        { count: orgs },
      )}
      confirmLabel={t("account.deleteAccount", "Delete account")}
      confirmText={email}
      loading={remove.isPending}
      onConfirm={() => remove.mutateAsync()}
    />
  );
}
