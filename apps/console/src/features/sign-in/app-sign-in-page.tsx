import { useEffect, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { Button, Loader } from "@logicplanes/kaeso-ui";
import { api, data } from "~/api/client";
import type { UserView } from "~/api/generated/types";
import { toastApiError } from "~/api/toast-error";
import {
  APP_SIGN_IN_PATH,
  appCallbackUrl,
  appSignInRequest,
  forgetAppSignIn,
  rememberAppSignIn,
  storedAppSignIn,
  type AppSignInRequest,
} from "~/auth/app-sign-in";
import { takeFragments } from "~/auth/fragment";
import { withSignInAgain } from "~/auth/mutation";
import { RecentSignInHost } from "~/auth/recent-sign-in";
import { sessionQuery } from "~/auth/session";
import { forgetUserData } from "~/auth/user-data";
import { useSubmit } from "~/features/public/form";
import { t } from "~/i18n";
import { PublicPage } from "~/shell/public-page";
import { usePageTitle } from "~/shell/title";

function appRequest(): AppSignInRequest | null {
  const { challenge, state, recent, email } = takeFragments("challenge", "state", "recent", "email");
  return challenge === null && state === null ? storedAppSignIn() : appSignInRequest(challenge, state, recent, email);
}

export function AppSignInPage() {
  usePageTitle(t("signIn.appTitle", "Sign in to the Kaeso app"));
  const [request] = useState(appRequest);
  if (!request) {
    return (
      <PublicPage
        title={t("signIn.appLinkUnusable", "This sign-in link can't be used")}
        description={t("signIn.appLinkMissing", "Start again from the Kaeso app; it opens this page with its request.")}
      />
    );
  }
  return <SignedInFirst request={request} />;
}

function SignedInFirst({ request }: { request: AppSignInRequest }) {
  const navigate = useNavigate();
  const session = useQuery({ ...sessionQuery, retry: false });
  const signedOut = session.isError || (session.isSuccess && !session.data.user);
  useEffect(() => {
    if (!signedOut) return;
    rememberAppSignIn(request);
    void navigate({ to: "/sign-in", search: { next: APP_SIGN_IN_PATH }, replace: true });
  }, [signedOut, navigate, request]);
  if (!session.data?.user) {
    return (
      <PublicPage title={t("signIn.appTitle", "Sign in to the Kaeso app")}>
        <Loader size="lg" label={t("signIn.appChecking", "Checking who's signed in")} hideLabel className="self-center" />
      </PublicPage>
    );
  }
  return <Confirm request={request} user={session.data.user} />;
}

function Confirm({ request, user }: { request: AppSignInRequest; user: UserView }) {
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const [outcome, setOutcome] = useState<"opened" | "canceled" | null>(null);
  const { busy, submit } = useSubmit();

  const open = () =>
    submit(async () => {
      // Kept while a recent sign-in in this browser may leave the page for the identity provider and come back.
      rememberAppSignIn(request);
      const body = { code_challenge: request.challenge, code_challenge_method: "S256" as const, ...(request.recent ? { recent: true } : {}) };
      const handoff = await withSignInAgain(async () => data(await api.POST("/platform/v1/auth/app-handoff", { body })));
      forgetAppSignIn();
      setOutcome("opened");
      window.location.assign(appCallbackUrl(handoff.code, request.state));
    });
  const cancel = () => {
    forgetAppSignIn();
    setOutcome("canceled");
  };
  const otherAccount = async () => {
    try {
      await api.POST("/platform/v1/auth/logout");
    } catch (e) {
      toastApiError(e);
      return;
    }
    queryClient.clear();
    forgetUserData();
    const { email, ...other } = request;
    rememberAppSignIn(email && email.toLowerCase() !== user.email?.toLowerCase() ? request : other);
    await navigate({ to: "/sign-in", search: { next: APP_SIGN_IN_PATH }, replace: true });
  };

  if (outcome === "opened") {
    return (
      <PublicPage
        title={t("signIn.appOpened", "Back to the Kaeso app")}
        description={
          request.recent
            ? t("signIn.appRecentOpenedHint", "The app carries on with what you were doing; you can close this tab.")
            : t("signIn.appOpenedHint", "The app finishes signing you in; you can close this tab.")
        }
      />
    );
  }
  if (outcome === "canceled") {
    return (
      <PublicPage
        title={t("signIn.appCanceled", "Sign-in canceled")}
        description={t("signIn.appCanceledHint", "The Kaeso app stays signed out; you can close this tab.")}
      />
    );
  }
  return (
    <PublicPage
      title={
        request.recent
          ? t("signIn.appRecentTitle", "Confirm it's you for the Kaeso app")
          : t("signIn.appConfirm", "Open the Kaeso app as {name}?", { name: user.name })
      }
      description={
        !user.email
          ? t("signIn.appConfirmLeadNoEmail", "Continue only if you started this in the Kaeso app.")
          : request.recent
            ? t("signIn.appRecentLead", "Continue as {email} only if the Kaeso app just asked you to confirm it's you.", { email: user.email })
            : t("signIn.appConfirmLead", "It signs in as {email}; continue only if you started this in the app.", { email: user.email })
      }
      footer={
        <Button variant="link" onClick={() => void otherAccount()}>
          {t("signIn.appOtherAccount", "Use another account")}
        </Button>
      }
    >
      <div className="flex flex-col gap-8">
        <Button variant="primary" size="xl" fullWidth autoFocus loading={busy} disabled={busy} onClick={() => void open()}>
          {request.recent ? t("signIn.appRecentConfirm", "Confirm") : t("signIn.appOpen", "Open Kaeso")}
        </Button>
        <Button variant="ghost" size="xl" fullWidth disabled={busy} onClick={cancel}>
          {t("common.cancel", "Cancel")}
        </Button>
      </div>
      <RecentSignInHost />
    </PublicPage>
  );
}
