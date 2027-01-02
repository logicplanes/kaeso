import { useEffect, useRef, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { Button, Loader } from "@logicplanes/kaeso-ui";
import { api } from "~/api/client";
import type { UserView } from "~/api/generated/types";
import { forgetFragment, takeFragments } from "~/auth/fragment";
import { SERVER_SIGN_IN } from "~/auth/next";
import { sessionQuery } from "~/auth/session";
import { forgetUserData } from "~/auth/user-data";
import { useSubmit } from "~/features/public/form";
import { t } from "~/i18n";
import { PublicPage } from "~/shell/public-page";
import { usePageTitle } from "~/shell/title";
import { readStored, writeStored } from "~/storage";

const ANSWER_KEY = "kaeso:server-sign-in";

// The gateway's own page, which ends the sign-in only for the person who started it.
const callback = (answer: string): string => `/oauth/upstream/callback?${answer}`;

function arrived(): string | null {
  const { code, state, iss } = takeFragments("code", "state", "iss");
  return code && state ? new URLSearchParams({ code, state, ...(iss ? { iss } : {}) }).toString() : null;
}

function keep(answer: string): void {
  writeStored(ANSWER_KEY, answer, "session");
  for (const part of new URLSearchParams(answer).values()) forgetFragment(part);
}

/** Where an MCP server's sign-in arrives in a browser that isn't signed in to Kaeso as the person who started it. */
export function ServerSignInPage() {
  usePageTitle(t("signIn.serverTitle", "Finish the sign-in to the server"));
  const [answer] = useState(arrived);
  const [kept] = useState(() => readStored(ANSWER_KEY, "session"));
  if (answer) return <SignedInFirst answer={answer} />;
  if (kept) return <Finish answer={kept} />;
  return (
    <PublicPage
      title={t("signIn.serverEnded", "This sign-in has ended")}
      description={t("signIn.serverEndedHint", "Start it again from the MCP server in Kaeso.")}
    >
      <Button size="xl" fullWidth href="/">
        {t("signIn.appOpen", "Open Kaeso")}
      </Button>
    </PublicPage>
  );
}

function Finishing() {
  return (
    <PublicPage title={t("signIn.serverTitle", "Finish the sign-in to the server")}>
      <Loader size="lg" label={t("signIn.appChecking", "Checking who's signed in")} hideLabel className="self-center" />
    </PublicPage>
  );
}

function Finish({ answer }: { answer: string }) {
  const started = useRef(false);
  useEffect(() => {
    if (started.current) return;
    started.current = true;
    writeStored(ANSWER_KEY, null, "session");
    window.location.replace(callback(answer));
  }, [answer]);
  return <Finishing />;
}

function SignedInFirst({ answer }: { answer: string }) {
  const navigate = useNavigate();
  const session = useQuery({ ...sessionQuery, retry: false });
  const signedOut = session.isError || (session.isSuccess && !session.data.user);
  // Kept from the start, so that reloading the page tries again.
  useEffect(() => keep(answer), [answer]);
  useEffect(() => {
    if (signedOut) void navigate({ to: "/sign-in", search: { next: SERVER_SIGN_IN }, replace: true });
  }, [signedOut, navigate]);
  return session.data?.user ? <OtherAccount answer={answer} user={session.data.user} /> : <Finishing />;
}

function OtherAccount({ answer, user }: { answer: string; user: UserView }) {
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const { busy, submit } = useSubmit();
  const change = () =>
    submit(async () => {
      await api.POST("/platform/v1/auth/logout");
      queryClient.clear();
      forgetUserData();
      keep(answer);
      await navigate({ to: "/sign-in", search: { next: SERVER_SIGN_IN }, replace: true });
    });
  return (
    <PublicPage
      title={t("signIn.serverOther", "Another account started this sign-in")}
      description={
        user.email
          ? t("signIn.serverOtherHint", "This browser is signed in as {email}. If you started it, sign in with the account you used.", { email: user.email })
          : t("signIn.serverOtherHintNoEmail", "If you started it, sign in with the account you used.")
      }
    >
      <div className="flex flex-col gap-8">
        <Button variant="primary" size="xl" fullWidth autoFocus loading={busy} disabled={busy} onClick={() => void change()}>
          {t("signIn.appOtherAccount", "Use another account")}
        </Button>
        <Button variant="ghost" size="xl" fullWidth disabled={busy} href="/" onClick={() => writeStored(ANSWER_KEY, null, "session")}>
          {t("common.cancel", "Cancel")}
        </Button>
      </div>
    </PublicPage>
  );
}
