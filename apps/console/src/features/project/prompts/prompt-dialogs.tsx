import { useState } from "react";
import { AlertDialog, Button, Checkbox, Collapsible, Dialog, Input, Select, Text, Textarea, icons } from "@logicplanes/kaeso-ui";
import { api, data } from "~/api/client";
import { fieldError } from "~/api/field-error";
import type { PromptRole, PromptVersionCreate, PromptVersionView, PromptView } from "~/api/generated/types";
import { promptsKey } from "~/api/queries/prompts";
import { useApiMutation } from "~/auth/mutation";
import { t } from "~/i18n";
import { useEdited } from "~/kaeso/unsaved";
import { CodeText } from "~/kaeso/code-text";
import { common } from "~/i18n/common";
import { toast } from "~/shell/toast";
import { placeholders, versionName } from "./text";
import { tRich } from "~/i18n/rich";
import { Named } from "~/kaeso/named";

type Message = { role: PromptRole; content: string };

type Draft = {
  messages: Message[];
  defaults: Record<string, string>;
  model: string;
  temperature: string;
  topP: string;
  maxTokens: string;
  effort: string;
  note: string;
  production: boolean;
};

const EFFORTS = ["none", "minimal", "low", "medium", "high", "xhigh", "max"];

const fresh = (): Draft => ({
  messages: [
    { role: "system", content: "" },
    { role: "user", content: "" },
  ],
  defaults: {},
  model: "",
  temperature: "",
  topP: "",
  maxTokens: "",
  effort: "",
  note: "",
  production: true,
});

/** A draft that starts from a version, for its next one. */
export const draftOf = (v: PromptVersionView): Draft => ({
  messages: v.messages.map((m) => ({ role: m.role, content: m.content })),
  defaults: Object.fromEntries(v.variables.flatMap((x) => (x.default == null ? [] : [[x.name, x.default]]))),
  model: v.settings.model ?? "",
  temperature: v.settings.temperature?.toString() ?? "",
  topP: v.settings.top_p?.toString() ?? "",
  maxTokens: v.settings.max_output_tokens?.toString() ?? "",
  effort: v.settings.reasoning_effort ?? "",
  note: "",
  production: v.labels.includes("production"),
});

const number = (s: string) => (s.trim() === "" ? undefined : Number(s.replace(",", ".")));

export function versionBody(d: Draft): PromptVersionCreate {
  const used = d.messages.flatMap((m) => placeholders(m.content));
  const temperature = number(d.temperature);
  const topP = number(d.topP);
  const maxTokens = number(d.maxTokens);
  return {
    messages: d.messages,
    variables: Object.entries(d.defaults)
      .filter(([name, value]) => used.includes(name) && value !== "")
      .map(([name, value]) => ({ name, default: value })),
    settings: {
      ...(d.model.trim() ? { model: d.model.trim() } : {}),
      ...(temperature !== undefined ? { temperature } : {}),
      ...(topP !== undefined ? { top_p: topP } : {}),
      ...(maxTokens !== undefined ? { max_output_tokens: maxTokens } : {}),
      ...(d.effort ? { reasoning_effort: d.effort } : {}),
    },
    note: d.note.trim(),
    labels: d.production ? ["production"] : [],
  };
}

const roleLabel = (r: PromptRole): string =>
  ({
    system: t("project.prompts.roleSystem", "System"),
    user: t("project.prompts.roleUser", "User"),
    assistant: t("project.prompts.roleAssistant", "Assistant"),
  })[r];

type Refusal = { message: string; param?: string | null | undefined } | null;

/** What the closed settings hold: the model, or how many of them are set. */
const settingsHint = (d: Draft): string => {
  const set = [d.effort, d.temperature, d.maxTokens].filter((x) => x.trim()).length;
  if (d.model.trim()) return d.model.trim();
  return set
    ? t("project.prompts.settingsSet", "{count, plural, one {# setting} other {# settings}}", { count: set })
    : t("project.prompts.settingsNone", "As the request says");
};

