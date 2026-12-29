import { useCallback, useEffect, useEffectEvent, useRef, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Button, Dialog, OTPInput, Input, Loader, Text } from "@logicplanes/kaeso-ui";
import { api } from "~/api/client";
import { isApiError } from "~/api/errors";
import { toastApiError } from "~/api/toast-error";
import { t } from "~/i18n";
import { browserSignIn, desktopShell, onSignInCode, savedPasswords } from "~/shell/desktop";
import { disabledUntil } from "~/shell/disabled-until";
import { signsInThroughBrowser } from "./app-sign-in";
import { CONFIRMED_PATH, onConfirmed } from "./confirm-channel";
import { PasswordKey } from "./password-key";
import { settleRecentSignIn, signInAgainKind } from "./recent-sign-in-store";
import { sessionQuery, useSession } from "./session";
import {
  codeRefusal,
  confirmWaysQuery,
  confirmWithSso,
  emailPasswordLink,
  here,
  refusedAnswer,
  sendMagicLink,
  signInMethodsQuery,
  signInWithPassword,
  signInWithTotp,
  type ConfirmSso,
  type ConfirmWays,
  type TotpChallenge,
} from "./sign-in-api";
import { showSsoError } from "./sso-errors";
import { useEdited } from "~/kaeso/unsaved";

type Step =
  | { kind: "choose" }
  | ({ kind: "totp"; recovery: boolean; failures: number } & TotpChallenge)
  | { kind: "link-sent"; message: string }
  | { kind: "sso-waiting"; provider: ConfirmSso }
  | { kind: "browser-waiting" }
  | { kind: "browser-failed"; message: string };
type Way = "password" | "sso" | "link" | "set-password" | "none";

export function confirmChoices(
  ways: ConfirmWays | undefined,
  options: { withoutSso: boolean; ssoOrg: string | null | undefined },
): { primary: Way; sso: ConfirmSso[]; link: boolean } {
  if (!ways) return { primary: "none", sso: [], link: false };
  const own = (p: ConfirmSso) => Number(p.org_id === options.ssoOrg);
  const sso = options.withoutSso ? [] : [...ways.sso].sort((a, b) => own(b) - own(a));
  if (ways.password) return { primary: "password", sso, link: ways.magic_link };
  if (sso.length) return { primary: "sso", sso, link: ways.magic_link };
  if (ways.magic_link) return { primary: "link", sso: [], link: false };
  if (ways.set_password) return { primary: "set-password", sso: [], link: false };
  return { primary: "none", sso: [], link: false };
}

const providerName = (p: ConfirmSso) => p.provider_name ?? p.org_name;

function openPopup(): Window | null {
  const width = 520;
  const height = 720;
  const left = Math.max(0, window.screenX + (window.outerWidth - width) / 2);
  const top = Math.max(0, window.screenY + (window.outerHeight - height) / 2);
  return window.open("", "kaeso-sign-in-again", `popup,width=${width},height=${height},left=${left},top=${top}`);
}

