import { useEffect, useRef, useState } from "react";
import { Button, CodeBlock, Input, Switch, icons } from "@logicplanes/kaeso-ui";
import { LOW_MEMORY, NAME, engineName, freeName } from "./local";
import { Quiet, Stage } from "./stage";
import type { Local } from "./types";
import type { Page } from "./work";

const PORTS = { first: 1024, last: 65535 };

// A set-up that was begun goes on under its name.
export type Begun = { name: string; port: number | null; servers: boolean };

export function SetUp({
  t,
  shell,
  local,
  begun,
  stopped,
  onStart,
  onServer,
  onLeave,
}: Page & {
  local: Local;
  begun: Begun | undefined;
  // Somebody cancelled it; otherwise they are here to choose another port.
  stopped: boolean;
  onStart: (name: string) => void;
  onServer: () => void;
  onLeave: () => void;
}) {
  const [shown, setShown] = useState(begun !== undefined && (!stopped || begun.servers));
  const [name, setName] = useState(begun?.name);
  const [port, setPort] = useState(begun?.port?.toString());
  const [servers, setServers] = useState(begun?.servers ?? false);
  const [asked, setAsked] = useState(false);
  const began = useRef(false);
  const { check } = local;

  const chosen = name ?? freeName(local);
  // One that stopped halfway keeps the port it has while its services run; another program may have taken it otherwise.
  const half = local.installs.find((install) => install.name === chosen && install.instance === null);
  const has = half !== undefined && half.state !== "stopped" && half.state !== "unknown" ? half.port : null;
  const number = port ?? String(has ?? check?.port ?? 8080);
  const wrongName = NAME.test(chosen)
    ? local.installs.some((install) => install.name === chosen && install.instance !== null)
      ? t("setUp.name.taken", { name: chosen })
      : ""
    : t("setUp.name.rule");
  const wrongPort = /^\d+$/.test(number) && Number(number) >= PORTS.first && Number(number) <= PORTS.last ? "" : t("setUp.port.rule");
  const ready = wrongName === "" && wrongPort === "";
  // Its first start decides it; from then on it is changed in the install's menu.
  const reach = half?.local_servers ? null : (check?.local_servers ?? null);

  const start = () => {
    if (!ready || asked) return;
    setAsked(true);
    // Without a choice the command takes the first free port itself, also when another program was faster.
    void shell
      .localSetUp(chosen, port === undefined && half === undefined ? null : Number(number), servers && reach !== null)
      .then(() => onStart(chosen))
      .catch(() => setAsked(false));
  };

  useEffect(() => void shell.localLook(), [shell]);

  // Without Docker there is nothing to decide yet: setting up begins, and waits until it is there.
  const missing = check?.docker === "missing" && begun === undefined && !shown;
  useEffect(() => {
    if (!missing || began.current) return;
    began.current = true;
    start();
  });

  const low = check?.docker === "running" && check.memory !== null && check.memory > 0 && check.memory < LOW_MEMORY;
  const engine = check?.engine && check.engine !== "engine" ? engineName(check.engine) : undefined;
  const hint = stopped ? t("setUp.stopped") : low ? t("setUp.memory") : engine === undefined ? t("setUp.hint") : t("setUp.hint.engine", { engine });

  return (
    <Stage
      title={t("setUp.title")}
      hint={hint}
      foot={
        <Button variant="quiet" onClick={onServer}>
          {t("setUp.toServer")}
        </Button>
      }
    >
      <form
        noValidate
        onSubmit={(event) => {
          event.preventDefault();
          start();
        }}
      >
        {shown && (
          <div id="set-up-options" className="mb-20">
            <div className="flex items-start gap-12">
              <div className="min-w-0 flex-1">
                <Input
                  label={t("rename.name")}
                  value={chosen}
                  maxLength={32}
                  autoFocus
                  autoCapitalize="off"
                  autoComplete="off"
                  spellCheck={false}
                  error={wrongName}
                  onChange={(event) => setName(event.target.value)}
                />
              </div>
              <div className="w-96 shrink-0">
                <Input
                  label={t("setUp.port")}
                  value={number}
                  inputMode="numeric"
                  maxLength={5}
                  error={wrongPort}
                  onChange={(event) => setPort(event.target.value)}
                />
              </div>
            </div>
            {ready && <p className="mt-8 text-small text-fg-secondary">{t("setUp.answersAt", { port: number })}</p>}
            {reach !== null && (
              <Switch className="mt-16" checked={servers} onCheckedChange={setServers} label={t("local.servers")} description={t(`local.servers.${reach}`)} />
            )}
          </div>
        )}
        <Button type="submit" fullWidth variant="primary" autoFocus={!shown} loading={asked} disabled={!ready}>
          {t("setUp.submit")}
        </Button>
      </form>
      <Quiet>
        <Button
          variant="quiet"
          aria-expanded={shown}
          aria-controls="set-up-options"
          trailingIcon={shown ? icons.chevronUp : icons.chevronDown}
          onClick={() => setShown(!shown)}
        >
          {t("setUp.options")}
        </Button>
        <Button variant="quiet" onClick={onLeave}>
          {t("cancel")}
        </Button>
      </Quiet>
    </Stage>
  );
}

const DOMAIN = /^(?=.{4,253}$)([a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?\.)+[a-z][a-z0-9-]*[a-z0-9]$/;

export function Server({ t, shell, onConnect, onLocal }: Page & { onConnect: (address: string) => Promise<string | undefined>; onLocal: () => void }) {
  const [domain, setDomain] = useState("");
  const [asked, setAsked] = useState(false);
  const [problem, setProblem] = useState("");
  const typed = domain
    .trim()
    .toLowerCase()
    .replace(/^https:\/\//, "")
    .replace(/\/+$/, "");
  // Only a real domain goes into the command, so what stands there is safe to run.
  const fits = DOMAIN.test(typed);
  const connect = () => {
    if (!fits || asked) return;
    setAsked(true);
    void onConnect(typed)
      .then((wrong) => setProblem(wrong ?? ""))
      .finally(() => setAsked(false));
  };
  return (
    <Stage title={t("server.title")} hint={t("server.hint")}>
      <form
        className="flex flex-col gap-16"
        noValidate
        onSubmit={(event) => {
          event.preventDefault();
          connect();
        }}
      >
        <Input
          label={t("server.domain")}
          placeholder="kaeso.example.com"
          value={domain}
          inputMode="url"
          autoFocus
          autoCapitalize="off"
          autoComplete="off"
          spellCheck={false}
          error={problem}
          onChange={(event) => {
            setDomain(event.target.value);
            setProblem("");
          }}
        />
        <CodeBlock wrap lang="text" code={`curl -fsSL https://kaeso.app/install.sh | sh -s -- --domain ${fits ? typed : "kaeso.example.com"}`} />
        <Button type="submit" fullWidth variant="primary" disabled={!fits} loading={asked}>
          {t("server.connect")}
        </Button>
      </form>
      <Quiet>
        <Button variant="quiet" trailingIcon={icons.openExternal} onClick={() => void shell.localOpenGuide("server")}>
          {t("server.guide")}
        </Button>
        <Button variant="quiet" onClick={onLocal}>
          {t("server.toLocal")}
        </Button>
      </Quiet>
    </Stage>
  );
}
