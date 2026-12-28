import { useState } from "react";
import { Button, Spinner } from "@logicplanes/kaeso-ui";
import { engineName } from "./local";
import { Quiet, Stage } from "./stage";
import type { Install, Instance, Local } from "./types";
import type { Page } from "./work";

export function Stopped({ t, shell, platform, instance, install, local }: Page & { instance: Instance; install: Install; local: Local }) {
  const [asked, setAsked] = useState(false);
  const { check } = local;
  const engine = check?.engine ? engineName(check.engine) : platform === "windows" ? "Docker Desktop" : "Docker";
  return (
    <Stage
      alert
      mark="instance"
      title={t("stopped.title", { name: instance.name })}
      hint={check?.docker === "stopped" ? t("stopped.hint.docker", { engine }) : t("stopped.hint")}
    >
      <Button
        fullWidth
        size="lg"
        variant="primary"
        autoFocus
        loading={asked}
        onClick={() => {
          if (asked) return;
          setAsked(true);
          void shell.localStart(install.name).finally(() => setAsked(false));
        }}
      >
        {t("local.start")}
      </Button>
      <Quiet>
        <Button variant="quiet" onClick={() => void shell.showSelector()}>
          {t("problem.switch")}
        </Button>
      </Quiet>
    </Stage>
  );
}

export function Ready({ t }: Pick<Page, "t">) {
  return (
    <Stage title={t("local.ready.title")} hint={t("local.ready.hint")}>
      <span className="flex justify-center">
        <Spinner size="md" />
      </span>
    </Stage>
  );
}
