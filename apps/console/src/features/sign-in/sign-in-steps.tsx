import { useRef } from "react";
import { Button, Input, Link, OTPInput, Text } from "@logicplanes/kaeso-ui";
import { formatRelative } from "@logicplanes/kaeso-ui/format";
import { api, data } from "~/api/client";
import type { SignInMethods, SsoProvider } from "~/auth/sign-in-api";
import type { PasswordKey as Key } from "~/auth/password-key";
import { PublicPage } from "~/shell/public-page";
import { t } from "~/i18n";
import { disabledUntil } from "~/shell/disabled-until";
import { tRich } from "~/i18n/rich";
export { showSsoError } from "~/auth/sso-errors";

export const linkSent = (email: string): string => t("signIn.linkSent", "If an account exists for {email}, a sign-in link is on its way.", { email });

export type Busy = "continue" | "password" | "magic_link" | "sso" | "code" | "sign_up" | "demo";

export async function requestSignUp(email: string): Promise<string> {
  return data(await api.POST("/platform/v1/auth/signup", { body: { email } })).message;
}

function ssoLabel(provider: SsoProvider | null | undefined): string {
  return provider?.name ? t("signIn.ssoWith", "Continue with {provider}", { provider: provider.name }) : t("signIn.sso", "Continue with SSO");
}

export function MethodsStep({
  address,
  methods: m,
  password,
  passwordError,
  onPasswordChange,
  busy,
  onPassword,
  onSso,
  onLink,
  onSignUp,
  onOtherEmail,
  onForgotPassword,
  onBrowser,
  PasswordKey,
}: {
  address: string;
  methods: SignInMethods;
  password: string;
  passwordError?: string | undefined;
  onPasswordChange: (password: string) => void;
  busy: Busy | null;
  onPassword: () => void;
  onSso: () => void;
  onLink: () => void;
  onSignUp: () => void;
  onOtherEmail: () => void;
  onForgotPassword: () => void;
  onBrowser?: (() => void) | undefined;
  PasswordKey: typeof Key | undefined;
}) {
  const none = !m.password && !m.magic_link && !m.provider;
  const inApp = !!onBrowser;
  const passwordField = useRef<HTMLInputElement>(null);
  return (
    <PublicPage
      title={t("signIn.title", "Sign in")}
      description={
        none && !m.sign_up ? t("signIn.noMethod", "There's no way to sign in with {email} on this install. Ask an administrator.", { email: address }) : address
      }
    >
      <form className="flex flex-col gap-16" onSubmit={(e) => (e.preventDefault(), m.password && password ? onPassword() : undefined)}>
        <input type="email" name="username" autoComplete="username" value={address} readOnly hidden />
        {!inApp && m.provider && (
          <Button variant={m.password ? "secondary" : "primary"} size="xl" fullWidth loading={busy === "sso"} onClick={onSso} autoFocus={!m.password}>
            {ssoLabel(m.provider)}
          </Button>
        )}
        {m.password && (
          <>
            <Input
              ref={passwordField}
              type="password"
              label={t("signIn.password", "Password")}
              size="xl"
              value={password}
              onChange={(e) => onPasswordChange(e.target.value)}
              autoComplete="current-password"
              autoFocus
              error={passwordError}
              suffix={PasswordKey && <PasswordKey field={passwordField} size="md" className="-me-8 max-w-none" />}
            />
            <Button
              type="submit"
              variant="primary"
              size="xl"
              fullWidth
              loading={busy === "password"}
              {...disabledUntil(password ? undefined : t("signIn.passwordNeeded", "Enter your password"))}
            >
              {t("signIn.title", "Sign in")}
            </Button>
          </>
        )}
        {inApp
          ? !none && (
              <Button variant={m.password ? "secondary" : "primary"} size="xl" fullWidth onClick={onBrowser} autoFocus={!m.password}>
                {t("signIn.continueInBrowser", "Continue in browser")}
              </Button>
            )
          : m.magic_link && (
              <Button size="xl" fullWidth loading={busy === "magic_link"} onClick={onLink} autoFocus={!m.password && !m.provider}>
                {t("signIn.emailLink", "Email me a sign-in link")}
              </Button>
            )}
        <Text variant="small" tone="secondary" className="text-center">
          {m.password && (
            <>
              <Link href="/auth/password-reset" variant="action" onClick={(e) => (e.preventDefault(), onForgotPassword())}>
                {t("signIn.forgotPassword", "Forgot your password?")}
              </Link>
              {" · "}
            </>
          )}
          <Button variant="link" onClick={onOtherEmail}>
            {t("signIn.otherEmail", "Use another email")}
          </Button>
        </Text>
        {m.sign_up && !inApp && (
          <Text variant="small" tone="secondary" className="text-center">
            {tRich("signIn.newHere", "New here? {link}", {
              link: (
                <Button variant="link" disabled={busy === "sign_up"} onClick={() => !busy && onSignUp()}>
                  {t("signIn.createAccount", "Create an account")}
                </Button>
              ),
            })}
          </Text>
        )}
      </form>
    </PublicPage>
  );
}

