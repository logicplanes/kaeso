import { useEffect, useRef, useState } from "react";
import {
  AlertDialog,
  Avatar,
  Badge,
  Banner,
  Button,
  Dialog,
  DialogScope,
  Icon,
  Input,
  List,
  Menu,
  Spinner,
  Text,
  icons,
  cn,
  toast,
  type ListItemData,
} from "@logicplanes/kaeso-ui";
import { installOf, runs, stateOf, type State } from "./local";
import { Quiet, Stage } from "./stage";
import type { TextKey, Translate } from "./text";
import type { AddressCheck, Install, Instance, Local, Problem, Shell, Snapshot, Work } from "./types";

const DEMO = "demo.kaeso.app";

export type Selection = {
  t: Translate;
  shell: Shell;
  snapshot: Snapshot;
  local: Local;
  onSetUp: () => void;
  onWork: (name: string) => void;
  // The install that the Instance menu asks to delete.
  deleting?: string | undefined;
  onDeleted?: () => void;
};

type Notice = { text: string; anyway?: string };

export function problemText(problem: Problem): TextKey {
  return problem.kind === "not-kaeso" ? "address.notKaeso" : "address.unreachable";
}

function matches(instance: Instance, query: string): boolean {
  const needle = query.trim().toLowerCase();
  return needle === "" || instance.name.toLowerCase().includes(needle) || instance.address.toLowerCase().includes(needle);
}

const DOTS: Record<State["tone"], string> = {
  on: "bg-success",
  part: "bg-warning",
  off: "step-ahead",
  busy: "bg-fg-tertiary",
};

function Whereabouts({ t, install, work }: { t: Translate; install: Install | undefined; work: Work | undefined }) {
  const { word, tone } = stateOf(install, work);
  return (
    <span className="flex min-w-0 items-center gap-8">
      <span className="truncate">{t("local.here")}</span>
      <span aria-hidden className={cn("size-8 shrink-0 rounded-pill", DOTS[tone])} />
      <span className="shrink-0">{t(word)}</span>
    </span>
  );
}

// The two ways to begin, for somebody who has no instance yet.
export function Welcome({ t, shell, snapshot, local, onSetUp, onWork, onConnect }: Selection & { onConnect: () => void }) {
  const [busy, setBusy] = useState(false);
  const under = Object.entries(local.work).find(([, work]) => work.action === "set-up");
  const running = under?.[1].steps.find((step) => step.state === "running");
  const demo = async () => {
    setBusy(true);
    try {
      const check = await shell.checkAddress(DEMO);
      if (check.status === "kaeso") await shell.addInstance(check.url);
      else if (check.status === "known") await shell.openInstance(check.id);
      else toast.error(t("selector.demoUnreachable"));
    } catch {
      toast.error(t("selector.saveFailed"));
    } finally {
      setBusy(false);
    }
  };
  return (
    <Stage wide title={t("selector.first.title")} hint={t("selector.first.hint")}>
      <Trouble t={t} snapshot={snapshot} />
      <List
        inset
        density="comfortable"
        wrapSubtitle
        aria-label={t("selector.first.title")}
        items={[
          under
            ? {
                id: "work",
                title: t("work.setUp.named", { name: under[0] }),
                textValue: under[0],
                subtitle: t(under[1].phase === "failed" ? "local.state.failed" : running ? `step.${running.step}` : "now.ready"),
                leading: under[1].phase === "failed" ? <Way icon="warning" /> : <Way icon={undefined} />,
              }
            : { id: "run", title: t("way.run.title"), textValue: t("way.run.title"), subtitle: t("way.run.hint"), leading: <Way icon="instance" /> },
          {
            id: "connect",
            title: t("way.connect.title"),
            textValue: t("way.connect.title"),
            subtitle: t("way.connect.hint"),
            leading: <Way icon="language" />,
          },
        ]}
        onOpen={(item) => {
          if (item.id === "connect") onConnect();
          else if (under) onWork(under[0]);
          else onSetUp();
        }}
      />
      <div className="mt-16 flex justify-center">
        <Button variant="quiet" loading={busy} onClick={() => !busy && void demo()}>
          {t("selector.openDemo")}
        </Button>
      </div>
    </Stage>
  );
}

