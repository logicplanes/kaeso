import { useEffect } from "react";
import { Button, Empty, Loader, icons } from "@logicplanes/kaeso-ui";
import type { TextKey, Translate } from "./text";
import type { Instance, Problem, Shell } from "./types";

const RETRY_AFTER = 5000;

const WORDS: Record<Problem["kind"], { title: TextKey; hint: TextKey; retries: boolean }> = {
  "not-kaeso": { title: "problem.notKaeso.title", hint: "problem.notKaeso.hint", retries: false },
  "host-not-found": { title: "problem.hostNotFound.title", hint: "problem.hostNotFound.hint", retries: true },
  unreachable: { title: "problem.unreachable.title", hint: "problem.unreachable.hint", retries: true },
  "timed-out": { title: "problem.timedOut.title", hint: "problem.timedOut.hint", retries: true },
  gateway: { title: "problem.gateway.title", hint: "problem.gateway.hint", retries: true },
  certificate: { title: "problem.certificate.title", hint: "problem.certificate.hint", retries: false },
};

export function Connecting({ t, instance }: { t: Translate; instance: Instance }) {
  return (
    <main className="flex h-dvh items-center justify-center">
      <Loader size="lg" tone="tertiary" label={t("connecting", { name: instance.name })} />
    </main>
  );
}

export function ProblemScreen({ t, shell, instance, problem }: { t: Translate; shell: Shell; instance: Instance; problem: Problem }) {
  const words = WORDS[problem.kind];
  const values = { name: instance.name, address: instance.address, status: problem.kind === "gateway" ? problem.status : "" };

  useEffect(() => {
    if (!words.retries) return;
    const timer = setInterval(() => void shell.openInstance(instance.id), RETRY_AFTER);
    return () => clearInterval(timer);
  }, [shell, instance.id, words.retries]);

  return (
    <main className="flex h-dvh flex-col">
      <Empty
        tone="error"
        icon={icons.instance}
        title={t(words.title, values)}
        description={words.retries ? `${t(words.hint, values)} ${t("problem.retrying")}` : t(words.hint, values)}
        actions={
          <>
            <Button variant="primary" onClick={() => void shell.openInstance(instance.id)}>
              {t("problem.retry")}
            </Button>
            <Button onClick={() => void shell.openInBrowser(instance.id)}>{t("problem.browser")}</Button>
            <Button variant="ghost" onClick={() => void shell.showSelector()}>
              {t("problem.switch")}
            </Button>
          </>
        }
      />
    </main>
  );
}
