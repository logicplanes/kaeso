import { useEffect, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { Button, Link, Spinner } from "@logicplanes/kaeso-ui";
import { api, data } from "~/api/client";
import type { UserView } from "~/api/generated/types";
import { toastApiError } from "~/api/toast-error";
import { appCallbackUrl, appSignInRequest, forgetAppSignIn, rememberAppSignIn, storedAppSignIn, type AppSignInRequest } from "~/auth/app-sign-in";
import { takeFragments } from "~/auth/fragment";
import { withSignInAgain } from "~/auth/mutation";
import { RecentSignInHost } from "~/auth/recent-sign-in";
import { sessionQuery } from "~/auth/session";
import { forgetUserData } from "~/auth/user-data";
import { useSubmit } from "~/features/public/form";
import { t } from "~/i18n";
import { PublicPage } from "~/shell/public-page";
import { usePageTitle } from "~/shell/title";

const HERE = "/sign-in/app";

function appRequest(): AppSignInRequest | null {
  const { challenge, state } = takeFragments("challenge", "state");
  return challenge === null && state === null ? storedAppSignIn() : appSignInRequest(challenge, state);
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
    void navigate({ to: "/sign-in", search: { next: HERE }, replace: true });
  }, [signedOut, navigate, request]);
  if (!session.data?.user) {
    return (
      <PublicPage title={t("signIn.appTitle", "Sign in to the Kaeso app")}>
        <div className="flex justify-center show-after-delay">
          <Spinner label={t("signIn.appChecking", "Checking who's signed in")} />
        </div>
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
      const handoff = await withSignInAgain(async () =>
        data(await api.POST("/platform/v1/auth/app-handoff", { body: { code_challenge: request.challenge, code_challenge_method: "S256" } })),
      );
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
    rememberAppSignIn(request);
    await navigate({ to: "/sign-in", search: { next: HERE }, replace: true });
  };

  if (outcome === "opened") {
    return (
      <PublicPage
        title={t("signIn.appOpened", "Back to the Kaeso app")}
        description={t("signIn.appOpenedHint", "The app finishes signing you in; you can close this tab.")}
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
      title={t("signIn.appConfirm", "Open the Kaeso app as {name}?", { name: user.name })}
      description={
        user.email
          ? t("signIn.appConfirmLead", "It signs in as {email}; continue only if you started this in the app.", { email: user.email })
          : t("signIn.appConfirmLeadNoEmail", "Continue only if you started this in the Kaeso app.")
      }
      footer={
        <Link href="#" variant="action" onClick={(e) => (e.preventDefault(), void otherAccount())}>
          {t("signIn.appOtherAccount", "Use another account")}
        </Link>
      }
    >
      <div className="flex flex-col gap-8">
        <Button variant="primary" size="xl" fullWidth autoFocus loading={busy} disabled={busy} onClick={() => void open()}>
          {t("signIn.appOpen", "Open Kaeso")}
        </Button>
        <Button variant="ghost" size="xl" fullWidth disabled={busy} onClick={cancel}>
          {t("common.cancel", "Cancel")}
        </Button>
      </div>
      <RecentSignInHost />
    </PublicPage>
  );
}
