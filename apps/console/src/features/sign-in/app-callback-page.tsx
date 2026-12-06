import { useEffect, useRef, useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { Button, Spinner } from "@logicplanes/kaeso-ui";
import { api } from "~/api/client";
import { isApiError } from "~/api/errors";
import { takeAppReturn } from "~/auth/app-sign-in";
import { forgetFragment, takeFragments } from "~/auth/fragment";
import { t } from "~/i18n";
import { browserSignIn, desktopShell } from "~/shell/desktop";
import { PublicPage } from "~/shell/public-page";
import { usePageTitle } from "~/shell/title";

export function AppCallbackPage() {
  usePageTitle(t("signIn.appSigningIn", "Signing in…"));
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const [handed] = useState(() => takeFragments("code", "verifier"));
  const [failure, setFailure] = useState<string | null>(() =>
    handed.code && handed.verifier ? null : t("signIn.appHandMissing", "The app didn't pass the sign-in on; start again from the app."),
  );
  const started = useRef(false);

  useEffect(() => {
    const { code, verifier } = handed;
    if (started.current || !code || !verifier) return;
    started.current = true;
    const forget = () => (forgetFragment(code), forgetFragment(verifier));
    api.POST("/platform/v1/auth/app-handoff/exchange", { body: { code, code_verifier: verifier } }).then(
      async () => {
        forget();
        await queryClient.resetQueries();
        await navigate({ href: takeAppReturn(), replace: true });
      },
      (e: unknown) => {
        forget();
        setFailure(isApiError(e) ? e.message : t("common.unreachable", "Can't reach the gateway; try again."));
      },
    );
  }, [handed, navigate, queryClient]);

  if (failure) {
    const again = () => (desktopShell() ? browserSignIn() : void navigate({ to: "/sign-in", replace: true }));
    return (
      <PublicPage title={t("signIn.appFailed", "The sign-in didn't finish")} description={failure}>
        <Button variant="primary" size="xl" fullWidth autoFocus onClick={again}>
          {t("common.tryAgain", "Try again")}
        </Button>
      </PublicPage>
    );
  }
  return (
    <PublicPage title={t("signIn.appSigningIn", "Signing in…")}>
      <div className="flex justify-center show-after-delay">
        <Spinner label={t("signIn.appSigningInLabel", "Signing you in to Kaeso")} />
      </div>
    </PublicPage>
  );
}
