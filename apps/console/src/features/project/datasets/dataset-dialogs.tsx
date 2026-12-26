import { useRef, useState } from "react";
import { AlertDialog, Button, CodeBlock, Collapsible, Dialog, Input, Text, Textarea, icons } from "@logicplanes/kaeso-ui";
import { api, data } from "~/api/client";
import { fieldError } from "~/api/field-error";
import type { DatasetItemView, DatasetView } from "~/api/generated/types";
import { datasetsKey } from "~/api/queries/datasets";
import { useApiMutation } from "~/auth/mutation";
import { t } from "~/i18n";
import { useAskIf, useEdited } from "~/kaeso/unsaved";
import { common } from "~/i18n/common";
import { toast } from "~/shell/toast";
import { expectedText, uploadLine } from "./text";
import { tRich } from "~/i18n/rich";
import { Named } from "~/kaeso/named";

// JSON, the same in every language.
const VARIABLES_EXAMPLE = '{"company": "Acme"}';

type Refusal = { message: string; param?: string | null | undefined } | null;

/** Text that reads as JSON is kept as JSON, anything else as text. */
const expectedValue = (s: string): unknown => {
  const text = s.trim();
  if (!text) return null;
  try {
    const v: unknown = JSON.parse(text);
    return typeof v === "object" ? v : text;
  } catch {
    return text;
  }
};

/** Prompt variables written in a field as a JSON object; `null` when it isn't one. The gateway refuses a value that
 * isn't text and names the variable. */
const objectValue = (s: string): Record<string, string> | null => {
  if (!s.trim()) return {};
  try {
    const v: unknown = JSON.parse(s);
    return v && typeof v === "object" && !Array.isArray(v) ? (v as Record<string, string>) : null;
  } catch {
    return null;
  }
};

const notAnObject = () => t("project.datasets.notAnObject", "Write a JSON object, such as {example}", { example: VARIABLES_EXAMPLE });

export function NewDatasetDialog({ org, project, open, onClose }: { org: string; project: string; open: boolean; onClose: (created?: string) => void }) {
  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const unsaved = useEdited([name, description]);
  const create = useApiMutation({
    mutationFn: async () =>
      data(
        await api.POST("/platform/v1/orgs/{org}/projects/{project}/datasets", {
          params: { path: { org, project } },
          body: { name: name.trim(), description: description.trim() },
        }),
      ),
    invalidates: [datasetsKey(org, project)],
    onSuccess: (d: DatasetView) => {
      toast(t("project.datasets.added", "Dataset {name} added", { name: d.name }));
      onClose(d.id);
    },
  });
  const reason = name.trim() ? undefined : t("project.datasets.giveName", "Give it a name");
  return (
    <Dialog
      open={open}
      onOpenChange={(o) => !o && onClose()}
      unsaved={unsaved}
      busy={create.isPending}
      size="sm"
      title={t("project.datasets.create", "Create dataset")}
      description={t("project.datasets.addHint", "Add items by hand, from a JSON Lines file or from the request log.")}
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
            {t("project.datasets.create", "Create dataset")}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-16">
        <Input
          label={common.name()}
          value={name}
          onChange={(e) => setName(e.target.value)}
          error={fieldError(create.error, "name")}
          maxLength={100}
          autoFocus
          autoComplete="off"
        />
        <Input
          label={t("project.datasets.description", "Description")}
          optional
          value={description}
          onChange={(e) => setDescription(e.target.value)}
          error={fieldError(create.error, "description")}
          maxLength={300}
        />
      </div>
    </Dialog>
  );
}

