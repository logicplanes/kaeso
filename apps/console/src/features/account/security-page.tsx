import { useCallback, useEffect, useRef, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import {
  AlertDialog,
  Button,
  Checkbox,
  CodeBlock,
  CopyButton,
  Dialog,
  DialogScope,
  Field,
  Code,
  Link,
  OTPInput,
  QRCode,
  Input,
  SettingsGroup,
  SettingsRow,
  Section,
  Skeleton,
  Text,
} from "@logicplanes/kaeso-ui";
import { toast } from "~/shell/toast";
import { api, data } from "~/api/client";
import { meQuery, ssoLinksQuery } from "~/api/queries/me";
import { useApiMutation, withSignInAgain } from "~/auth/mutation";
import { useSendsEmail } from "~/auth/sends-email";
import { useSession } from "~/auth/session";
import { confirmWaysQuery, emailPasswordLink } from "~/auth/sign-in-api";
import { NO_SECOND_FACTOR, SecondFactorField, secondFactorBody, secondFactorMissing, secondFactorReady, type SecondFactorValue } from "./second-factor";
import { LoadFailed } from "~/features/org/load-failed";
import { fieldError } from "~/api/field-error";
import { passwordHint, passwordOk } from "~/features/public/form";
import { SettingsLoading, SettingsPage } from "~/shell/settings-page";
import { t } from "~/i18n";
import { tRich } from "~/i18n/rich";
import { Named } from "~/kaeso/named";
import { common } from "~/i18n/common";
import { useEdited } from "~/kaeso/unsaved";

export function SecurityPage() {
  const me = useQuery(meQuery);
  const m = me.data;
  return (
    <SettingsPage title={t("account.security", "Security")} context={t("account.title", "Account")}>
      {me.isError ? (
        <LoadFailed query={me} title={t("account.securityFailed", "Your security settings couldn't load")} />
      ) : !m ? (
        <SettingsLoading
          sections={[
            {
              title: t("account.signIn", "Sign-in"),
              description: t("account.signInHint", "Single sign-on leaves the second factor to your provider."),
              rows: [
                { title: t("account.password", "Password"), hint: t("account.passwordHint", "Changing it signs out your other sessions."), control: "button" },
                {
                  title: t("account.twoFactor", "Two-factor authentication"),
                  hint: t("account.authenticatorOff", "Off; signing in needs only the password or a sign-in link."),
                  control: "button",
                },
              ],
            },
          ]}
        />
      ) : (
        <>
          <Section
            spacing="settings"
            title={t("account.signIn", "Sign-in")}
            description={t("account.signInHint", "Single sign-on leaves the second factor to your provider.")}
          >
            <SettingsGroup>
              <PasswordRow hasPassword={m.has_password} email={m.email} />
              <TwoFactorRows enabled={m.totp_enabled} codesLeft={m.recovery_codes_left} />
            </SettingsGroup>
          </Section>
          <SingleSignOnSection />
        </>
      )}
    </SettingsPage>
  );
}

function PasswordRow({ hasPassword, email }: { hasPassword: boolean; email: string | null | undefined }) {
  const [open, setOpen] = useState(false);
  const { session, managed_by: managedBy } = useSession();
  const mails = useSendsEmail();
  const confinedSso = session.method === "oidc" && (!managedBy || session.sso_org !== managedBy.org);
  const linkTo = !hasPassword && confinedSso ? email : undefined;
  const control = linkTo ? (
    <EmailPasswordLink email={linkTo} />
  ) : (
    <Button
      size="sm"
      aria-label={hasPassword ? t("account.changePassword", "Change password") : t("account.setPassword", "Set password")}
      onClick={() => setOpen(true)}
    >
      {hasPassword ? t("account.change", "Change") : t("account.set", "Set")}
    </Button>
  );
  return (
    <>
      <SettingsRow
        title={t("account.password", "Password")}
        description={
          hasPassword
            ? t("account.passwordHint", "Changing it signs out your other sessions.")
            : linkTo
              ? mails
                ? t("account.passwordByEmail", "Not set; set one through a link sent to your email.")
                : t("account.passwordByEmailNoMail", "Not set; this install sends no email, so ask its operator for a link to set one.")
              : t("account.passwordNotSet", "Not set; you sign in with a link or SSO.")
        }
        control={control}
      />
      <DialogScope open={open}>
        <PasswordDialog hasPassword={hasPassword} email={email} open={open} onOpenChange={setOpen} />
      </DialogScope>
    </>
  );
}

function EmailPasswordLink({ email }: { email: string }) {
  const ways = useQuery(confirmWaysQuery());
  const send = useApiMutation({
    mutationFn: () => emailPasswordLink(email),
    onSuccess: () => toast(t("account.passwordLinkSent", "Link sent to {email}", { email })),
  });
  if (!ways.data?.set_password) return null;
  return (
    <Button size="sm" loading={send.isPending} onClick={() => send.mutate()}>
      {t("account.emailPasswordLink", "Email me a link")}
    </Button>
  );
}

function PasswordDialog({
  hasPassword,
  email,
  open,
  onOpenChange: setOpen,
}: {
  hasPassword: boolean;
  email: string | null | undefined;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const [current, setCurrent] = useState("");
  const [next, setNext] = useState("");
  const [revokeAgents, setRevokeAgents] = useState(false);
  const unsaved = useEdited([current, next, revokeAgents]);
  const save = useApiMutation({
    mutationFn: async () =>
      data(
        await api.POST("/platform/v1/me/password", {
          body: { new_password: next, ...(hasPassword ? { current_password: current } : {}), ...(revokeAgents ? { revoke_agents: true } : {}) },
        }),
      ),
    invalidates: [["me"], ["me", "sessions"], ["me", "agents"]],
    onSuccess: () => {
      setOpen(false);
      toast.success(
        revokeAgents
          ? hasPassword
            ? t("account.passwordChangedAgentsRevoked", "Password changed; other sessions and your agents signed out")
            : t("account.passwordSetAgentsRevoked", "Password set; other sessions and your agents signed out")
          : hasPassword
            ? t("account.passwordChanged", "Password changed; other sessions signed out")
            : t("account.passwordSet", "Password set; other sessions signed out"),
      );
    },
  });
  const reason =
    hasPassword && !current
      ? t("account.enterCurrentPassword", "Enter your current password")
      : passwordOk(next)
        ? undefined
        : t("account.enterNewPassword", "Enter a new password of 12 to 128 characters");
  const ready = !reason;
  return (
    <Dialog
      busy={save.isPending}
      open={open}
      unsaved={unsaved}
      onOpenChange={setOpen}
      size="sm"
      title={hasPassword ? t("account.changePassword", "Change password") : t("account.setAPassword", "Set a password")}
      onSubmit={() => ready && save.mutate()}
      footer={
        <>
          <Dialog.Close>
            <Button>{t("common.cancel", "Cancel")}</Button>
          </Dialog.Close>
          <Button variant="primary" disabled={!ready} {...(reason ? { disabledReason: reason } : {})} loading={save.isPending} onClick={() => save.mutate()}>
            {hasPassword ? t("account.changePassword", "Change password") : t("account.setPassword", "Set password")}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-16">
        {email && <input type="email" name="username" autoComplete="username" value={email} readOnly hidden />}
        {hasPassword && (
          <Input
            type="password"
            label={t("account.currentPassword", "Current password")}
            autoComplete="current-password"
            value={current}
            onChange={(e) => setCurrent(e.target.value)}
            autoFocus
            error={fieldError(save.error, "current_password")}
          />
        )}
        <Input
          type="password"
          label={t("account.newPassword", "New password")}
          autoComplete="new-password"
          description={passwordHint(next)}
          value={next}
          onChange={(e) => setNext(e.target.value)}
          error={fieldError(save.error, "new_password")}
        />
        <Checkbox
          label={t("account.revokeAgents", "Also disconnect my agents")}
          description={t("account.revokeAgentsHint", "Revokes every agent you authorized, in case someone else connected one to your account.")}
          checked={revokeAgents}
          onCheckedChange={setRevokeAgents}
        />
      </div>
    </Dialog>
  );
}

interface TwoFactorState {
  open: boolean;
  codes: string[] | null;
}

const TWO_FACTOR_CLOSED: TwoFactorState = { open: false, codes: null };

function TwoFactorRows({ enabled, codesLeft }: { enabled: boolean; codesLeft: number }) {
  const queryClient = useQueryClient();
  const [twoFactor, setTwoFactor] = useState<TwoFactorState>(TWO_FACTOR_CLOSED);
  const [turningOff, setTurningOff] = useState(false);
  const [regenerating, setRegenerating] = useState(false);
  const regenerated = useCallback((codes: string[]) => {
    setRegenerating(false);
    setTwoFactor({ open: true, codes });
  }, []);
  const closeTwoFactor = useCallback(() => setTwoFactor(TWO_FACTOR_CLOSED), []);
  return (
    <>
      {enabled ? (
        <>
          <SettingsRow
            title={t("account.twoFactor", "Two-factor authentication")}
            description={t("account.authenticatorOn", "On, so organizations that require it accept your sign-ins.")}
            control={
              <Button size="sm" variant="danger-secondary" onClick={() => setTurningOff(true)}>
                {t("account.turnOff", "Turn off")}
              </Button>
            }
          />
          <SettingsRow
            title={t("account.recoveryCodes", "Recovery codes")}
            description={t("account.recoveryCodesLeft", "{count} of 10 left; each works for one sign-in.", { count: codesLeft })}
            control={
              <Button size="sm" onClick={() => setRegenerating(true)}>
                {t("account.regenerate", "Regenerate")}
              </Button>
            }
          />
        </>
      ) : (
        <SettingsRow
          title={t("account.twoFactor", "Two-factor authentication")}
          description={t("account.authenticatorOff", "Off; signing in needs only the password or a sign-in link.")}
          control={
            <Button size="sm" onClick={() => setTwoFactor({ open: true, codes: null })}>
              {t("account.setUp", "Set up")}
            </Button>
          }
        />
      )}
      <DialogScope open={twoFactor.open}>
        <TwoFactorDialog
          open={twoFactor.open}
          initialCodes={twoFactor.codes}
          onClose={closeTwoFactor}
          onEnabled={() => {
            void queryClient.invalidateQueries({ queryKey: ["me"] });
            void queryClient.invalidateQueries({ queryKey: ["session"] });
          }}
        />
      </DialogScope>
      <DialogScope open={turningOff}>
        <TurnOffDialog open={turningOff} onOpenChange={setTurningOff} />
      </DialogScope>
      <DialogScope open={regenerating}>
        <RegenerateDialog open={regenerating} onOpenChange={setRegenerating} onRegenerated={regenerated} />
      </DialogScope>
    </>
  );
}

function RegenerateDialog({
  open,
  onOpenChange,
  onRegenerated,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onRegenerated: (codes: string[]) => void;
}) {
  const [factor, setFactor] = useState<SecondFactorValue>(NO_SECOND_FACTOR);
  const unsaved = useEdited([factor]);
  const regenerate = useApiMutation({
    mutationFn: async () => data(await api.POST("/platform/v1/me/recovery-codes", { body: secondFactorBody(factor) })),
    invalidates: [["me"]],
    onSuccess: (r) => onRegenerated(r.recovery_codes),
    onError: () => setFactor((f) => ({ ...f, code: "" })),
  });
  const run = () => secondFactorReady(factor) && !regenerate.isPending && regenerate.mutate();
  return (
    <Dialog
      busy={regenerate.isPending}
      open={open}
      unsaved={unsaved}
      onOpenChange={onOpenChange}
      size="sm"
      title={t("account.regenerateConfirm", "Regenerate recovery codes?")}
      description={t("account.regenerateConfirmHint", "Your current recovery codes stop working; you get ten new ones to store.")}
      onSubmit={run}
      footer={
        <>
          <Dialog.Close>
            <Button>{t("common.cancel", "Cancel")}</Button>
          </Dialog.Close>
          <Button
            variant="primary"
            disabled={!secondFactorReady(factor)}
            {...(secondFactorReady(factor) ? {} : { disabledReason: secondFactorMissing(factor) })}
            loading={regenerate.isPending}
            onClick={run}
          >
            {t("account.regenerate", "Regenerate")}
          </Button>
        </>
      }
    >
      <SecondFactorField value={factor} onChange={setFactor} error={fieldError(regenerate.error, "code")} />
    </Dialog>
  );
}

function TurnOffDialog({ open, onOpenChange }: { open: boolean; onOpenChange: (open: boolean) => void }) {
  const [factor, setFactor] = useState<SecondFactorValue>(NO_SECOND_FACTOR);
  const unsaved = useEdited([factor]);
  const off = useApiMutation({
    mutationFn: async () => {
      await api.DELETE("/platform/v1/me/totp", { body: secondFactorBody(factor) });
    },
    invalidates: [["me"], ["session"]],
    onSuccess: () => {
      onOpenChange(false);
      toast(t("account.twoFactorTurnedOff", "Two-factor authentication turned off"));
    },
    onError: () => setFactor((f) => ({ ...f, code: "" })),
  });
  const turnOff = () => secondFactorReady(factor) && !off.isPending && off.mutate();
  return (
    <Dialog
      busy={off.isPending}
      open={open}
      unsaved={unsaved}
      onOpenChange={onOpenChange}
      size="sm"
      title={t("account.turnOffConfirm", "Turn off two-factor authentication?")}
      description={t("account.turnOffConfirmHint", "Signing in needs only the password or a sign-in link; organizations that require it close to you.")}
      onSubmit={turnOff}
      footer={
        <>
          <Dialog.Close>
            <Button>{t("common.cancel", "Cancel")}</Button>
          </Dialog.Close>
          <Button
            variant="danger"
            disabled={!secondFactorReady(factor)}
            {...(secondFactorReady(factor) ? {} : { disabledReason: secondFactorMissing(factor) })}
            loading={off.isPending}
            onClick={turnOff}
          >
            {t("account.turnOff", "Turn off")}
          </Button>
        </>
      }
    >
      <SecondFactorField value={factor} onChange={setFactor} error={fieldError(off.error, "code")} />
    </Dialog>
  );
}

async function beginTotp() {
  return withSignInAgain(async () => data(await api.POST("/platform/v1/me/totp")));
}

function TwoFactorDialog({
  open,
  initialCodes,
  onClose,
  onEnabled,
}: {
  open: boolean;
  initialCodes: string[] | null;
  onClose: () => void;
  onEnabled: () => void;
}) {
  const [codes, setCodes] = useState(initialCodes);
  const start = useQuery({
    queryKey: ["totp-setup"],
    queryFn: beginTotp,
    staleTime: Infinity,
    gcTime: 0,
    retry: false,
    enabled: !codes,
  });
  const [code, setCode] = useState("");
  const unsaved = useEdited([code]);
  const confirm = useApiMutation({
    mutationFn: async (c: string) => data(await api.POST("/platform/v1/me/totp/confirm", { body: { code: c } })),
    onSuccess: (r) => {
      setCodes(r.recovery_codes);
      onEnabled();
    },
    onError: () => setCode(""),
  });
  const turnOn = (value: string) => {
    if (!confirm.isPending) confirm.mutate(value);
  };
  const [stored, setStored] = useState(false);
  const failed = start.isError;
  const closedOnFailure = useRef(false);
  useEffect(() => {
    if (!failed || closedOnFailure.current) return;
    closedOnFailure.current = true;
    onClose();
  }, [failed, onClose]);
  if (codes) {
    const text = codes.join("\n");
    const download = () => {
      const href = URL.createObjectURL(new Blob([`${t("account.recoveryFileTitle", "Kaeso recovery codes")}\n\n${text}\n`], { type: "text/plain" }));
      const a = document.createElement("a");
      a.href = href;
      a.download = "kaeso-recovery-codes.txt";
      a.click();
      URL.revokeObjectURL(href);
    };
    return (
      <Dialog
        open={open}
        onOpenChange={() => stored && onClose()}
        size="md"
        title={t("account.storeCodes", "Store your recovery codes")}
        description={t("account.storeCodesHint", "Each code signs you in once without your authenticator; they're shown only now.")}
        hideClose
        footer={
          <Button
            variant="primary"
            disabled={!stored}
            {...(stored ? {} : { disabledReason: t("account.confirmCodesStored", "Tick “I stored these codes” first") })}
            onClick={onClose}
          >
            {common.done()}
          </Button>
        }
      >
        <div className="flex flex-col gap-16">
          <CodeBlock code={text} lang="text" title={t("account.recoveryCodes", "Recovery codes")} collapseAfter={0} />
          <div className="flex gap-8">
            <Button size="sm" onClick={download}>
              {t("account.downloadTxt", "Download .txt")}
            </Button>
          </div>
          <Checkbox label={t("account.codesStored", "I stored these codes")} checked={stored} onCheckedChange={setStored} />
        </div>
      </Dialog>
    );
  }
  const s = start.data;
  return (
    <Dialog
      busy={confirm.isPending}
      open={open}
      unsaved={unsaved}
      onOpenChange={(o) => !o && onClose()}
      size="md"
      title={t("account.setupTitle", "Set up two-factor authentication")}
      description={t("account.setupHint", "Add Kaeso to an authenticator app, then enter the 6-digit code it shows.")}
      onSubmit={() => code.length === 6 && turnOn(code)}
      footer={
        <>
          <Dialog.Close>
            <Button>{t("common.cancel", "Cancel")}</Button>
          </Dialog.Close>
          <Button
            variant="primary"
            disabled={code.length < 6}
            {...(code.length < 6 ? { disabledReason: t("account.enterAppCode", "Enter the 6-digit code from the app") } : {})}
            loading={confirm.isPending}
            onClick={() => turnOn(code)}
          >
            {t("account.turnOn", "Turn on")}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-16">
        {s ? (
          <div className="flex flex-col items-start gap-20 sm:flex-row">
            <QRCode value={s.otpauth_uri} label={t("account.qrCode", "QR code to add Kaeso to an authenticator app")} />
            <div className="flex min-w-0 flex-col gap-12">
              <Text variant="small" tone="secondary">
                {t("account.scanHint", "Scan the code with the app, or enter the setup key.")}
              </Text>
              <Field label={t("account.setupKey", "Setup key")}>
                <div className="flex items-center gap-8">
                  <Code>{groupsOfFour(s.secret)}</Code>
                  <CopyButton value={s.secret} label={t("account.copySetupKey", "Copy setup key")} size="xs" />
                </div>
              </Field>
              <Text variant="small" tone="secondary">
                <Link href={s.otpauth_uri}>{t("account.openInApp", "Open in an authenticator app on this device")}</Link>
              </Text>
            </div>
          </div>
        ) : (
          <Skeleton announce lines={6} />
        )}
        <Field label={t("account.appCode", "Code from the app")}>
          <OTPInput aria-label={t("account.appCode", "Code from the app")} value={code} onValueChange={setCode} onComplete={turnOn} />
        </Field>
      </div>
    </Dialog>
  );
}

const groupsOfFour = (secret: string) => secret.replace(/(.{4})(?=.)/g, "$1 ");

const LINKED_PAGE = "/settings/account/security";

function SingleSignOnSection() {
  const links = useQuery(ssoLinksQuery);
  const [unlinking, setUnlinking] = useState(false);
  const [target, setTarget] = useState({ org_id: "", org_name: "" });
  const link = useApiMutation({
    mutationFn: async (org: string) => data(await api.POST("/platform/v1/me/sso-links", { body: { org, next: LINKED_PAGE } })),
    onSuccess: (r) => window.location.assign(r.authorization_url),
  });
  const rows = links.data?.data ?? [];
  if (rows.length === 0) return null;
  return (
    <Section
      spacing="settings"
      title={t("account.sso", "Single sign-on")}
      description={t("account.ssoHint", "Only a linked account signs in through an organization's identity provider.")}
    >
      <SettingsGroup>
        {rows.map((r) => (
          <SettingsRow
            key={r.org_id}
            title={r.org_name}
            description={
              r.linked
                ? t("account.ssoLinked", "Linked; you can sign in through {provider}.", { provider: r.provider_name ?? t("account.ssoProvider", "its SSO") })
                : t("account.ssoNotLinked", "Not linked; link it to sign in through {provider}.", {
                    provider: r.provider_name ?? t("account.ssoProvider", "its SSO"),
                  })
            }
            control={
              r.linked ? (
                <Button
                  size="sm"
                  onClick={() => {
                    setTarget({ org_id: r.org_id, org_name: r.org_name });
                    setUnlinking(true);
                  }}
                >
                  {t("account.ssoUnlink", "Unlink")}
                </Button>
              ) : (
                <Button size="sm" loading={link.isPending && link.variables === r.org_id} onClick={() => link.mutate(r.org_id)}>
                  {t("account.ssoLink", "Link")}
                </Button>
              )
            }
          />
        ))}
      </SettingsGroup>
      <DialogScope open={unlinking}>
        <UnlinkDialog target={target} open={unlinking} onOpenChange={setUnlinking} />
      </DialogScope>
    </Section>
  );
}

function UnlinkDialog({ target, open, onOpenChange }: { target: { org_id: string; org_name: string }; open: boolean; onOpenChange: (open: boolean) => void }) {
  const unlink = useApiMutation({
    mutationFn: async () => {
      await api.DELETE("/platform/v1/me/sso-links/{org}", { params: { path: { org: target.org_id } } });
    },
    invalidates: [ssoLinksQuery.queryKey],
    onSuccess: () => {
      onOpenChange(false);
      toast(t("account.ssoUnlinked", "Unlinked from single sign-on"));
    },
    onError: () => onOpenChange(false),
  });
  return (
    <AlertDialog
      open={open}
      onOpenChange={onOpenChange}
      tone="warning"
      title={t("account.ssoUnlinkConfirm", "Unlink single sign-on?")}
      description={tRich("account.ssoUnlinkConfirmHint", "{org}'s identity provider stops signing you in, and the sessions it opened end.", {
        org: <Named>{target.org_name}</Named>,
      })}
      confirmLabel={t("account.ssoUnlink", "Unlink")}
      loading={unlink.isPending}
      onConfirm={() => unlink.mutateAsync()}
    />
  );
}