/** The fields of a new version; `at` is where the gateway names them in its errors. */
function VersionFields({ draft, set, error, at }: { draft: Draft; set: (d: Draft) => void; error: Refusal; at: string }) {
  const err = (param: string) => fieldError(error, `${at}${param}`);
  const [settings, setSettings] = useState(false);
  // What the gateway refused stays in sight.
  const refused = ["settings.model", "settings.reasoning_effort", "settings.temperature", "settings.max_output_tokens"].some((x) => err(x));
  const used = [...new Set(draft.messages.flatMap((m) => placeholders(m.content)))];
  const message = (i: number, m: Partial<Message>) => set({ ...draft, messages: draft.messages.map((x, j) => (j === i ? { ...x, ...m } : x)) });
  return (
    <div className="flex flex-col gap-16">
      <div className="flex flex-col gap-16">
        {draft.messages.map((m, i) => (
          <div key={i} className="flex flex-col gap-8">
            <div className="flex items-end gap-8">
              <Select
                className="w-160"
                label={t("project.prompts.messageRole", "Message {n}", { n: i + 1 })}
                options={(["system", "user", "assistant"] as const).map((r) => ({ value: r, label: roleLabel(r) }))}
                value={m.role}
                onValueChange={(v) => message(i, { role: v as PromptRole })}
                error={err(`messages[${i}].role`)}
              />
              <Button
                variant="ghost"
                icon={icons.delete}
                aria-label={t("project.prompts.removeMessage", "Remove message {n}", { n: i + 1 })}
                disabled={draft.messages.length === 1}
                {...(draft.messages.length === 1 ? { disabledReason: t("project.prompts.oneMessage", "A version needs one message") } : {})}
                onClick={() => set({ ...draft, messages: draft.messages.filter((_, j) => j !== i) })}
              />
            </div>
            <Textarea
              aria-label={t("project.prompts.messageText", "Text of message {n}", { n: i + 1 })}
              value={m.content}
              onChange={(e) => message(i, { content: e.target.value })}
              placeholder={t("project.prompts.messagePlaceholder", "Text; write variables as {{name}}")}
              error={err(`messages[${i}].content`)}
            />
          </div>
        ))}
        <div>
          <Button size="sm" leadingIcon={icons.add} onClick={() => set({ ...draft, messages: [...draft.messages, { role: "user", content: "" }] })}>
            {t("project.prompts.addMessage", "Add message")}
          </Button>
        </div>
        {err("messages") && <Text tone="danger">{err("messages")}</Text>}
      </div>
      {used.length > 0 && (
        <div className="flex flex-col gap-16">
          <Text variant="caption" tone="tertiary">
            {t("project.prompts.variables", "Variables")}
          </Text>
          {used.map((name, i) => (
            <Input
              key={name}
              label={`{{${name}}}`}
              placeholder={t("project.prompts.noDefault", "No default: every request gives a value")}
              value={draft.defaults[name] ?? ""}
              onChange={(e) => set({ ...draft, defaults: { ...draft.defaults, [name]: e.target.value } })}
              error={err(`variables[${i}].default`)}
            />
          ))}
        </div>
      )}
      <Collapsible
        className="sm:-mx-12"
        title={t("project.prompts.settings", "Model and settings")}
        hint={settingsHint(draft)}
        open={settings || refused}
        onOpenChange={(open) => setSettings(open || refused)}
      >
        <div className="grid grid-cols-1 gap-16 sm:grid-cols-2">
          <Input
            label={common.model()}
            placeholder={t("project.prompts.modelPlaceholder", "The request's model")}
            value={draft.model}
            onChange={(e) => set({ ...draft, model: e.target.value })}
            error={err("settings.model")}
            maxLength={200}
          />
          <Select
            label={t("project.prompts.effort", "Reasoning effort")}
            options={[{ value: "", label: t("project.prompts.effortDefault", "The model's default") }, ...EFFORTS.map((e) => ({ value: e, label: e }))]}
            value={draft.effort}
            onValueChange={(v) => set({ ...draft, effort: v })}
            error={err("settings.reasoning_effort")}
          />
          <Input
            label={t("project.prompts.temperature", "Temperature")}
            inputMode="decimal"
            value={draft.temperature}
            onChange={(e) => set({ ...draft, temperature: e.target.value })}
            error={err("settings.temperature")}
          />
          <Input
            label={t("project.prompts.maxTokens", "Maximum output tokens")}
            inputMode="numeric"
            value={draft.maxTokens}
            onChange={(e) => set({ ...draft, maxTokens: e.target.value })}
            error={err("settings.max_output_tokens")}
          />
        </div>
      </Collapsible>
      <Input
        label={t("project.prompts.note", "What changed")}
        optional
        value={draft.note}
        onChange={(e) => set({ ...draft, note: e.target.value })}
        error={err("note")}
        maxLength={300}
      />
      <Checkbox
        label={t("project.prompts.labelProduction", "Label it production")}
        description={t("project.prompts.labelProductionHint", "Requests that name no version get it from then on.")}
        checked={draft.production}
        onCheckedChange={(c) => set({ ...draft, production: c })}
      />
    </div>
  );
}

