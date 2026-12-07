import { useEffect, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { Button, Input, Spinner } from "@logicplanes/kaeso-ui";
import { api, data } from "~/api/client";
import { fieldError } from "~/api/field-error";
import { sessionQuery } from "~/auth/session";
import { t } from "~/i18n";
import { PublicPage } from "~/shell/public-page";
import { usePageTitle } from "~/shell/title";
import { useSubmit } from "./form";

const CODE_LETTERS = 8;

const letters = (typed: string) => typed.replace(/[\s-]/g, "").toUpperCase();

export function DevicePage({ code }: { code: string }) {
  usePageTitle(t("public.deviceTitle", "Sign in a device"));
  const navigate = useNavigate();
  const session = useQuery({ ...sessionQuery, retry: false });
  const signedOut = session.isError || (session.isSuccess && !session.data.user);
  useEffect(() => {
    if (!signedOut) return;
    const next = code ? `/device?user_code=${encodeURIComponent(code)}` : "/device";
    void navigate({ to: "/sign-in", search: { next }, replace: true });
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
  const complete = letters(code).length === CODE_LETTERS;
  const find = () =>
    submit(async () => {
      const found = data(await api.POST("/platform/v1/me/agent-requests/device", { body: { user_code: code } }));
      await navigate({ to: "/authorize", hash: `request=${found.request}`, replace: true });
    });
  return (
    <PublicPage title={t("public.deviceTitle", "Sign in a device")} description={t("public.deviceLead", "Enter the code your device or terminal shows.")}>
      <form
        className="flex flex-col gap-16"
        onSubmit={(e) => {
          e.preventDefault();
          if (complete && !busy) void find();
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
          placeholder="BCDF-GHJK"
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
