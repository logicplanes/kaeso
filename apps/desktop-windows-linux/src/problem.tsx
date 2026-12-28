import { useEffect, useState } from "react";
import { Button, Icon, Spinner, icons } from "@logicplanes/kaeso-ui";
import { Status } from "./status";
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

export function Connecting({ t, shell, instance }: { t: Translate; shell: Shell; instance: Instance }) {
  return (
    <Status
      mark={<Spinner size="lg" />}
      title={t("connecting", { name: instance.name })}
      description={instance.address}
      actions={<Button onClick={() => void shell.showSelector()}>{t("problem.switch")}</Button>}
    />
  );
}

export function ProblemScreen({ t, shell, instance, problem }: { t: Translate; shell: Shell; instance: Instance; problem: Problem }) {
  const [asked, setAsked] = useState(false);
  const words = WORDS[problem.kind];
  const values = { name: instance.name, address: instance.address, status: problem.kind === "gateway" ? problem.status : "" };

  useEffect(() => {
    if (!words.retries) return;
    let timer: ReturnType<typeof setTimeout>;
    let left = false;
    const wait = () => {
      timer = setTimeout(
        () =>
          void shell.retryInstance(instance.id, true).finally(() => {
            if (!left) wait();
          }),
        RETRY_AFTER,
      );
    };
    wait();
    return () => {
      left = true;
      clearTimeout(timer);
    };
  }, [shell, instance.id, words.retries]);

  const retry = () => {
    if (asked) return;
    setAsked(true);
    void shell.retryInstance(instance.id, true).finally(() => setAsked(false));
  };

  return (
    <Status
      alert
      mark={<Icon icon={icons.instance} size="xl" />}
      title={t(words.title, values)}
      description={t(words.hint, values)}
      actions={
        <>
          <Button variant="primary" loading={asked} onClick={retry}>
            {t("problem.retry")}
          </Button>
          <Button onClick={() => void shell.openInBrowser(instance.id)}>{t("problem.browser")}</Button>
          <Button variant="ghost" onClick={() => void shell.showSelector()}>
            {t("problem.switch")}
          </Button>
        </>
      }
      note={words.retries ? t("problem.retrying") : undefined}
    />
  );
}
