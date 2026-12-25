import { useState } from "react";
import { Button, Dialog, DialogScope, Field, Input, KeyValue, Section, Segmented, Text, Textarea, icons } from "@logicplanes/kaeso-ui";
import { formatNumber, formatRelative } from "@logicplanes/kaeso-ui/format";
import { api, data } from "~/api/client";
import type { FeedbackView, LogEntryView } from "~/api/generated/types";
import { useApiMutation } from "~/auth/mutation";
import { useProjectRights } from "~/auth/rights";
import { toast } from "~/shell/toast";
import { t } from "~/i18n";
import { useEdited } from "~/kaeso/unsaved";
import { serviceAccountName, usePartyName } from "../keys/party";

const NAME = /^[a-z0-9._:-]{1,64}$/;
const DEFAULT_NAME = "score";

/** A score as the log writes it: yes or no for one sent as `true` or `false`, else the number. */
export const scoreText = (f: Pick<FeedbackView, "kind" | "score">): string =>
  f.kind === "boolean" ? (f.score >= 0.5 ? t("logs.feedback.yes", "Yes") : t("logs.feedback.no", "No")) : formatNumber(f.score, { maximumFractionDigits: 3 });

export const namedScore = (f: Pick<FeedbackView, "kind" | "score" | "name">): string =>
  t("logs.feedback.named", "{name}: {score}", { name: f.name, score: scoreText(f) });

const logViews = (org: string, project: string) => [["orgs", org, "projects", project, "logs"]];

export function FeedbackSection({ org, project, e, keyName }: { org: string; project: string; e: LogEntryView; keyName: (id: string) => string }) {
  const rights = useProjectRights(org, project);
  const partyName = usePartyName(org, project);
  const author = (f: FeedbackView): string =>
    f.author_kind === "key"
      ? t("logs.feedback.byKey", "Sent with the key {name}", { name: keyName(f.author_id) })
      : f.author_kind === "service_account"
        ? t("logs.feedback.byMember", "Set by {name}", { name: serviceAccountName(partyName({ kind: "service_account", id: f.author_id })) })
        : t("logs.feedback.byMember", "Set by {name}", { name: partyName({ kind: "user", id: f.author_id }) });
  const [open, setOpen] = useState(false);
  const canManage = rights.has("logs.feedback.manage");
  const remove = useApiMutation({
    mutationFn: async (name: string) =>
      data(
        await api.DELETE("/platform/v1/orgs/{org}/projects/{project}/logs/{log}/feedback/{name}", {
          params: { path: { org, project, log: e.id, name } },
        }),
      ),
    invalidates: logViews(org, project),
    onSuccess: () => toast(t("logs.feedback.removed", "Score removed")),
  });
  return (
    <Section
      title={t("logs.feedback.title", "Feedback")}
      spacing="none"
      actions={
        canManage ? (
          <Button size="sm" leadingIcon={icons.add} onClick={() => setOpen(true)}>
            {t("logs.feedback.add", "Score request")}
          </Button>
        ) : null
      }
    >
      {e.feedback.length === 0 ? (
        <Text tone="secondary">{t("logs.feedback.none", "No scores yet")}</Text>
      ) : (
        <KeyValue
          items={e.feedback.map((f) => ({
            label: f.name,
            span: "row" as const,
            wrap: true,
            value: (
              <span className="flex min-w-0 flex-col gap-4">
                <Text>{scoreText(f)}</Text>
                {f.comment && <Text tone="secondary">{f.comment}</Text>}
                <Text variant="small" tone="secondary">
                  {f.user
                    ? t("logs.feedback.metaUser", "From {user} · {author} · {when}", { author: author(f), when: formatRelative(f.updated_at), user: f.user })
                    : t("logs.feedback.meta", "{author} · {when}", { author: author(f), when: formatRelative(f.updated_at) })}
                </Text>
              </span>
            ),
            ...(canManage
              ? {
                  action: (
                    <Button
                      size="xs"
                      variant="ghost"
                      icon={icons.delete}
                      aria-label={t("logs.feedback.remove", "Remove the score {name}", { name: f.name })}
                      loading={remove.isPending && remove.variables === f.name}
                      onClick={() => remove.mutate(f.name)}
                    />
                  ),
                }
              : {}),
          }))}
        />
      )}
      <DialogScope open={open}>
        <ScoreDialog org={org} project={project} log={e.id} open={open} onOpenChange={setOpen} />
      </DialogScope>
    </Section>
  );
}