function Way({ icon }: { icon: keyof typeof icons | undefined }) {
  return (
    <span aria-hidden className="flex size-40 items-center justify-center rounded-org bg-fill-1 text-fg-secondary">
      {icon ? <Icon icon={icons[icon]} size="md" /> : <Spinner size="md" />}
    </span>
  );
}

function Trouble({ t, snapshot }: { t: Translate; snapshot: Snapshot }) {
  const { trouble, list } = snapshot;
  if (trouble === null) return null;
  return (
    <Banner className="mb-16" tone="warning" title={t(`list.${trouble}.title`)}>
      <span className="wrap-anywhere">{t(`list.${trouble}.hint`, { path: list })}</span>
    </Banner>
  );
}

export function Selector({ t, shell, snapshot, local, onSetUp, onWork, deleting, onDeleted, onBack }: Selection & { onBack?: (() => void) | undefined }) {
  const { instances, current } = snapshot;
  const [query, setQuery] = useState("");
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<Notice>();
  const [renaming, setRenaming] = useState<Instance>();
  const [removing, setRemoving] = useState<Instance>();
  const [chosen, setChosen] = useState<{ install: Install; title: string }>();
  const [asking, setAsking] = useState<{ install: Install; title: string }>();
  const [allowing, setAllowing] = useState<{ install: Install; title: string }>();
  const field = useRef<HTMLInputElement>(null);
  const shown = instances.filter((instance) => matches(instance, query));
  const first = instances.length === 0;
  const canClose = current !== null && instances.some((instance) => instance.id === current);

  useEffect(() => {
    field.current?.focus();
  }, []);

  useEffect(() => {
    if (!canClose) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape" && !event.defaultPrevented && !document.querySelector("[role=dialog],[role=alertdialog],[role=menu]"))
        void shell.closeSelector();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [canClose, shell]);

  const failed = () => toast.error(t("selector.saveFailed"));
  // The yes is for the install the question named, so the question goes when another has its name.
  const allowed = allowing && local.installs.find((one) => one.name === allowing.install.name);
  const asksServers = allowed?.address === allowing?.install.address && allowed?.instance === allowing?.install.instance ? allowed : undefined;
  const setServers = ({ name }: Install, on: boolean) => {
    onWork(name);
    void shell.localSetServers(name, on);
  };
  const toDelete = deleting === undefined ? undefined : local.installs.find((install) => install.name === deleting);
  // The question stays about the install it named, whatever the list says meanwhile.
  if (toDelete && !chosen) setChosen({ install: toDelete, title: instances.find((instance) => instance.id === toDelete.instance)?.name ?? toDelete.name });
  const rename = (instance: Instance, name: string) =>
    shell
      .renameInstance(instance.id, name)
      .catch((reason: unknown) => toast.error(reason === "taken" ? t("selector.nameTaken", { name }) : t("selector.saveFailed")));

  const add = async (address: string, { anyway = false, demo = false } = {}) => {
    setBusy(true);
    setNotice(undefined);
    try {
      const check: AddressCheck = anyway ? { status: "kaeso", url: address } : await shell.checkAddress(address);
      if (check.status === "invalid") setNotice({ text: t(check.reason === "insecure" ? "address.insecure" : "address.empty") });
      else if (check.status === "known") await shell.openInstance(check.id);
      // The field and its notice are about the address typed there, not about the demo.
      else if (check.status === "problem" && demo) toast.error(t("selector.demoUnreachable"));
      else if (check.status === "problem") setNotice({ text: t(problemText(check.problem)), anyway: check.url });
      else {
        await shell.addInstance(check.url);
        setQuery("");
      }
    } catch {
      failed();
    } finally {
      setBusy(false);
    }
  };

  const submit = () => {
    if (busy) return;
    const [only] = shown;
    if (only && shown.length === 1 && query.trim() !== "") void shell.openInstance(only.id);
    else void add(query);
  };

  const items: ListItemData[] = shown.map((instance) => {
    const at = instances.indexOf(instance);
    const install = local.available ? installOf(local, instance) : undefined;
    const work = install && local.work[install.name];
    return {
      id: instance.id,
      title:
        instance.id === current ? (
          <span className="flex min-w-0 items-center gap-8">
            <span className="min-w-0 truncate">{instance.name}</span>
            <Badge className="rounded-pill">{t("selector.current")}</Badge>
          </span>
        ) : (
          instance.name
        ),
      leading: <Avatar kind="org" name={instance.name} size={40} decorative />,
      textValue: instance.name,
      subtitle: install ? <Whereabouts t={t} install={install} work={work} /> : instance.address === instance.name ? undefined : instance.address,
      actions: (
        <Menu>
          <Menu.Trigger>
            <Button variant="ghost" size="xs" icon={icons.more} aria-label={t("selector.actions", { name: instance.name })} />
          </Menu.Trigger>
          {/* Beside the list the menu has the window's whole height, which one of an install needs. */}
          <Menu.Content side="right" align="start">
            {install && (
              <LocalItems
                t={t}
                shell={shell}
                install={install}
                busy={work !== undefined && work.phase !== "failed"}
                automatic={local.updates_itself.includes(install.name)}
                onUpdate={() => {
                  onWork(install.name);
                  void shell.localUpdate(install.name, false);
                }}
                onAutomatic={() => setAsking({ install, title: instance.name })}
                rootless={local.check?.docker === "running" && local.check.local_servers === null}
                onServers={(on) => (on ? setAllowing({ install, title: instance.name }) : setServers(install, false))}
              />
            )}
            <Menu.Item icon={icons.edit} onClick={() => setRenaming(instance)}>
              {t("selector.rename")}
            </Menu.Item>
            <Menu.Item icon={icons.moveUp} disabled={at === 0} onClick={() => void shell.moveInstance(instance.id, at - 1).catch(failed)}>
              {t("selector.moveUp")}
            </Menu.Item>
            <Menu.Item icon={icons.moveDown} disabled={at === instances.length - 1} onClick={() => void shell.moveInstance(instance.id, at + 1).catch(failed)}>
              {t("selector.moveDown")}
            </Menu.Item>
            <Menu.Separator />
            <Menu.Item icon={icons.openExternal} onClick={() => void shell.openInBrowser(instance.id)}>
              {t("selector.openInBrowser")}
            </Menu.Item>
            <Menu.Item icon={icons.copy} onClick={() => void shell.copyAddress(instance.id)}>
              {t("selector.copyAddress")}
            </Menu.Item>
            <Menu.Separator />
            {install ? (
              <Menu.Item
                icon={icons.delete}
                variant="danger"
                disabled={work !== undefined && work.phase !== "failed"}
                onClick={() => setChosen({ install, title: instance.name })}
              >
                {t("local.delete")}
              </Menu.Item>
            ) : (
              <Menu.Item icon={icons.delete} variant="danger" onClick={() => setRemoving(instance)}>
                {t("selector.remove")}
              </Menu.Item>
            )}
          </Menu.Content>
        </Menu>
      ),
    };
  });

  // A set-up under way has no instance yet.
  const listed = new Set(local.installs.filter((install) => install.instance !== null).map((install) => install.name));
  const under: ListItemData[] = Object.entries(local.work)
    .filter(([name, work]) => work.action === "set-up" && !listed.has(name) && query.trim() === "")
    .map(([name, work]) => ({
      id: `work:${name}`,
      title: t("work.setUp.named", { name }),
      textValue: name,
      subtitle: <Whereabouts t={t} install={undefined} work={work} />,
      leading: <Way icon={work.phase === "failed" ? "warning" : undefined} />,
    }));

  const openRow = (id: string) => {
    if (id.startsWith("work:")) return onWork(id.slice("work:".length));
    const install = local.installs.find((known) => known.instance === id);
    if (install && local.work[install.name]) return onWork(install.name);
    void shell.openInstance(id);
  };

  const form = (
    <form
      className="flex flex-col gap-16"
      noValidate
      onSubmit={(event) => {
        event.preventDefault();
        submit();
      }}
    >
      <div className="flex items-start gap-8">
        <div className="min-w-0 flex-1">
          <Input
            ref={field}
            type={first ? "text" : "search"}
            inputMode="url"
            autoComplete="off"
            autoCapitalize="off"
            spellCheck={false}
            aria-label={t(first ? "selector.first.address" : "selector.search")}
            placeholder={first ? "kaeso.example.com" : t("selector.search")}
            value={query}
            // Never undefined: the field would be built anew when a notice comes or goes, and drop the focus and what is being typed.
            error={notice?.text ?? ""}
            onChange={(event) => {
              setQuery(event.target.value);
              setNotice(undefined);
            }}
            onClear={() => {
              setQuery("");
              setNotice(undefined);
            }}
          />
        </div>
        <Button
          type="button"
          variant="primary"
          loading={busy}
          onClick={() => !busy && void add(query)}
          disabled={query.trim() === ""}
          reserveLabels={[t("selector.addAction")]}
        >
          {t("selector.addAction")}
        </Button>
      </div>
      {notice?.anyway !== undefined && (
        <div className="flex justify-end">
          <Button
            disabled={busy}
            onClick={() => {
              if (notice.anyway !== undefined) void add(notice.anyway, { anyway: true });
            }}
          >
            {t("selector.addAnyway")}
          </Button>
        </div>
      )}
    </form>
  );

  if (first)
    return (
      <Stage wide title={t(onBack ? "way.connect.title" : "selector.first.title")} hint={t("connect.hint")}>
        <Trouble t={t} snapshot={snapshot} />
        {form}
        <Quiet>
          <Button variant="quiet" disabled={busy} onClick={() => void add(DEMO, { demo: true })}>
            {t("selector.openDemo")}
          </Button>
          {onBack && (
            <Button variant="quiet" onClick={onBack}>
              {t("selector.back")}
            </Button>
          )}
        </Quiet>
      </Stage>
    );

  return (
    <main className="flex min-h-dvh flex-col bg-panel px-20 text-fg">
      <div className="mx-auto flex w-full max-w-560 flex-1 flex-col pt-40 pb-32 sm:pt-80">
        <header className="mb-20 flex min-h-36 items-center justify-between gap-16">
          <h1 className="text-title-lg font-semibold">{t("selector.title")}</h1>
          {canClose && (
            <Button variant="ghost" onClick={() => void shell.closeSelector()}>
              {t("selector.back")}
            </Button>
          )}
        </header>
        <Trouble t={t} snapshot={snapshot} />
        {form}
        <List
          className="mt-16 **:data-row:min-h-56"
          inset
          aria-label={t("selector.title")}
          items={[...under, ...items]}
          onOpen={(item) => openRow(item.id)}
          empty={
            notice ? undefined : (
              <div className="px-20 py-16">
                <Text tone="secondary" variant="small">
                  {t("selector.none")}
                </Text>
              </div>
            )
          }
        />
        {local.available && (
          <div className="mt-12 flex">
            <Button variant="quiet" leadingIcon={icons.add} onClick={onSetUp}>
              {t("local.new")}
            </Button>
          </div>
        )}
        <DialogScope open={renaming !== undefined}>
          {renaming && <Rename t={t} instance={renaming} onClose={() => setRenaming(undefined)} onRename={(name) => rename(renaming, name)} />}
        </DialogScope>
        <AlertDialog
          open={removing !== undefined}
          onOpenChange={(open) => {
            if (!open) setRemoving(undefined);
          }}
          title={t("remove.title", { name: removing?.name ?? "" })}
          description={t("remove.hint")}
          confirmLabel={t("remove.confirm")}
          cancelLabel={t("cancel")}
          onConfirm={() => (removing ? shell.removeInstance(removing.id).catch(failed) : undefined)}
        />
        <AlertDialog
          open={chosen !== undefined}
          onOpenChange={(open) => {
            if (open) return;
            setChosen(undefined);
            onDeleted?.();
          }}
          tone="danger"
          title={t("delete.title", { name: chosen?.title ?? "" })}
          description={t("delete.hint")}
          confirmText={chosen?.install.name ?? ""}
          confirmLabel={t("delete.confirm")}
          cancelLabel={t("cancel")}
          onConfirm={() => {
            if (!chosen) return;
            const { install, title } = chosen;
            shell
              .localRemove(install.name, install.address, install.instance)
              .catch((reason: unknown) => toast.error(t(reason === "unknown" ? "delete.changed" : "delete.notNow", { name: title })));
          }}
        />
        <AlertDialog
          open={asking !== undefined}
          onOpenChange={(open) => {
            if (!open) setAsking(undefined);
          }}
          tone="info"
          title={t("local.automatic.title", { name: asking?.title ?? "" })}
          description={t("local.automatic.hint")}
          confirmLabel={t("local.automatic.confirm")}
          cancelLabel={t("cancel")}
          onConfirm={() => {
            if (asking) void shell.localSetAutomatic(asking.install.name, true);
          }}
        />
        <AlertDialog
          open={asksServers !== undefined}
          onOpenChange={(open) => {
            if (!open) setAllowing(undefined);
          }}
          tone="info"
          title={t("local.servers.title", { name: allowing?.title ?? "" })}
          description={
            <>
              <span className="block">{t(local.check?.local_servers === "open" ? "local.servers.open" : "local.servers.all")}</span>
              {asksServers && runs(asksServers) && <span className="mt-8 block">{t("local.servers.restarts")}</span>}
            </>
          }
          confirmLabel={t("local.servers.confirm")}
          cancelLabel={t("cancel")}
          onConfirm={() => {
            if (asksServers) setServers(asksServers, true);
          }}
        />
      </div>
    </main>
  );
}

function Rename({ t, instance, onClose, onRename }: { t: Translate; instance: Instance; onClose: () => void; onRename: (name: string) => Promise<unknown> }) {
  const [name, setName] = useState(instance.name);
  const ready = name.trim() !== "";
  const submit = () => {
    if (!ready) return;
    void onRename(name.trim());
    onClose();
  };
  return (
    <Dialog
      open
      size="sm"
      title={t("rename.title")}
      description={t("rename.hint")}
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
      onSubmit={submit}
      footer={
        <>
          <Button onClick={onClose}>{t("cancel")}</Button>
          <Button variant="primary" disabled={!ready} onClick={submit}>
            {t("rename.submit")}
          </Button>
        </>
      }
    >
      <Input label={t("rename.name")} value={name} maxLength={80} autoFocus onChange={(event) => setName(event.target.value)} />
    </Dialog>
  );
}

function LocalItems({
  t,
  shell,
  install,
  busy,
  automatic,
  rootless,
  onUpdate,
  onAutomatic,
  onServers,
}: {
  t: Translate;
  shell: Shell;
  install: Install;
  busy: boolean;
  automatic: boolean;
  // This Docker leads to the computer only once its own settings allow it, which the command finds out.
  rootless: boolean;
  onUpdate: () => void;
  onAutomatic: () => void;
  onServers: (on: boolean) => void;
}) {
  const { name, update, local_servers: servers } = install;
  const aboutServers =
    servers === "by_hand"
      ? "local.servers.byHand"
      : servers === "off" && rootless
        ? "local.servers.rootless"
        : runs(install)
          ? "local.servers.restarts"
          : undefined;
  return (
    <>
      {runs(install) ? (
        <>
          <Menu.Item icon={icons.stop} disabled={busy} onClick={() => void shell.localStop(name)}>
            {t("local.stop")}
          </Menu.Item>
          <Menu.Item icon={icons.refresh} disabled={busy} onClick={() => void shell.localRestart(name)}>
            {t("local.restart")}
          </Menu.Item>
        </>
      ) : (
        <Menu.Item icon={icons.terminal} disabled={busy} onClick={() => void shell.localStart(name)}>
          {t("local.start")}
        </Menu.Item>
      )}
      {update !== null && (
        <>
          <Menu.Item icon={icons.update} disabled={busy} onClick={onUpdate}>
            {t("local.updateTo", { version: update })}
          </Menu.Item>
          <Menu.Item icon={icons.openExternal} onClick={() => void shell.localOpenNotes(name)}>
            {t("local.whatsNew", { version: update })}
          </Menu.Item>
        </>
      )}
      {/* An install with an updater of its own is asked in its console, under Settings › Instance › Updates. */}
      {!install.updater && (
        <Menu.CheckboxItem closeOnClick checked={automatic} onCheckedChange={(on: boolean) => (on ? onAutomatic() : void shell.localSetAutomatic(name, false))}>
          {t("local.automatic")}
        </Menu.CheckboxItem>
      )}
      {servers !== null && (
        <Menu.CheckboxItem
          closeOnClick
          checked={servers === "on"}
          disabled={busy || servers === "by_hand"}
          description={aboutServers && t(aboutServers)}
          onCheckedChange={onServers}
        >
          {t("local.servers")}
        </Menu.CheckboxItem>
      )}
      <Menu.Separator />
      <Menu.Item icon={icons.requestLog} onClick={() => void shell.localShowLog(name)}>
        {t("local.log")}
      </Menu.Item>
      <Menu.Item icon={icons.api} onClick={() => void shell.localCopyApiAddress(name)}>
        {t("local.copyApi")}
      </Menu.Item>
      <Menu.Item icon={icons.openExternal} onClick={() => void shell.localReveal(name)}>
        {t("local.folder")}
      </Menu.Item>
      <Menu.Separator />
    </>
  );
}