export default function RecentSignInDialog() {
  const [withoutSso] = useState(() => signInAgainKind() === "without-sso");
  const session = useSession();
  const queryClient = useQueryClient();
  const confirm = useQuery(confirmWaysQuery());
  const [shell] = useState(() => !!desktopShell());
  const methods = useQuery({ ...signInMethodsQuery, enabled: shell });
  // In the app, single sign-on and passkeys work only in the person's browser, and an emailed link opens there too.
  const inApp = signsInThroughBrowser(methods.data);
  const [passwordInApp, setPasswordInApp] = useState(false);
  const [step, setStep] = useState<Step>({ kind: "choose" });
  const [password, setPassword] = useState("");
  const [code, setCode] = useState("");
  const [codeError, setCodeError] = useState<string | null>(null);
  const unsaved = useEdited([password, code]);
  const [busy, setBusy] = useState(false);
  const email = session.user.email ?? "";
  const loading = confirm.isPending || (shell && methods.isPending);
  const choices = confirmChoices(confirm.data, { withoutSso: withoutSso || inApp, ssoOrg: session.session.sso_org });
  const ways = inApp ? { ...choices, primary: choices.primary === "password" ? choices.primary : ("none" as const), link: false } : choices;
  const viaBrowser = inApp && !passwordInApp;
  const choosing = step.kind === "choose" && !viaBrowser;

  const finish = useCallback(async () => {
    await queryClient.invalidateQueries({ queryKey: sessionQuery.queryKey });
    settleRecentSignIn(true);
  }, [queryClient]);
  const waitingFor = step.kind === "sso-waiting" ? step.provider : null;
  const refetchWays = confirm.refetch;
  useEffect(() => {
    if (!waitingFor) return;
    return onConfirmed(({ error }) => {
      if (!error) return void finish();
      showSsoError(error, "sign-in-again", providerName(waitingFor));
      setStep({ kind: "choose" });
      void refetchWays();
    });
  }, [waitingFor, finish, refetchWays]);
  const passwordField = useRef<HTMLInputElement>(null);
  const running = useRef(false);
  const attempt = async (fn: () => Promise<void>) => {
    if (running.current) return;
    running.current = true;
    setBusy(true);
    try {
      await fn();
    } catch (e) {
      toastApiError(e);
    } finally {
      running.current = false;
      setBusy(false);
    }
  };
  const submitPassword = () =>
    attempt(async () => {
      const result = await signInWithPassword(email, password);
      if (result.kind === "totp") setStep({ ...result, recovery: result.codesLocked, failures: 0 });
      else await finish();
    });
  const typeCode = (value: string) => (setCode(value), setCodeError(null));
  const submitCode = (totp: Extract<Step, { kind: "totp" }>, value = code) =>
    attempt(async () => {
      try {
        await signInWithTotp(totp.challenge, totp.recovery ? { recoveryCode: value.trim() } : { code: value });
      } catch (e) {
        const failures = totp.failures + 1;
        const refusal = codeRefusal(e, totp, failures);
        if (refusal !== "again") setCode("");
        if (refusal === "ended") {
          setPassword("");
          setStep({ kind: "choose" });
        } else if (refusal === "locked") setStep({ ...totp, failures, recovery: true, codesLocked: true });
        else {
          setStep({ ...totp, failures });
          if (refusedAnswer(e)) return setCodeError(e.message);
        }
        throw e;
      }
      await finish();
    });
  const continueWithSso = (provider: ConfirmSso) => {
    const popup = openPopup();
    void attempt(async () => {
      try {
        const url = await confirmWithSso(provider.org_id, popup ? CONFIRMED_PATH : here());
        if (!popup) return window.location.assign(url);
        popup.location.href = url;
        popup.focus();
        setStep({ kind: "sso-waiting", provider });
      } catch (e) {
        popup?.close();
        throw e;
      }
    });
  };
  const emailLink = () =>
    attempt(async () => {
      setStep({ kind: "link-sent", message: await sendMagicLink(email) });
    });
  const emailPassword = () =>
    attempt(async () => {
      await emailPasswordLink(email);
      setStep({
        kind: "link-sent",
        message: t("auth.recent.setPasswordSent", "We sent a link to {email}. Set a password there, sign in with it, then repeat the action.", { email }),
      });
    });

  const toBrowser = () => {
    browserSignIn({ recent: true });
    setStep({ kind: "browser-waiting" });
  };
  const handBack = useEffectEvent(async (handed: { code: string; verifier: string }) => {
    if (running.current) return;
    running.current = true;
    setBusy(true);
    try {
      await api.POST("/platform/v1/auth/app-handoff/exchange", { body: { code: handed.code, code_verifier: handed.verifier } });
      await finish();
    } catch (e) {
      setStep({ kind: "browser-failed", message: isApiError(e) ? e.message : t("common.unreachable", "Can't reach the gateway; try again.") });
    } finally {
      running.current = false;
      setBusy(false);
    }
  });
  const waitingForBrowser = step.kind === "browser-waiting";
  useEffect(() => {
    if (!waitingForBrowser) return;
    return onSignInCode((handed) => void handBack(handed));
  }, [waitingForBrowser]);

  const cancel = () => settleRecentSignIn(false);
  const first = ways.sso[0];
  const others = ways.primary === "sso" ? ways.sso.slice(1) : ways.sso;
  const footer =
    step.kind === "link-sent" ? (
      <Dialog.Close>
        <Button>{t("common.close", "Close")}</Button>
      </Dialog.Close>
    ) : (
      <>
        <Dialog.Close>
          <Button>{t("common.cancel", "Cancel")}</Button>
        </Dialog.Close>
        {choosing && (loading || ways.primary === "password") && (
          <Button
            variant="primary"
            loading={busy || loading}
            {...disabledUntil(password || loading ? undefined : t("auth.recent.passwordNeeded", "Enter your password"), loading)}
            onClick={submitPassword}
          >
            {t("auth.recent.signIn", "Sign in")}
          </Button>
        )}
        {choosing && !loading && ways.primary === "sso" && first && (
          <Button variant="primary" loading={busy} onClick={() => continueWithSso(first)}>
            {t("auth.recent.continueWith", "Continue with {provider}", { provider: providerName(first) })}
          </Button>
        )}
        {choosing && !loading && ways.primary === "link" && (
          <Button variant="primary" loading={busy} onClick={emailLink}>
            {t("auth.recent.emailLink", "Email me a sign-in link")}
          </Button>
        )}
        {choosing && !loading && ways.primary === "set-password" && (
          <Button variant="primary" loading={busy} onClick={emailPassword}>
            {t("auth.recent.emailPassword", "Email me a link to set a password")}
          </Button>
        )}
        {((step.kind === "choose" && viaBrowser) || step.kind === "browser-failed") && (
          <Button variant="primary" onClick={toBrowser}>
            {step.kind === "browser-failed" ? t("common.tryAgain", "Try again") : t("auth.recent.continueInBrowser", "Continue in browser")}
          </Button>
        )}
        {step.kind === "totp" && (
          <Button
            variant="primary"
            loading={busy}
            {...disabledUntil(
              step.recovery
                ? code.trim()
                  ? undefined
                  : t("auth.recent.recoveryCodeNeeded", "Enter a recovery code")
                : code.length < 6
                  ? t("auth.recent.codeNeeded", "Enter the 6-digit code")
                  : undefined,
            )}
            onClick={() => submitCode(step)}
          >
            {t("auth.recent.verify", "Verify")}
          </Button>
        )}
      </>
    );

  return (
    <Dialog
      busy={busy}
      open
      unsaved={unsaved}
      onOpenChange={(o) => !o && cancel()}
      size="sm"
      title={withoutSso ? t("auth.other.title", "Sign in another way") : t("auth.recent.title", "Sign in again to continue")}
      description={
        withoutSso
          ? t("auth.other.description", "You signed in with SSO; this needs your password or an email link.")
          : t("auth.recent.description", "This action needs a sign-in from the last 15 minutes.")
      }
      onSubmit={
        choosing && !loading && ways.primary === "password" && password
          ? submitPassword
          : step.kind === "totp" && (step.recovery ? code.trim() : code.length === 6)
            ? () => submitCode(step)
            : undefined
      }
      footer={footer}
    >
      <div className="flex flex-col gap-16">
        {choosing && loading && <Loader label={t("auth.recent.checking", "Checking how you can sign in…")} />}
        {step.kind === "choose" && viaBrowser && (
          <>
            <Text tone="secondary">
              {t("auth.recent.browserHint", "Confirm it's you in your browser, where your passkeys and single sign-on work; this page stays as it is.")}
            </Text>
            {confirm.data?.password && (
              <Button variant="link" className="self-start" onClick={() => setPasswordInApp(true)}>
                {t("auth.recent.passwordInstead", "Use your password instead")}
              </Button>
            )}
          </>
        )}
        {choosing && confirm.isError && (
          <>
            <Text tone="secondary">{t("auth.recent.checkFailed", "Kaeso couldn't check how you can sign in again.")}</Text>
            <Button variant="link" className="self-start" onClick={() => void confirm.refetch()}>
              {t("common.tryAgain", "Try again")}
            </Button>
          </>
        )}
        {choosing && !loading && ways.primary === "password" && (
          <Input
            ref={passwordField}
            type="password"
            label={t("auth.recent.password", "Password")}
            value={password}
            onChange={(e) => setPassword(e.target.value)}
            autoComplete="current-password"
            autoFocus
            suffix={savedPasswords() ? <PasswordKey field={passwordField} size="sm" className="-me-8 max-w-none" /> : undefined}
          />
        )}
        {choosing && !loading && ways.primary === "sso" && first && (
          <Text tone="secondary">
            {t("auth.recent.ssoHint", "Sign in again at {provider} as {email}, in a window that opens; this page stays as it is.", {
              provider: providerName(first),
              email: email || t("auth.recent.yourself", "yourself"),
            })}
          </Text>
        )}
        {choosing && !loading && ways.primary === "link" && (
          <Text tone="secondary">{t("auth.recent.linkHint", "We send a sign-in link to {email}. Open it, then repeat the action.", { email })}</Text>
        )}
        {choosing && !loading && ways.primary === "set-password" && (
          <Text tone="secondary">{t("auth.recent.setPasswordHint", "Your account has no password yet. We send a link to {email} to set one.", { email })}</Text>
        )}
        {choosing && !loading && !confirm.isError && ways.primary === "none" && (
          <Text tone="secondary">{t("auth.recent.noWay", "No sign-in method this install offers works for your account; ask an instance admin.")}</Text>
        )}
        {choosing && !loading && inApp && (
          <Button variant="link" className="self-start" disabled={busy} onClick={toBrowser}>
            {t("auth.recent.browserInstead", "Continue in browser instead")}
          </Button>
        )}
        {choosing && !loading && (others.length > 0 || (ways.primary !== "link" && ways.link)) && (
          <div className="flex flex-col items-start gap-4">
            {others.map((p) => (
              <Button key={p.org_id} variant="link" disabled={busy} onClick={() => continueWithSso(p)}>
                {t("auth.recent.continueWithInstead", "Continue with {provider} instead", { provider: providerName(p) })}
              </Button>
            ))}
            {ways.primary !== "link" && ways.link && (
              <Button variant="link" disabled={busy} onClick={() => void emailLink()}>
                {t("auth.recent.linkInstead", "Email me a sign-in link instead")}
              </Button>
            )}
          </div>
        )}
        {step.kind === "sso-waiting" && (
          <>
            <Text tone="secondary">
              {t("auth.recent.waiting", "Finish signing in at {provider} in the window that opened; the action continues by itself.", {
                provider: providerName(step.provider),
              })}
            </Text>
            <Button variant="link" className="self-start" disabled={busy} onClick={() => continueWithSso(step.provider)}>
              {t("auth.recent.openAgain", "Open the window again")}
            </Button>
          </>
        )}
        {step.kind === "totp" && !step.recovery && (
          <>
            <Text tone="secondary">{t("auth.recent.codeHint", "Enter the 6-digit code from your authenticator app.")}</Text>
            <OTPInput value={code} onValueChange={typeCode} onComplete={(v) => submitCode(step, v)} loading={busy} error={codeError ?? undefined} autoFocus />
            <Button
              variant="link"
              className="self-start"
              disabled={busy}
              onClick={() => {
                typeCode("");
                setStep({ ...step, recovery: true });
              }}
            >
              {t("auth.recent.useRecovery", "Use a recovery code")}
            </Button>
          </>
        )}
        {step.kind === "totp" && step.codesLocked && (
          <Text tone="secondary">{t("auth.recent.codesLocked", "Too many wrong codes locked your authenticator app; enter a recovery code.")}</Text>
        )}
        {step.kind === "totp" && step.recovery && (
          <Input
            secret
            label={t("auth.recent.recoveryCode", "Recovery code")}
            value={code}
            onChange={(e) => typeCode(e.target.value)}
            error={codeError ?? undefined}
            autoComplete="one-time-code"
            autoFocus
          />
        )}
        {step.kind === "link-sent" && <Text tone="secondary">{step.message}</Text>}
        {step.kind === "browser-waiting" && (
          <>
            <Text tone="secondary">{t("auth.recent.browserWaiting", "Confirm it's you in your browser; the action continues by itself.")}</Text>
            <Button variant="link" className="self-start" disabled={busy} onClick={toBrowser}>
              {t("auth.recent.openBrowserAgain", "Open the browser again")}
            </Button>
          </>
        )}
        {step.kind === "browser-failed" && <Text tone="secondary">{step.message}</Text>}
      </div>
    </Dialog>
  );
}