type Verdict = "yes" | "no" | "number";

function ScoreDialog({
  org,
  project,
  log,
  open,
  onOpenChange,
}: {
  org: string;
  project: string;
  log: string;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const [verdict, setVerdict] = useState<Verdict>("yes");
  const [number, setNumber] = useState("");
  const [name, setName] = useState(DEFAULT_NAME);
  const [comment, setComment] = useState("");
  const unsaved = useEdited([number, name, comment]);
  const value = Number(number.replace(",", "."));
  const numberOk = number.trim() !== "" && Number.isFinite(value) && value >= 0 && value <= 1;
  const save = useApiMutation({
    mutationFn: async () =>
      data(
        await api.POST("/platform/v1/orgs/{org}/projects/{project}/logs/{log}/feedback", {
          params: { path: { org, project, log } },
          body: {
            score: verdict === "number" ? value : verdict === "yes",
            name,
            ...(comment.trim() ? { comment: comment.trim() } : {}),
          },
        }),
      ),
    invalidates: logViews(org, project),
    onSuccess: () => {
      onOpenChange(false);
      toast(t("logs.feedback.saved", "Score saved"));
    },
  });
  const nameError = NAME.test(name) ? undefined : t("logs.feedback.nameRule", "Use 1 to 64 lowercase letters, digits, dots, underscores, colons or hyphens.");
  const numberError = verdict !== "number" || numberOk ? undefined : t("logs.feedback.numberRule", "Enter a number from 0 to 1.");
  const blocked = nameError ?? numberError;
  return (
    <Dialog
      busy={save.isPending}
      open={open}
      onOpenChange={onOpenChange}
      unsaved={unsaved}
      size="sm"
      title={t("logs.feedback.dialogTitle", "Score request")}
      description={t("logs.feedback.dialogHint", "Yes counts as 1, No as 0; a score replaces an earlier one of the same name.")}
      onSubmit={() => !blocked && save.mutate()}
      footer={
        <>
          <Dialog.Close>
            <Button>{t("common.cancel", "Cancel")}</Button>
          </Dialog.Close>
          <Button
            variant="primary"
            disabled={!!blocked}
            {...(blocked ? { disabledReason: blocked } : {})}
            loading={save.isPending}
            onClick={() => save.mutate()}
          >
            {t("logs.feedback.save", "Save score")}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-16">
        <Input
          label={t("common.name", "Name")}
          description={t("logs.feedback.nameHint", "What the score is about, such as tone.")}
          value={name}
          onChange={(e) => setName(e.target.value)}
          autoComplete="off"
          maxLength={64}
          {...(nameError ? { error: nameError } : {})}
        />
        <Field label={t("logs.feedback.score", "Score")}>
          <Segmented
            aria-label={t("logs.feedback.score", "Score")}
            value={verdict}
            onValueChange={(v) => setVerdict(v as Verdict)}
            fullWidth
            options={[
              { value: "yes", label: t("logs.feedback.yes", "Yes") },
              { value: "no", label: t("logs.feedback.no", "No") },
              { value: "number", label: t("logs.feedback.number", "Number") },
            ]}
          />
        </Field>
        {verdict === "number" && (
          <Input
            label={t("logs.feedback.numberLabel", "Score from 0 to 1")}
            value={number}
            onChange={(e) => setNumber(e.target.value)}
            inputMode="decimal"
            autoComplete="off"
            {...(number && numberError ? { error: numberError } : {})}
          />
        )}
        <Textarea label={t("logs.feedback.comment", "Comment")} optional value={comment} onChange={(e) => setComment(e.target.value)} maxLength={2000} />
      </div>
    </Dialog>
  );
}