export function TotpStep({
  recovery,
  codesLocked = false,
  expiresAt,
  code,
  error,
  onCodeChange,
  verifying,
  onVerify,
  onToggleRecovery,
}: {
  recovery: boolean;
  codesLocked?: boolean;
  expiresAt: string;
  code: string;
  error: string | undefined;
  onCodeChange: (code: string) => void;
  verifying: boolean;
  onVerify: (value?: string) => void;
  onToggleRecovery: () => void;
}) {
  return (
    <PublicPage
      title={t("signIn.twoStep", "Two-step verification")}
      description={
        codesLocked
          ? t("signIn.codesLockedHint", "Too many wrong codes locked your authenticator app; enter a recovery code.")
          : recovery
            ? t("signIn.recoveryHint", "Enter one of your recovery codes; each works once.")
            : t("signIn.codeHint", "Enter the 6-digit code from your authenticator app.")
      }
    >
      <form className="flex flex-col gap-16" onSubmit={(e) => (e.preventDefault(), (recovery ? code.trim() : code.length >= 6) && onVerify())}>
        {recovery ? (
          <Input
            label={t("signIn.recoveryCode", "Recovery code")}
            size="xl"
            value={code}
            onChange={(e) => onCodeChange(e.target.value)}
            error={error}
            autoComplete="one-time-code"
            autoFocus
            spellCheck={false}
          />
        ) : (
          <OTPInput
            aria-label={t("signIn.appCode", "Code from your authenticator app")}
            value={code}
            onValueChange={onCodeChange}
            onComplete={onVerify}
            loading={verifying}
            error={error}
            autoFocus
          />
        )}
        <Button
          type="submit"
          variant="primary"
          size="xl"
          fullWidth
          loading={verifying}
          {...disabledUntil(
            recovery
              ? code.trim()
                ? undefined
                : t("signIn.recoveryCodeNeeded", "Enter a recovery code")
              : code.length < 6
                ? t("signIn.codeNeeded", "Enter the 6-digit code")
                : undefined,
          )}
        >
          {t("signIn.verify", "Verify")}
        </Button>
        <Text variant="small" tone="secondary" className="text-center">
          {codesLocked
            ? t("signIn.challengeExpiresAlone", "The challenge expires {when}.", { when: formatRelative(expiresAt) })
            : tRich("signIn.challengeExpires", "The challenge expires {when}. {link}", {
                when: formatRelative(expiresAt),
                link: (
                  <Button variant="link" onClick={onToggleRecovery}>
                    {recovery ? t("signIn.useApp", "Use the authenticator app") : t("signIn.useRecovery", "Use a recovery code")}
                  </Button>
                ),
              })}
        </Text>
      </form>
    </PublicPage>
  );
}