export function EditDatasetDialog({
  org,
  project,
  dataset,
  open,
  onClose,
}: {
  org: string;
  project: string;
  dataset: DatasetView;
  open: boolean;
  onClose: () => void;
}) {
  const [name, setName] = useState(dataset.name);
  const [description, setDescription] = useState(dataset.description);
  const unsaved = useEdited([name, description]);
  const save = useApiMutation({
    mutationFn: async () =>
      data(
        await api.PATCH("/platform/v1/orgs/{org}/projects/{project}/datasets/{dataset}", {
          params: { path: { org, project, dataset: dataset.id } },
          body: { name: name.trim(), description: description.trim() },
        }),
      ),
    invalidates: [datasetsKey(org, project)],
    onSuccess: () => {
      toast(t("project.datasets.saved", "Dataset saved"));
      onClose();
    },
  });
  const reason = name.trim() ? undefined : t("project.datasets.giveName", "Give it a name");
  return (
    <Dialog
      open={open}
      onOpenChange={(o) => !o && onClose()}
      unsaved={unsaved}
      busy={save.isPending}
      size="sm"
      title={t("project.datasets.edit", "Edit dataset")}
      onSubmit={() => !reason && save.mutate()}
      footer={
        <>
          <Dialog.Close>
            <Button>{common.cancel()}</Button>
          </Dialog.Close>
          <Button variant="primary" disabled={!!reason} {...(reason ? { disabledReason: reason } : {})} loading={save.isPending} onClick={() => save.mutate()}>
            {common.save()}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-16">
        <Input label={common.name()} value={name} onChange={(e) => setName(e.target.value)} error={fieldError(save.error, "name")} maxLength={100} autoFocus />
        <Input
          label={t("project.datasets.description", "Description")}
          optional
          value={description}
          onChange={(e) => setDescription(e.target.value)}
          error={fieldError(save.error, "description")}
          maxLength={300}
        />
      </div>
    </Dialog>
  );
}

export function ArchiveDatasetDialog({
  org,
  project,
  dataset,
  open,
  onClose,
}: {
  org: string;
  project: string;
  dataset: DatasetView;
  open: boolean;
  onClose: () => void;
}) {
  const archive = useApiMutation({
    mutationFn: async () =>
      data(await api.DELETE("/platform/v1/orgs/{org}/projects/{project}/datasets/{dataset}", { params: { path: { org, project, dataset: dataset.id } } })),
    invalidates: [datasetsKey(org, project)],
    onSuccess: () => {
      toast(t("project.datasets.archived", "Dataset {name} archived", { name: dataset.name }));
      onClose();
    },
  });
  return (
    <AlertDialog
      open={open}
      onOpenChange={(o) => !o && onClose()}
      tone="danger"
      title={t("project.datasets.archiveTitle", "Archive dataset?")}
      description={tRich(
        "project.datasets.archiveHint",
        "{name}{count, plural, =0 {} one { and its # item} other { and its # items}} {count, plural, =0 {stays} other {stay}} readable for past evals. This can't be undone.",
        { name: <Named>{dataset.name}</Named>, count: dataset.item_count },
      )}
      confirmLabel={t("project.datasets.archive", "Archive dataset")}
      loading={archive.isPending}
      onConfirm={() => archive.mutate()}
    />
  );
}

export function AddItemDialog({
  org,
  project,
  dataset,
  open,
  onClose,
}: {
  org: string;
  project: string;
  dataset: DatasetView;
  open: boolean;
  onClose: () => void;
}) {
  const [system, setSystem] = useState("");
  const [message, setMessage] = useState("");
  const [expected, setExpected] = useState("");
  const [variables, setVariables] = useState("");
  const unsaved = useEdited([system, message, expected, variables]);
  const vars = objectValue(variables);
  const [more, setMore] = useState(false);
  const add = useApiMutation({
    mutationFn: async () =>
      data(
        await api.POST("/platform/v1/orgs/{org}/projects/{project}/datasets/{dataset}/items", {
          params: { path: { org, project, dataset: dataset.id } },
          body: {
            input: {
              messages: [...(system.trim() ? [{ role: "system", content: system.trim() }] : []), { role: "user", content: message.trim() }],
            },
            expected: expectedValue(expected),
            variables: vars,
          },
        }),
      ),
    invalidates: [datasetsKey(org, project)],
    onSuccess: () => {
      toast(t("project.datasets.itemAdded", "Item added"));
      onClose();
    },
  });
  const err = (param: string) => fieldError(add.error, param);
  // What is wrong stays in sight, also while it is being put right.
  const wrong = !vars || !!err("variables");
  const reason = !message.trim() ? t("project.datasets.writeMessage", "Write the message") : vars ? undefined : notAnObject();
  const inputError = add.error?.param?.startsWith("input") ? add.error.message : undefined;
  return (
    <Dialog
      open={open}
      onOpenChange={(o) => !o && onClose()}
      unsaved={unsaved}
      busy={add.isPending}
      size="lg"
      anchor="top"
      title={t("project.datasets.addItem", "Add item")}
      description={t("project.datasets.addItemHint", "A request with one message; upload JSON Lines for whole conversations, tools or images.")}
      onSubmit={() => !reason && add.mutate()}
      footer={
        <>
          <Dialog.Close>
            <Button>{common.cancel()}</Button>
          </Dialog.Close>
          <Button variant="primary" disabled={!!reason} {...(reason ? { disabledReason: reason } : {})} loading={add.isPending} onClick={() => add.mutate()}>
            {t("project.datasets.addItem", "Add item")}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-16">
        <Textarea label={t("project.datasets.message", "Message")} value={message} onChange={(e) => setMessage(e.target.value)} error={inputError} autoFocus />
        <Textarea
          label={t("project.datasets.expected", "Expected reply")}
          optional
          description={t("project.datasets.expectedHint", "What a good reply holds; text, or JSON for replies with structure.")}
          value={expected}
          onChange={(e) => setExpected(e.target.value)}
          error={err("expected")}
        />
        <Collapsible
          className="sm:-mx-12"
          title={t("project.datasets.more", "System message and variables")}
          hint={t("project.datasets.moreHint", "Optional")}
          open={more || wrong}
          onOpenChange={(open) => setMore(open || wrong)}
        >
          <div className="flex flex-col gap-16">
            <Textarea
              label={t("project.datasets.system", "System message")}
              placeholder={t("project.datasets.systemPlaceholder", "Left out when an eval fills in a prompt")}
              value={system}
              onChange={(e) => setSystem(e.target.value)}
            />
            <Textarea
              label={t("project.datasets.variables", "Prompt variables")}
              description={t("project.datasets.variablesHint", "Values for the variables of a library prompt an eval fills in.")}
              placeholder={VARIABLES_EXAMPLE}
              value={variables}
              onChange={(e) => setVariables(e.target.value)}
              error={err("variables") ?? (vars ? undefined : notAnObject())}
              spellCheck={false}
            />
          </div>
        </Collapsible>
      </div>
    </Dialog>
  );
}

export function ItemDialog({
  org,
  project,
  dataset,
  item,
  canManage,
  reason,
  open,
  onClose,
}: {
  org: string;
  project: string;
  dataset: DatasetView;
  item: DatasetItemView;
  canManage: boolean;
  reason: string | undefined;
  open: boolean;
  onClose: () => void;
}) {
  const [expected, setExpected] = useState(expectedText(item.expected));
  const [variables, setVariables] = useState(Object.keys(item.variables).length ? JSON.stringify(item.variables, null, 2) : "");
  const unsaved = useEdited([expected, variables]);
  const [removing, setRemoving] = useState(false);
  const vars = objectValue(variables);
  const path = { org, project, dataset: dataset.id, item: item.id };
  const save = useApiMutation({
    mutationFn: async () =>
      data(
        await api.PATCH("/platform/v1/orgs/{org}/projects/{project}/datasets/{dataset}/items/{item}", {
          params: { path },
          body: { expected: expectedValue(expected), variables: vars },
        }),
      ),
    invalidates: [datasetsKey(org, project)],
    onSuccess: () => {
      toast(t("project.datasets.itemSaved", "Item saved"));
      onClose();
    },
  });
  const remove = useApiMutation({
    mutationFn: async () => {
      await api.DELETE("/platform/v1/orgs/{org}/projects/{project}/datasets/{dataset}/items/{item}", { params: { path } });
    },
    invalidates: [datasetsKey(org, project)],
    onSuccess: () => {
      toast(t("project.datasets.itemRemoved", "Item removed"));
      onClose();
    },
  });
  const blocked = reason ?? (vars ? undefined : notAnObject());
  const metadata = Object.keys(item.metadata).length ? JSON.stringify(item.metadata, null, 2) : "";
  return (
    <>
      <Dialog
        open={open && !removing}
        onOpenChange={(o) => !o && onClose()}
        unsaved={unsaved}
        busy={save.isPending}
        size="lg"
        anchor="top"
        title={t("project.datasets.item", "Edit item")}
        onSubmit={() => !blocked && save.mutate()}
        footer={
          <>
            {canManage && (
              <Button className="mr-auto foot:basis-full" variant="danger-secondary" onClick={() => setRemoving(true)}>
                {t("project.datasets.removeItem", "Remove item")}
              </Button>
            )}
            <Dialog.Close>
              <Button>{common.cancel()}</Button>
            </Dialog.Close>
            <Button
              variant="primary"
              disabled={!!blocked}
              {...(blocked ? { disabledReason: blocked } : {})}
              loading={save.isPending}
              onClick={() => save.mutate()}
            >
              {common.save()}
            </Button>
          </>
        }
      >
        <div className="flex flex-col gap-16">
          <CodeBlock title={t("project.datasets.request", "Request")} lang="json" code={JSON.stringify(item.input, null, 2)} collapseAfter={12} />
          <Textarea
            label={t("project.datasets.expected", "Expected reply")}
            description={t("project.datasets.expectedHint", "What a good reply holds; text, or JSON for replies with structure.")}
            value={expected}
            onChange={(e) => setExpected(e.target.value)}
            error={fieldError(save.error, "expected")}
            readOnly={!canManage}
          />
          <Textarea
            label={t("project.datasets.variables", "Prompt variables")}
            placeholder={VARIABLES_EXAMPLE}
            value={variables}
            onChange={(e) => setVariables(e.target.value)}
            error={fieldError(save.error, "variables") ?? (vars ? undefined : notAnObject())}
            readOnly={!canManage}
            spellCheck={false}
          />
          {metadata && <CodeBlock title={t("project.datasets.metadata", "Metadata")} lang="json" code={metadata} />}
        </div>
      </Dialog>
      <AlertDialog
        open={open && removing}
        onOpenChange={(o) => !o && setRemoving(false)}
        tone="danger"
        title={t("project.datasets.removeItemTitle", "Remove this item?")}
        description={t("project.datasets.removeItemHint", "Evals that ran on it keep its reply and scores. This can't be undone.")}
        confirmLabel={t("project.datasets.removeItem", "Remove item")}
        loading={remove.isPending}
        onConfirm={() => remove.mutate()}
      />
    </>
  );
}

const UPLOAD_MAX = 32 * 1024 * 1024;

export function UploadDialog({
  org,
  project,
  dataset,
  open,
  onClose,
}: {
  org: string;
  project: string;
  dataset: DatasetView;
  open: boolean;
  onClose: () => void;
}) {
  const picker = useRef<HTMLInputElement>(null);
  const [file, setFile] = useState<{ name: string; text: string } | undefined>(undefined);
  const unsaved = useAskIf(!!file);
  const [tooLarge, setTooLarge] = useState(false);
  const upload = useApiMutation({
    mutationFn: async () =>
      data(
        await api.POST("/platform/v1/orgs/{org}/projects/{project}/datasets/{dataset}/items/upload", {
          params: { path: { org, project, dataset: dataset.id } },
          body: file?.text ?? "",
          bodySerializer: (b: string) => b,
          headers: { "content-type": "application/x-ndjson" },
        }),
      ),
    invalidates: [datasetsKey(org, project)],
    onSuccess: (r) => {
      toast(t("project.datasets.uploaded", "{count, plural, one {# item added} other {# items added}}", { count: r.added }));
      onClose();
    },
  });
  const error: Refusal = upload.error;
  const line = uploadLine(error?.param);
  const reason = file ? undefined : t("project.datasets.chooseFirst", "Choose a file first");
  return (
    <Dialog
      open={open}
      unsaved={unsaved}
      onOpenChange={(o) => !o && onClose()}
      busy={upload.isPending}
      size="sm"
      title={t("project.datasets.upload", "Upload items")}
      description={t("project.datasets.uploadHint", "JSON Lines, one item per line as the export writes it; one bad line adds none.")}
      onSubmit={() => !reason && upload.mutate()}
      footer={
        <>
          <Dialog.Close>
            <Button>{common.cancel()}</Button>
          </Dialog.Close>
          <Button
            variant="primary"
            disabled={!!reason}
            {...(reason ? { disabledReason: reason } : {})}
            loading={upload.isPending}
            onClick={() => upload.mutate()}
          >
            {t("project.datasets.uploadSubmit", "Upload")}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-16">
        <input
          ref={picker}
          type="file"
          accept=".jsonl,.ndjson,application/x-ndjson,application/jsonl"
          hidden
          onChange={(e) => {
            const chosen = e.target.files?.[0];
            e.target.value = "";
            if (!chosen) return;
            setTooLarge(chosen.size > UPLOAD_MAX);
            if (chosen.size > UPLOAD_MAX) return setFile(undefined);
            upload.reset();
            void chosen.text().then((text) => setFile({ name: chosen.name, text }));
          }}
        />
        <div className="flex flex-wrap items-center gap-12">
          <Button autoFocus leadingIcon={icons.upload} onClick={() => picker.current?.click()}>
            {t("project.datasets.chooseFile", "Choose file")}
          </Button>
          {file && <Text tone="secondary">{file.name}</Text>}
        </div>
        {tooLarge && <Text tone="danger">{t("errors.dataset.uploadTooLarge", "An upload holds at most 32 MiB; split the file.")}</Text>}
        {error && (
          <Text tone="danger">{line ? t("project.datasets.lineError", "Line {line}: {message}", { line, message: error.message }) : error.message}</Text>
        )}
      </div>
    </Dialog>
  );
}
