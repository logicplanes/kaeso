import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { AlertDialog, Button, DialogScope, Empty, List, Menu, Text, icons } from "@logicplanes/kaeso-ui";
import { api, data } from "~/api/client";
import type { GuardrailView, GuardrailWithSecret } from "~/api/generated/types";
import { guardrailsKey, guardrailsQuery } from "~/api/queries/guardrails";
import { useApiMutation } from "~/auth/mutation";
import { useOrgRights } from "~/auth/session";
import { t } from "~/i18n";
import { common } from "~/i18n/common";
import { usePageCreateAction } from "~/shell/create-action";
import { toast } from "~/shell/toast";
import { GuardrailDialog, SecretDialog } from "./guardrail-dialog";
import { GuardrailTestDialog } from "./guardrail-test-dialog";
import { LoadFailed } from "./load-failed";
import { OrgPage } from "./org-page";
import { PageSection } from "~/shell/settings-page";
import { tRich } from "~/i18n/rich";
import { Named } from "~/kaeso/named";

export function phaseWords(g: Pick<GuardrailView, "phases" | "streams">): string {
  const request = g.phases.includes("request");
  const reply = g.phases.includes("reply");
  if (request && reply) {
    return g.streams === "hold"
      ? t("org.guardrails.phases.bothHold", "Requests and replies, streams held")
      : t("org.guardrails.phases.both", "Requests and replies");
  }
  if (reply) {
    return g.streams === "hold" ? t("org.guardrails.phases.replyHold", "Replies, streams held") : t("org.guardrails.phases.reply", "Replies");
  }
  return t("org.guardrails.phases.request", "Requests");
}

