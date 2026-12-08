import { useEffect, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { Button, Input, Spinner } from "@logicplanes/kaeso-ui";
import { api, data } from "~/api/client";
import { fieldError } from "~/api/field-error";
import { sessionQuery } from "~/auth/session";
import { t } from "~/i18n";
import { readStored, writeStored } from "~/storage";
import { PublicPage } from "~/shell/public-page";
import { toast } from "~/shell/toast";
import { usePageTitle } from "~/shell/title";
import { useSubmit } from "./form";

// The gateway draws codes from these letters: no vowels, so no words, and nothing that reads as a digit.
const CODE = /^[BCDFGHJKLMNPQRSTVWXZ]{8}$/;

const letters = (typed: string) => typed.replace(/[\s-]/g, "").toUpperCase();

// The code arrives in the fragment and waits here across a sign-in, so it is never part of an address a server sees.
const KEPT = "kaeso.device.code";

function arrived(): string {
  const linked = new URLSearchParams(window.location.hash.slice(1)).get("user_code");
  const code = (linked ?? readStored(KEPT, "session") ?? "").slice(0, 20);
  writeStored(KEPT, null, "session");
  if (linked) window.history.replaceState(window.history.state, "", window.location.pathname);
  return code;
}

export function DevicePage() {
  const [code] = useState(arrived);
  usePageTitle(t("public.deviceTitle", "Sign in a device"));
  const navigate = useNavigate();
  const session = useQuery({ ...sessionQuery, retry: false });
  const signedOut = session.isError || (session.isSuccess && !session.data.user);
  useEffect(() => {
    if (!signedOut) return;
    if (code) writeStored(KEPT, code, "session");
    void navigate({ to: "/sign-in", search: { next: "/device" }, replace: true });
  }, [signedOut, navigate, code]);
  if (!session.data?.user) {
    return (
      <PublicPage title={t("public.deviceTitle", "Sign in a device")}>
        <div className="flex justify-center show-after-delay">
          <Spinner label={t("public.deviceOpening", "Checking your sign-in")} />
        </div>
      </PublicPage>
    );
  }
  return <CodeForm initial={code} />;
}

// The code is never sent by opening a link alone: the person reads it against their device and continues themselves.
function CodeForm({ initial }: { initial: string }) {
  const navigate = useNavigate();
  const [code, setCode] = useState(initial);
  const { busy, error, setError, submit } = useSubmit();
  const complete = CODE.test(letters(code));
  const find = () =>
    submit(async () => {
      const found = data(await api.POST("/platform/v1/me/agent-requests/device", { body: { user_code: code } }));
      toast.dismiss();
      await navigate({ to: "/authorize", hash: `request=${found.request}`, replace: true });
    });
  return (
    <PublicPage title={t("public.deviceTitle", "Sign in a device")} description={t("public.deviceLead", "Enter the code your device or terminal shows.")}>
      <form
        className="flex flex-col gap-16"
        onSubmit={(e) => {
          e.preventDefault();
          void find();
        }}
      >
        <Input
          label={t("public.deviceCode", "Code")}
          size="xl"
          value={code}
          onChange={(e) => {
            setCode(e.target.value);
            setError(null);
          }}
          autoFocus
          autoComplete="off"
          autoCapitalize="characters"
          spellCheck={false}
          maxLength={20}
          error={fieldError(error, "user_code")}
        />
        <Button type="submit" variant="primary" size="xl" fullWidth loading={busy} disabled={!complete}>
          {t("common.continue", "Continue")}
        </Button>
      </form>
    </PublicPage>
  );
}
