import { useEffect, useEffectEvent, useRef, useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { Button, Input, Text } from "@logicplanes/kaeso-ui";
import { PublicPage } from "~/shell/public-page";
import { toast } from "~/shell/toast";
import { toastApiError } from "~/api/toast-error";
import {
  codeRefusal,
  sendMagicLink,
  refusedAnswer,
  signInMethodsFor,
  signInWithPassword,
  signInToDemo,
  signInWithTotp,
  startSso,
  type SignInMethods,
  type TotpChallenge,
} from "~/auth/sign-in-api";
import { usePageTitle } from "~/shell/title";
import { handResetAddress } from "~/features/public/reset-address";
import { SERVER_SIGN_IN, safeNext } from "~/auth/next";
import { sessionQuery } from "~/auth/session-queries";
import { appSignInAddress, continueInBrowser, signsInThroughBrowser } from "~/auth/app-sign-in";
import { t } from "~/i18n";
import { disabledUntil } from "~/shell/disabled-until";
import type { Busy } from "./sign-in-steps";
import { loadSignUpLine, loadedSignUpLine } from "~/auth/sign-up-line-load";

type Steps = typeof import("./sign-in-steps");
let steps: Steps | undefined;
const loadSteps = () => import("./sign-in-steps").then((m) => (steps = m));

type Step =
  | { kind: "email" }
  | { kind: "methods"; methods: SignInMethods }
  | ({ kind: "totp"; recovery: boolean; failures: number } & TotpChallenge)
  | { kind: "link-sent"; message: string };

const onlySso = (m: SignInMethods) => !!m.provider && !m.password && !m.magic_link && !m.sign_up;

export function SignInPage({
  next,
  page,
  ssoError,
  notice,
}: {
  next?: string | undefined;
  page?: SignInMethods | null | undefined;
  ssoError?: string | null | undefined;
  notice?: string | undefined;
}) {
  usePageTitle(t("signIn.title", "Sign in"));
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const [SignUp, setSignUp] = useState(loadedSignUpLine);
  useEffect(() => {
    if (!SignUp)
      loadSignUpLine().then(
        (line) => setSignUp(() => line),
        () => undefined,
      );
  }, [SignUp]);
  const [email, setEmail] = useState(() => appSignInAddress(next));
  const [password, setPassword] = useState("");
  const [passwordError, setPasswordError] = useState<string | null>(null);
  const [code, setCode] = useState("");
  const [codeError, setCodeError] = useState<string | null>(null);
  const [step, setStep] = useState<Step>({ kind: "email" });
  const [busy, setBusy] = useState<Busy | null>(null);
  const inApp = signsInThroughBrowser(page) && !page?.demo;
  const [passwordInApp, setPasswordInApp] = useState(false);
  const toBrowser = () => continueInBrowser(next);
  const passwordFailed = useRef(false);
  useEffect(() => {
    if (busy || !passwordFailed.current) return;
    passwordFailed.current = false;
    const field = document.querySelector<HTMLInputElement>('input[autocomplete="current-password"]');
    field?.focus();
    field?.select();
  }, [busy]);
  useEffect(() => {
    if (ssoError) void loadSteps().then((m) => m.showSsoError(ssoError));
  }, [ssoError]);
  useEffect(() => {
    if (!notice) return;
    toast.success(notice, { id: "sign-in-notice" });
    void navigate({ to: "/sign-in", search: next ? { next } : {}, replace: true });
  }, [notice, next, navigate]);

  const done = async () => {
    await queryClient.resetQueries();
    await navigate({ to: safeNext(next) });
  };
  const run = async (what: Busy, fn: () => Promise<void>) => {
    setBusy(what);
    try {
      await fn();
    } catch (e) {
      if (what === "code") setCode("");
      if (what === "password") passwordFailed.current = true;
      if (what === "password" && refusedAnswer(e)) setPasswordError(e.message);
      else toastApiError(e);
    } finally {
      setBusy(null);
    }
  };
  const enterDemo = () => run("demo", async () => (await signInToDemo(), await done()));
  // Someone who just signed out stays here; signing them straight back in would make signing out impossible.
  const demoEntered = useRef(!!notice);
  const enterDemoOnce = useEffectEvent(() => {
    if (demoEntered.current) return;
    demoEntered.current = true;
    void enterDemo();
  });
  useEffect(() => {
    if (page?.demo) enterDemoOnce();
  }, [page?.demo]);
  const toProvider = async (email: string) => {
    window.location.assign(await startSso({ email, ...(next ? { next } : {}) }));
  };
  const address = email.trim();
  const withEmail = () =>
    run("continue", async () => {
      const [methods] = await Promise.all([signInMethodsFor(address), loadSteps()]);
      if (!inApp && onlySso(methods) && methods.provider?.auto_redirect) await toProvider(address);
      else setStep({ kind: "methods", methods });
    });
  const withPassword = () =>
    run("password", async () => {
      const result = await signInWithPassword(address, password);
      if (result.kind === "totp") setStep({ ...result, recovery: result.codesLocked, failures: 0 });
      else await done();
    });
  const withCode = (totp: Extract<Step, { kind: "totp" }>, value = code) =>
    run("code", async () => {
      try {
        await signInWithTotp(totp.challenge, totp.recovery ? { recoveryCode: value.trim() } : { code: value });
      } catch (e) {
        const failures = totp.failures + 1;
        const refusal = codeRefusal(e, totp, failures);
        if (refusal === "ended") otherEmail();
        else if (refusal === "locked") setStep({ ...totp, failures, recovery: true, codesLocked: true });
        else {
          setStep({ ...totp, failures });
          if (refusedAnswer(e)) return (setCode(""), setCodeError(e.message));
        }
        throw e;
      }
      await done();
    });
  // The emailed link opens a tab of its own, which knows nothing of the answer this one keeps.
  const continues = next === SERVER_SIGN_IN;
  const withLink = () =>
    run("magic_link", async () => {
      await sendMagicLink(address);
      setStep({ kind: "link-sent", message: (await loadSteps()).linkSent(address, continues) });
    });
  const afterLink = () =>
    run("continue", async () => {
      await queryClient.fetchQuery({ ...sessionQuery, staleTime: 0 });
      await done();
    });
  const withSignUp = () =>
    run("sign_up", async () => {
      const { requestSignUp } = await loadSteps();
      setStep({ kind: "link-sent", message: await requestSignUp(address) });
    });
  const withSso = () => run("sso", () => toProvider(address));
  const typeCode = (value: string) => (setCode(value), setCodeError(null));
  const otherEmail = () => {
    setEmail(address);
    setPassword("");
    setPasswordError(null);
    setStep({ kind: "email" });
  };

  if (step.kind === "link-sent") {
    return (
      <PublicPage title={t("signIn.checkEmail", "Check your email")} description={step.message}>
        <div className="flex flex-col gap-8">
          {continues && (
            <Button variant="primary" size="xl" fullWidth autoFocus loading={busy === "continue"} onClick={() => void afterLink()}>
              {t("common.continue", "Continue")}
            </Button>
          )}
          <Button size="xl" fullWidth onClick={otherEmail} autoFocus={!continues}>
            {t("signIn.back", "Back to sign in")}
          </Button>
        </div>
      </PublicPage>
    );
  }

  if (step.kind === "totp" && steps) {
    const { TotpStep } = steps;
    return (
      <TotpStep
        recovery={step.recovery}
        codesLocked={step.codesLocked}
        expiresAt={step.expiresAt}
        code={code}
        error={codeError ?? undefined}
        onCodeChange={typeCode}
        verifying={busy === "code"}
        onVerify={(value) => void withCode(step, value)}
        onToggleRecovery={() => (typeCode(""), setStep({ ...step, recovery: !step.recovery }))}
      />
    );
  }

  if (step.kind === "methods" && steps) {
    const { MethodsStep } = steps;
    return (
      <MethodsStep
        address={address}
        methods={step.methods}
        password={password}
        passwordError={passwordError ?? undefined}
        onPasswordChange={(value) => (setPassword(value), setPasswordError(null))}
        busy={busy}
        onPassword={() => void withPassword()}
        onSso={() => void withSso()}
        onLink={() => void withLink()}
        onSignUp={() => void withSignUp()}
        onOtherEmail={otherEmail}
        onForgotPassword={() => (handResetAddress(address), void navigate({ to: "/auth/password-reset" }))}
        {...(inApp ? { onBrowser: toBrowser } : {})}
      />
    );
  }

  if (page?.demo) {
    return (
      <PublicPage
        title={t("signIn.demoTitle", "Kaeso demo")}
        description={t("signIn.demoDescription", "A read-only console with sample data; install Kaeso to connect your own providers.")}
      >
        <Button variant="primary" size="xl" fullWidth autoFocus loading={busy === "demo"} onClick={() => void enterDemo()}>
          {t("signIn.demo", "Explore the demo")}
        </Button>
      </PublicPage>
    );
  }

  if (inApp && !passwordInApp) {
    return (
      <PublicPage
        title={t("signIn.title", "Sign in")}
        description={t("signIn.inBrowserLead", "Sign in with your browser, where your passkeys, saved passwords and single sign-on work.")}
      >
        <Button variant="primary" size="xl" fullWidth autoFocus onClick={toBrowser}>
          {t("signIn.continueInBrowser", "Continue in browser")}
        </Button>
        {page?.password && (
          <Text variant="small" tone="secondary" className="text-center">
            <Button variant="link" onClick={() => setPasswordInApp(true)}>
              {t("signIn.passwordInstead", "Sign in with a password instead")}
            </Button>
          </Text>
        )}
      </PublicPage>
    );
  }

  return (
    <PublicPage title={t("signIn.title", "Sign in")}>
      <form className="flex flex-col gap-16" onSubmit={(e) => (e.preventDefault(), address && void withEmail())}>
        <Input
          label={t("signIn.email", "Email")}
          size="xl"
          type="email"
          value={email}
          onChange={(e) => setEmail(e.target.value)}
          autoComplete="username"
          autoFocus
        />
        <Button
          type="submit"
          variant="primary"
          size="xl"
          fullWidth
          loading={busy === "continue"}
          {...disabledUntil(address ? undefined : t("signIn.emailNeeded", "Enter your email address"))}
        >
          {t("common.continue", "Continue")}
        </Button>
      </form>
      {inApp ? (
        <Text variant="small" tone="secondary" className="text-center">
          <Button variant="link" onClick={toBrowser}>
            {t("signIn.browserInstead", "Continue in browser instead")}
          </Button>
        </Text>
      ) : (
        SignUp && <SignUp />
      )}
    </PublicPage>
  );
}