export function GuardrailsPage({ org }: { org: string }) {
  const rights = useOrgRights(org);
  const canView = rights.has("guardrails.view");
  const canManage = rights.has("guardrails.manage");
  const guardrails = useQuery({ ...guardrailsQuery(org), enabled: canView });
  const [adding, setAdding] = useState(false);
  const [editing, setEditing] = useState<GuardrailView | null>(null);
  const [testing, setTesting] = useState<GuardrailView | null>(null);
  const [deleting, setDeleting] = useState<GuardrailView | null>(null);
  const [deleteOpen, setDeleteOpen] = useState(false);
  const [secret, setSecret] = useState<GuardrailWithSecret | null>(null);
  usePageCreateAction(canView && canManage ? { label: t("org.guardrails.add", "Add guardrail"), run: () => setAdding(true) } : null);

  const rotate = useApiMutation({
    mutationFn: async (g: GuardrailView) =>
      data(await api.POST("/platform/v1/orgs/{org}/guardrails/{guardrail}/secret", { params: { path: { org, guardrail: g.id } } })),
    invalidates: [guardrailsKey(org)],
    onSuccess: setSecret,
  });

  const items = (guardrails.data ?? []).map((g) => ({
    id: g.id,
    textValue: g.name,
    title: g.name,
    subtitle: (
      <Text variant="small" tone="secondary" truncate>
        {g.url ?? t("org.guardrails.kind.rules", "Built-in rules")}
      </Text>
    ),
    meta: (
      <Text variant="small" tone="secondary">
        {phaseWords(g)}
      </Text>
    ),
    date: (
      <Text variant="small" tone="secondary">
        {t("org.guardrails.projectCount", "{count, plural, =0 {No projects} one {# project} other {# projects}}", { count: g.projects.length })}
      </Text>
    ),
    ...(canManage && {
      actions: (
        <Menu>
          <Menu.Trigger>
            <Button variant="ghost" icon={icons.more} aria-label={t("org.guardrails.actions", "Actions for {name}", { name: g.name })} size="xs" />
          </Menu.Trigger>
          <Menu.Content align="end">
            {canManage && (
              <Menu.Item icon={icons.edit} onClick={() => setEditing(g)}>
                {common.edit()}
              </Menu.Item>
            )}
            {canManage && (
              <Menu.Item icon={icons.send} onClick={() => setTesting(g)}>
                {t("org.guardrails.test", "Test")}
              </Menu.Item>
            )}
            {g.kind === "http" &&
              (canManage ? (
                <Menu.Item icon={icons.key} onClick={() => rotate.mutate(g)}>
                  {t("org.guardrails.newSecret", "New secret")}
                </Menu.Item>
              ) : null)}
            {canManage && (
              <Menu.Item
                icon={icons.delete}
                variant="danger"
                onClick={() => {
                  setDeleting(g);
                  setDeleteOpen(true);
                }}
              >
                {common.delete()}
              </Menu.Item>
            )}
          </Menu.Content>
        </Menu>
      ),
    }),
  }));

  return (
    <OrgPage
      org={org}
      title={t("org.guardrails.title", "Guardrails")}
      hidden={t("org.guardrails.hidden", "You can't see the guardrails here")}
      right="guardrails.view"
      actions={
        canManage ? (
          <Button size="sm" variant="primary" leadingIcon={icons.add} onClick={() => setAdding(true)}>
            {t("org.guardrails.add", "Add guardrail")}
          </Button>
        ) : null
      }
    >
      <PageSection
        count={
          guardrails.data?.length
            ? t("org.guardrails.count", "{count, plural, one {# guardrail} other {# guardrails}}", { count: guardrails.data.length })
            : undefined
        }
      >
        <List
          stackOnPhone
          aria-label={t("org.guardrails.title", "Guardrails")}
          items={items}
          loading={guardrails.isPending}
          ghost={!guardrails.isError && { meta: 1 }}
          empty={
            guardrails.isError ? (
              <LoadFailed query={guardrails} title={t("org.guardrails.loadFailed", "The guardrails couldn't load")} size="md" />
            ) : (
              <Empty
                title={t("org.guardrails.none", "No guardrails yet")}
                description={t("org.guardrails.noneHint", "Services that check requests and replies; add one, then choose it in each project.")}
              />
            )
          }
        />
      </PageSection>
      {adding && <GuardrailDialog org={org} onClose={() => setAdding(false)} />}
      {editing && <GuardrailDialog org={org} guardrail={editing} onClose={() => setEditing(null)} />}
      {testing && <GuardrailTestDialog org={org} guardrail={testing} onClose={() => setTesting(null)} />}
      {secret && <SecretDialog created={secret} onClose={() => setSecret(null)} />}
      {deleting && (
        <DialogScope open={deleteOpen}>
          <DeleteGuardrailDialog org={org} guardrail={deleting} open={deleteOpen} onOpenChange={setDeleteOpen} />
        </DialogScope>
      )}
    </OrgPage>
  );
}

function DeleteGuardrailDialog({
  org,
  guardrail,
  open,
  onOpenChange,
}: {
  org: string;
  guardrail: GuardrailView;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const remove = useApiMutation({
    mutationFn: async () => data(await api.DELETE("/platform/v1/orgs/{org}/guardrails/{guardrail}", { params: { path: { org, guardrail: guardrail.id } } })),
    invalidates: [guardrailsKey(org), ["orgs", org, "projects"]],
    onSuccess: () => {
      onOpenChange(false);
      toast.success(t("org.guardrails.deleted", "{name} deleted", { name: guardrail.name }));
    },
    onError: () => onOpenChange(false),
  });
  return (
    <AlertDialog
      open={open}
      onOpenChange={onOpenChange}
      tone="danger"
      title={t("org.guardrails.deleteConfirm", "Delete guardrail?")}
      description={tRich(
        "org.guardrails.deleteHint",
        "{count, plural, =0 {No project uses {name}.} one {# project is no longer checked by {name}, at once.} other {# projects are no longer checked by {name}, at once.}}",
        { count: guardrail.projects.length, name: <Named>{guardrail.name}</Named> },
      )}
      confirmLabel={t("org.guardrails.deleteButton", "Delete guardrail")}
      loading={remove.isPending}
      onConfirm={() => remove.mutateAsync()}
    />
  );
}
