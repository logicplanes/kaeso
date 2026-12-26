import { useLayoutEffect, useRef, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Button, Checkbox, Dialog, Empty, List, Section, Text, icons } from "@logicplanes/kaeso-ui";
import { LoadFailed } from "~/features/org/load-failed";
import { api, data } from "~/api/client";
import type { GuardrailView, ProjectGuardrailView } from "~/api/generated/types";
import { guardrailsKey, guardrailsQuery, projectGuardrailsKey, projectGuardrailsQuery } from "~/api/queries/guardrails";
import { useApiMutation } from "~/auth/mutation";
import { useOrgRights } from "~/auth/session";
import { phaseWords } from "~/features/org/guardrails-page";
import { t } from "~/i18n";
import { EmptyRow } from "~/kaeso/setting-controls";
import { common } from "~/i18n/common";
import { toast } from "~/shell/toast";
import { useEdited } from "~/kaeso/unsaved";

export function GuardrailsSection({ org, project }: { org: string; project: string }) {
  const rights = useOrgRights(org);
  const canManage = rights.has("guardrails.manage");
  const used = useQuery(projectGuardrailsQuery(org, project));
  const [choosing, setChoosing] = useState(false);
  const list = used.data ?? [];
  const some = list.length > 0;
  const button = useRef<HTMLButtonElement & HTMLAnchorElement>(null);
  const opened = useRef(false);
  const choose = () => {
    opened.current = true;
    setChoosing(true);
  };
  // The first guardrail chosen, or the last one left out, moves the button that opened the dialog between the heading and
  // the empty row; the keyboard goes on from the one that is there now.
  useLayoutEffect(() => {
    if (opened.current && !choosing && document.activeElement === document.body) button.current?.focus({ preventScroll: true });
  }, [some, choosing]);
  if (used.isSuccess && list.length === 0 && !canManage) return null;
  return (
    <Section
      spacing="settings"
      title={t("project.guardrails.title", "Guardrails")}
      actions={
        canManage && list.length > 0 ? (
          <Button ref={button} size="sm" variant="quiet" icon={icons.edit} aria-label={t("project.guardrails.choose", "Choose guardrails")} onClick={choose} />
        ) : null
      }
    >
      {used.isError ? (
        <LoadFailed size="sm" query={used} title={t("project.guardrails.loadFailed", "The guardrails couldn't load")} />
      ) : used.isSuccess && list.length === 0 ? (
        <EmptyRow
          action={
            canManage && (
              <Button ref={button} size="sm" aria-label={t("project.guardrails.choose", "Choose guardrails")} onClick={choose}>
                {t("project.guardrails.chooseShort", "Choose")}
              </Button>
            )
          }
        >
          {t("project.guardrails.none", "No guardrails; requests go to models unchecked.")}
        </EmptyRow>
      ) : (
        <List
          stackOnPhone
          aria-label={t("project.guardrails.title", "Guardrails")}
          loading={used.isPending}
          items={list.map((g: ProjectGuardrailView, i) => ({
            id: g.id,
            textValue: g.name,
            title: g.name,
            subtitle: (
              <Text variant="small" tone="secondary">
                {phaseWords(g)}
              </Text>
            ),
            meta: (
              <Text variant="small" tone="secondary">
                {g.on_error === "allow"
                  ? t("project.guardrails.allowsOnError", "Lets requests through when it fails")
                  : t("project.guardrails.blocksOnError", "Refuses requests when it fails")}
              </Text>
            ),
            date: (
              <Text variant="small" tone="secondary">
                {t("project.guardrails.position", "{n} of {count}", { n: i + 1, count: list.length })}
              </Text>
            ),
          }))}
        />
      )}
      {list.length > 0 && (
        <Text as="p" variant="small" tone="secondary" className="mt-12">
          {t("project.guardrails.unchecked", "Realtime sessions, transcriptions, voice changes and media inside requests pass unchecked.")}
        </Text>
      )}
      {choosing && <ChooseDialog org={org} project={project} current={list} onClose={() => setChoosing(false)} />}
    </Section>
  );
}

function ChooseDialog({ org, project, current, onClose }: { org: string; project: string; current: ProjectGuardrailView[]; onClose: () => void }) {
  const all = useQuery(guardrailsQuery(org));
  const [chosen, setChosen] = useState<string[]>(current.map((g) => g.id));
  const unsaved = useEdited([chosen]);
  const list = all.data ?? [];
  const live = chosen.filter((id) => list.some((g) => g.id === id));
  const save = useApiMutation({
    mutationFn: async () =>
      data(
        await api.PUT("/platform/v1/orgs/{org}/guardrails/projects", {
          params: { path: { org } },
          body: { project, guardrails: live },
        }),
      ),
    invalidates: [projectGuardrailsKey(org, project), guardrailsKey(org)],
    onSuccess: () => {
      toast.success(t("project.guardrails.saved", "Guardrails saved"));
      onClose();
    },
  });
  const rank = (g: GuardrailView) => {
    const i = live.indexOf(g.id);
    return i < 0 ? live.length + list.indexOf(g) : i;
  };
  const ordered = [...list].sort((a, b) => rank(a) - rank(b));
  const toggle = (id: string, on: boolean) => setChosen(on ? [...live, id] : live.filter((x) => x !== id));
  const move = (id: string, by: -1 | 1) => {
    const next = live.filter((x) => x !== id);
    next.splice(live.indexOf(id) + by, 0, id);
    setChosen(next);
  };
  return (
    <Dialog
      open
      unsaved={unsaved}
      busy={save.isPending}
      onOpenChange={(o) => !o && onClose()}
      title={t("project.guardrails.choose", "Choose guardrails")}
      description={t("project.guardrails.chooseHint", "Requests pass the chosen guardrails from top to bottom.")}
      footer={
        <>
          <Dialog.Close>
            <Button>{common.cancel()}</Button>
          </Dialog.Close>
          <Button variant="primary" loading={save.isPending} onClick={() => save.mutate()}>
            {common.save()}
          </Button>
        </>
      }
    >
      {all.isSuccess && ordered.length === 0 ? (
        <Empty
          size="compact"
          title={t("org.guardrails.none", "No guardrails yet")}
          description={t("project.guardrails.addFirst", "Add one under Organization settings › Guardrails first.")}
        />
      ) : (
        <div className="flex flex-col">
          {ordered.map((g) => {
            const i = live.indexOf(g.id);
            return (
              <div key={g.id} className="flex items-center gap-8">
                <div className="min-w-0 flex-1">
                  <Checkbox checked={i >= 0} label={g.name} description={phaseWords(g)} onCheckedChange={(on) => toggle(g.id, on)} />
                </div>
                {i >= 0 && (
                  <>
                    <Button
                      variant="ghost"
                      size="xs"
                      icon={icons.moveUp}
                      aria-label={t("project.guardrails.up", "Move {name} up", { name: g.name })}
                      disabled={i === 0}
                      onClick={() => move(g.id, -1)}
                    />
                    <Button
                      variant="ghost"
                      size="xs"
                      icon={icons.moveDown}
                      aria-label={t("project.guardrails.down", "Move {name} down", { name: g.name })}
                      disabled={i === live.length - 1}
                      onClick={() => move(g.id, 1)}
                    />
                  </>
                )}
              </div>
            );
          })}
        </div>
      )}
    </Dialog>
  );
}