const blocked = (d: Draft): string | undefined =>
  d.messages.some((m) => !m.content.trim()) ? t("project.prompts.fillMessages", "Write every message, or remove the empty ones") : undefined;

export function NewPromptDialog({ org, project, open, onClose }: { org: string; project: string; open: boolean; onClose: (created?: string) => void }) {
  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const [draft, setDraft] = useState(fresh);
  const unsaved = useEdited([name, description, draft]);
  const create = useApiMutation({
    mutationFn: async () =>
      data(
        await api.POST("/platform/v1/orgs/{org}/projects/{project}/prompts", {
          params: { path: { org, project } },
          body: { name: name.trim(), description: description.trim(), version: versionBody(draft) },
        }),
      ),
    invalidates: [promptsKey(org, project)],
    onSuccess: (p: PromptView) => {
      toast(t("project.prompts.added", "Prompt {name} added", { name: p.name }));
      onClose(p.id);
    },
  });
  const reason = name.trim() ? blocked(draft) : t("project.prompts.giveName", "Give it a name");
  return (
    <Dialog
      open={open}
      onOpenChange={(o) => !o && onClose()}
      unsaved={unsaved}
      busy={create.isPending}
      size="lg"
      anchor="top"
      title={t("project.prompts.create", "Create prompt")}
      description={
        <CodeText text={t("project.prompts.addHint", "Apps name it in a header or in the Responses `prompt` field; its first version starts here.")} />
      }
      onSubmit={() => !reason && create.mutate()}
      footer={
        <>
          <Dialog.Close>
            <Button>{common.cancel()}</Button>
          </Dialog.Close>
          <Button
            variant="primary"
            disabled={!!reason}
            {...(reason ? { disabledReason: reason } : {})}
            loading={create.isPending}
            onClick={() => create.mutate()}
          >
            {t("project.prompts.create", "Create prompt")}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-16">
        <Input
          label={common.name()}
          description={t("project.prompts.nameRule", "Lowercase letters, digits and single hyphens, such as support-reply.")}
          value={name}
          onChange={(e) => setName(e.target.value)}
          error={fieldError(create.error, "name")}
          maxLength={64}
          autoFocus
          autoComplete="off"
        />
        <Input
          label={t("project.prompts.description", "Description")}
          optional
          value={description}
          onChange={(e) => setDescription(e.target.value)}
          error={fieldError(create.error, "description")}
          maxLength={300}
        />
        <VersionFields draft={draft} set={setDraft} error={create.error} at="version." />
      </div>
    </Dialog>
  );
}

export function NewVersionDialog({
  org,
  project,
  prompt,
  from,
  open,
  onClose,
}: {
  org: string;
  project: string;
  prompt: PromptView;
  from: PromptVersionView | undefined;
  open: boolean;
  onClose: (version?: number) => void;
}) {
  const [draft, setDraft] = useState(() => (from ? draftOf(from) : fresh()));
  const unsaved = useEdited(draft);
  const create = useApiMutation({
    mutationFn: async () =>
      data(
        await api.POST("/platform/v1/orgs/{org}/projects/{project}/prompts/{prompt}/versions", {
          params: { path: { org, project, prompt: prompt.id } },
          body: versionBody(draft),
        }),
      ),
    invalidates: [promptsKey(org, project)],
    onSuccess: (v) => {
      toast(t("project.prompts.versionAdded", "{version} added", { version: versionName(v.version) }));
      onClose(v.version);
    },
  });
  const reason = blocked(draft);
  return (
    <Dialog
      open={open}
      onOpenChange={(o) => !o && onClose()}
      unsaved={unsaved}
      busy={create.isPending}
      size="lg"
      anchor="top"
      title={t("project.prompts.addVersion", "Add version")}
      description={
        from
          ? tRich("project.prompts.newVersionFrom", "Starts from {version} of {name}; versions never change, so this adds the next one.", {
              version: versionName(from.version),
              name: <Named>{prompt.name}</Named>,
            })
          : tRich("project.prompts.newVersionHint", "A change to {name} is its next version; versions never change.", { name: <Named>{prompt.name}</Named> })
      }
      onSubmit={() => !reason && create.mutate()}
      footer={
        <>
          <Dialog.Close>
            <Button>{common.cancel()}</Button>
          </Dialog.Close>
          <Button
            variant="primary"
            disabled={!!reason}
            {...(reason ? { disabledReason: reason } : {})}
            loading={create.isPending}
            onClick={() => create.mutate()}
          >
            {t("project.prompts.addVersion", "Add version")}
          </Button>
        </>
      }
    >
      <VersionFields draft={draft} set={setDraft} error={create.error} at="" />
    </Dialog>
  );
}

export function LabelDialog({
  org,
  project,
  prompt,
  version,
  open,
  onClose,
}: {
  org: string;
  project: string;
  prompt: PromptView;
  version: number;
  open: boolean;
  onClose: () => void;
}) {
  const [label, setLabel] = useState("production");
  const unsaved = useEdited([label]);
  const move = useApiMutation({
    mutationFn: async () =>
      data(
        await api.PUT("/platform/v1/orgs/{org}/projects/{project}/prompts/{prompt}/labels/{label}", {
          params: { path: { org, project, prompt: prompt.id, label: label.trim() } },
          body: { version },
        }),
      ),
    invalidates: [promptsKey(org, project)],
    onSuccess: () => {
      toast(t("project.prompts.labelMoved", "{label} points to {version}", { label: label.trim(), version: versionName(version) }));
      onClose();
    },
  });
  const reason = label.trim() ? undefined : t("project.prompts.giveLabel", "Name the label");
  return (
    <Dialog
      open={open}
      unsaved={unsaved}
      onOpenChange={(o) => !o && onClose()}
      busy={move.isPending}
      size="sm"
      title={t("project.prompts.labelTitle", "Label {version}", { version: versionName(version) })}
      description={t("project.prompts.labelHint", "Requests that name the label get this version from then on; a label on another version moves here.")}
      onSubmit={() => !reason && move.mutate()}
      footer={
        <>
          <Dialog.Close>
            <Button>{common.cancel()}</Button>
          </Dialog.Close>
          <Button variant="primary" disabled={!!reason} {...(reason ? { disabledReason: reason } : {})} loading={move.isPending} onClick={() => move.mutate()}>
            {t("project.prompts.setLabel", "Set label")}
          </Button>
        </>
      }
    >
      <Input
        label={t("project.prompts.label", "Label")}
        description={t("project.prompts.labelRule", "Lowercase letters, digits and single hyphens, such as staging.")}
        value={label}
        onChange={(e) => setLabel(e.target.value)}
        error={fieldError(move.error, "label")}
        maxLength={36}
        autoFocus
        autoComplete="off"
      />
    </Dialog>
  );
}

export function ArchivePromptDialog({
  org,
  project,
  prompt,
  open,
  onClose,
}: {
  org: string;
  project: string;
  prompt: PromptView;
  open: boolean;
  onClose: () => void;
}) {
  const archive = useApiMutation({
    mutationFn: async () =>
      data(await api.DELETE("/platform/v1/orgs/{org}/projects/{project}/prompts/{prompt}", { params: { path: { org, project, prompt: prompt.id } } })),
    invalidates: [promptsKey(org, project)],
    onSuccess: () => {
      toast(t("project.prompts.archived", "Prompt {name} archived", { name: prompt.name }));
      onClose();
    },
  });
  return (
    <AlertDialog
      open={open}
      onOpenChange={(o) => !o && onClose()}
      tone="danger"
      title={t("project.prompts.archiveTitle", "Archive prompt?")}
      description={tRich("project.prompts.archiveHint", "Requests that name {name} are refused, and the name is free again. This can't be undone.", {
        name: <Named>{prompt.name}</Named>,
      })}
      confirmLabel={t("project.prompts.archive", "Archive prompt")}
      loading={archive.isPending}
      onConfirm={() => archive.mutate()}
    />
  );
}
