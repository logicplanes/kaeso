import { useEffect, useRef, useState } from "react";
import {
  AlertDialog,
  Avatar,
  Badge,
  Banner,
  Button,
  Dialog,
  DialogScope,
  Input,
  List,
  Logo,
  Menu,
  Text,
  icons,
  cn,
  toast,
  type ListItemData,
} from "@logicplanes/kaeso-ui";
import type { TextKey, Translate } from "./text";
import type { AddressCheck, Instance, Problem, Shell, Snapshot } from "./types";

const DEMO = "demo.kaeso.app";

type Notice = { text: string; anyway?: string };

function problemText(problem: Problem): TextKey {
  return problem.kind === "not-kaeso" ? "address.notKaeso" : "address.unreachable";
}

function matches(instance: Instance, query: string): boolean {
  const needle = query.trim().toLowerCase();
  return needle === "" || instance.name.toLowerCase().includes(needle) || instance.address.toLowerCase().includes(needle);
}

export function Selector({ t, shell, snapshot }: { t: Translate; shell: Shell; snapshot: Snapshot }) {
  const { instances, current, trouble, list } = snapshot;
  const [query, setQuery] = useState("");
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<Notice>();
  const [renaming, setRenaming] = useState<Instance>();
  const [removing, setRemoving] = useState<Instance>();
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
      subtitle: instance.address === instance.name ? undefined : instance.address,
      actions: (
        <Menu>
          <Menu.Trigger>
            <Button variant="ghost" size="xs" icon={icons.more} aria-label={t("selector.actions", { name: instance.name })} />
          </Menu.Trigger>
          <Menu.Content align="end">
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
            <Menu.Item icon={icons.delete} variant="danger" onClick={() => setRemoving(instance)}>
              {t("selector.remove")}
            </Menu.Item>
          </Menu.Content>
        </Menu>
      ),
    };
  });

  return (
    <main className="flex min-h-dvh flex-col bg-panel px-20 text-fg">
      <div className={cn("mx-auto flex w-full flex-1 flex-col", first ? "max-w-440 justify-center py-32" : "max-w-560 pt-40 pb-32 sm:pt-80")}>
        {first ? (
          <header className="mb-28 flex flex-col items-center text-center">
            <Logo.Icon decorative className="h-72" />
            <h1 className="mt-20 text-title-lg font-semibold text-balance">{t("selector.first.title")}</h1>
            <p className="mt-8 text-body-lg text-pretty text-fg-secondary">{t("selector.first.hint")}</p>
          </header>
        ) : (
          <header className="mb-20 flex min-h-36 items-center justify-between gap-16">
            <h1 className="text-title-lg font-semibold">{t("selector.title")}</h1>
            {canClose && (
              <Button variant="ghost" onClick={() => void shell.closeSelector()}>
                {t("selector.back")}
              </Button>
            )}
          </header>
        )}
        {trouble !== null && (
          <Banner className="mb-16" tone="warning" title={t(`list.${trouble}.title`)}>
            <span className="wrap-anywhere">{t(`list.${trouble}.hint`, { path: list })}</span>
          </Banner>
        )}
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
                size="lg"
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
              size="lg"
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
        {!first && (
          <List
            className="mt-16 **:data-row:min-h-56"
            inset
            aria-label={t("selector.title")}
            items={items}
            ghost={false}
            onOpen={(item) => void shell.openInstance(item.id)}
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
        )}
        {first && (
          <div className="mt-16 flex justify-center">
            <Button variant="ghost" disabled={busy} onClick={() => void add(DEMO, { demo: true })}>
              {t("selector.openDemo")}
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
