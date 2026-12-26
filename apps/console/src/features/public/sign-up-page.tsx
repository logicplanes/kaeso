import { useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Navigate, useNavigate } from "@tanstack/react-router";
import { Button, Input, Link, Text } from "@logicplanes/kaeso-ui";
import { PublicPage } from "~/shell/public-page";
import { api, data } from "~/api/client";
import { forgetFragment, takeFragment } from "~/auth/fragment";
import { usePageTitle } from "~/shell/title";
import { signInMethodsQuery } from "~/auth/sign-in-api";
import { fieldError } from "~/api/field-error";
import { passwordHint, passwordOk, useSubmit } from "./form";
import { disabledUntil } from "~/shell/disabled-until";
import { t } from "~/i18n";
import { tRich } from "~/i18n/rich";

export function SignUpPage() {
  usePageTitle(t("public.createAnAccount", "Create an account"));
  const [email, setEmail] = useState("");
  const [sent, setSent] = useState<string | null>(null);
  const install = useQuery(signInMethodsQuery);
  const { busy, error, submit } = useSubmit();
  if (install.data?.set_up === false) return <Navigate to="/setup" replace />;
  if (install.data && !install.data.sign_up) {
    return (
      <PublicPage
        title={t("public.byInvitation", "Accounts here are by invitation")}
        description={t("public.byInvitationHint", "Ask an administrator to invite you.")}
      >
        <Button size="xl" fullWidth href="/sign-in">
          {t("public.backToSignIn", "Back to sign in")}
        </Button>
      </PublicPage>
    );
  }
  if (sent) {
    return (
      <PublicPage title={t("public.checkEmail", "Check your email")} description={sent}>
        <Button size="xl" fullWidth href="/sign-in">
          {t("public.backToSignIn", "Back to sign in")}
        </Button>
      </PublicPage>
    );
  }
  return (
    <PublicPage
      title={t("public.createAnAccount", "Create an account")}
      description={t("public.createAnAccountHint", "We email you a link to finish your account.")}
    >
      <form
        className="flex flex-col gap-16"
        onSubmit={(e) => {
          e.preventDefault();
          if (!email.trim()) return;
          void submit(async () => {
            setSent(data(await api.POST("/platform/v1/auth/signup", { body: { email: email.trim() } })).message);
          });
        }}
      >
        <Input
          label={t("common.email", "Email")}
          size="xl"
          type="email"
          value={email}
          onChange={(e) => setEmail(e.target.value)}
          autoComplete="email"
          autoFocus
          error={fieldError(error, "email")}
        />
        <Button
          type="submit"
          variant="primary"
          size="xl"
          fullWidth
          loading={busy}
          {...disabledUntil(email.trim() ? undefined : t("public.emailNeeded", "Enter your email address"))}
        >
          {t("common.continue", "Continue")}
        </Button>
        <Text variant="small" tone="secondary" className="text-center">
          {tRich("public.haveAccount", "Have an account? {link}", {
            link: (
              <Link href="/sign-in" variant="action">
                {t("public.signIn", "Sign in")}
              </Link>
            ),
          })}
        </Text>
      </form>
    </PublicPage>
  );
}

export function SignUpVerifyPage() {
  usePageTitle(t("public.finishAccount", "Finish your account"));
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const [token] = useState(() => takeFragment("token"));
  const [name, setName] = useState("");
  const [password, setPassword] = useState("");
  const { busy, error, submit } = useSubmit();
  const needs = !name.trim()
    ? t("public.nameNeeded", "Enter your name")
    : password !== "" && !passwordOk(password)
      ? t("public.passwordOrNone", "Make the password 12 to 128 characters, or leave it empty")
      : undefined;
  const ready = !!token && !needs;
  if (error?.type === "authentication") {
    return (
      <PublicPage
        title={t("public.linkUsed", "This link has expired or was already used")}
        description={t("public.signUpLinkOnce", "A sign-up link works once; start again for a new one.")}
      >
        <Button variant="primary" size="xl" fullWidth href="/sign-up">
          {t("public.startAgain", "Start again")}
        </Button>
      </PublicPage>
    );
  }
  if (!token) {
    return (
      <PublicPage
        title={t("public.needsSignUpLink", "This page needs the sign-up link")}
        description={t("public.needsSignUpLinkHint", "Open the link from the sign-up email; it ends with #token=…")}
      >
        <Button size="xl" fullWidth href="/sign-up">
          {t("public.startAgain", "Start again")}
        </Button>
      </PublicPage>
    );
  }
  return (
    <PublicPage
      title={t("public.finishAccount", "Finish your account")}
      description={t("public.finishAccountHint", "Choose the name people see; a password is optional.")}
    >
      <form
        className="flex flex-col gap-16"
        onSubmit={(e) => {
          e.preventDefault();
          if (!ready || !token) return;
          void submit(async () => {
            await api.POST("/platform/v1/auth/signup/verify", { body: { token, name: name.trim(), ...(password ? { password } : {}) } });
            forgetFragment(token);
            await queryClient.resetQueries();
            await navigate({ to: "/", replace: true });
          });
        }}
      >
        <Input
          label={t("common.name", "Name")}
          size="xl"
          value={name}
          onChange={(e) => setName(e.target.value)}
          autoComplete="name"
          autoFocus
          maxLength={100}
          error={fieldError(error, "name")}
        />
        <Input
          type="password"
          label={t("public.password", "Password")}
          optional
          size="xl"
          value={password}
          onChange={(e) => setPassword(e.target.value)}
          autoComplete="new-password"
          description={passwordHint(password, t("public.passwordOptionalHint", "Leave empty to sign in with a link by email."))}
          error={fieldError(error, "password")}
        />
        <Button type="submit" variant="primary" size="xl" fullWidth loading={busy} {...disabledUntil(needs, !token)}>
          {t("public.createAccount", "Create account")}
        </Button>
      </form>
    </PublicPage>
  );
}
