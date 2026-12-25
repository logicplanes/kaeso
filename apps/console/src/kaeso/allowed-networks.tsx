import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import type { QueryKey } from "@tanstack/react-query";
import { AlertDialog, Button, Section, SettingsRow, Text, Textarea } from "@logicplanes/kaeso-ui";
import { fieldError } from "~/api/field-error";
import { callerAddressQuery } from "~/api/queries/me";
import { useApiMutation } from "~/auth/mutation";
import { t } from "~/i18n";
import { SHEET_PARAMS, useUnsaved } from "./unsaved";
import { CodeText } from "./code-text";
import { toast } from "~/shell/toast";
import { MAX_NETWORKS, excludes, networkLines, parseNetwork } from "./networks";

/** The networks keys work from: a section of a sheet, or a row of a settings page's group. */
export function AllowedNetworks({
  as,
  networks,
  description,
  note,
  empty,
  hint,
  canEdit,
  disabledReason,
  save: run,
  invalidates,
  warnsOwnAddress = false,
}: {
  as: "section" | "row";
  networks: readonly string[];
  description?: string;
  /** What the list applies to, over a row's networks. */
  note?: string;
  empty: string;
  hint: string;
  canEdit: boolean;
  disabledReason?: string | undefined;
  save: (networks: string[]) => Promise<unknown>;
  invalidates: QueryKey[];
  warnsOwnAddress?: boolean;
}) {
  const [draft, setDraft] = useState<string | null>(null);
  const [confirming, setConfirming] = useState(false);
  const address = useQuery({ ...callerAddressQuery, enabled: warnsOwnAddress && draft !== null });
  const own = address.data?.address ?? null;
  const save = useApiMutation({
    mutationFn: (next: string[]) => run(next),
    invalidates,
    onSuccess: () => {
      setDraft(null);
      setConfirming(false);
      toast.success(t("kaeso.networks.saved", "Allowed networks saved"));
    },
    onError: () => setConfirming(false),
  });
  const entries = networkLines(draft ?? "");
  const unsaved = useUnsaved(draft !== null && entries.join("\n") !== networks.join("\n"), SHEET_PARAMS);
  const wrong = entries.find((entry) => !parseNetwork(entry));
  const problem = wrong
    ? t("kaeso.networks.invalid", "`{entry}` is not a network; write one such as `203.0.113.0/24`.", { entry: wrong })
    : entries.length > MAX_NETWORKS
      ? t("kaeso.networks.tooMany", "A list takes at most {max} networks.", { max: MAX_NETWORKS })
      : undefined;
  const refusal = problem ?? fieldError(save.error, "allowed_networks");
  // Save is disabled while the draft has a problem, so a draft reaching here is a valid list.
  const submit = () => {
    if (warnsOwnAddress && own && excludes(entries, own)) setConfirming(true);
    else save.mutate(entries);
  };
  const title = t("kaeso.networks.title", "Allowed networks");
  const edit = (canEdit || disabledReason) && draft === null && (
    <Button
      size="sm"
      variant={as === "row" ? "secondary" : "ghost"}
      aria-label={t("kaeso.networks.edit", "Edit allowed networks")}
      {...(canEdit ? {} : { disabled: true, disabledReason })}
      onClick={() => setDraft(networks.join("\n"))}
    >
      {t("common.edit", "Edit")}
    </Button>
  );
  const list = (
    <ul className={as === "row" ? "flex flex-wrap gap-x-12" : "flex flex-col gap-4"}>
      {networks.map((network) => (
        <li key={network}>
          <Text mono {...(as === "row" ? { variant: "small", tone: "secondary" } : {})}>
            {network}
          </Text>
        </li>
      ))}
    </ul>
  );
  const form = draft !== null && (
    <div className="flex flex-col gap-12">
      <Textarea
        {...(as === "row" ? { "aria-label": t("kaeso.networks.field", "Networks") } : { label: t("kaeso.networks.field", "Networks") })}
        description={hint}
        mono
        rows={4}
        autoFocus
        placeholder="203.0.113.0/24"
        value={draft}
        error={refusal ? <CodeText text={refusal} /> : undefined}
        onChange={(e) => setDraft(e.target.value)}
      />
      <div className="flex gap-8">
        <Button size="sm" variant="primary" disabled={!!problem} loading={save.isPending && !confirming} onClick={submit}>
          {t("common.save", "Save")}
        </Button>
        <Button size="sm" onClick={() => setDraft(null)}>
          {t("common.cancel", "Cancel")}
        </Button>
      </div>
    </div>
  );
  const dialogs = (
    <>
      {unsaved.confirm}
      <AlertDialog
        open={confirming}
        onOpenChange={setConfirming}
        tone="danger"
        title={t("kaeso.networks.excludesYouTitle", "Save a list without your address?")}
        description={t("kaeso.networks.excludesYou", "Your address {address} isn't in this list, so API keys you use from here stop working.", {
          address: own ?? "",
        })}
        confirmLabel={t("kaeso.networks.saveAnyway", "Save anyway")}
        loading={save.isPending}
        onConfirm={() => save.mutateAsync(entries)}
      />
    </>
  );
  if (as === "row")
    return (
      <>
        <SettingsRow
          title={title}
          description={
            draft === null ? (
              networks.length === 0 ? (
                empty
              ) : (
                <>
                  {note}
                  {list}
                </>
              )
            ) : undefined
          }
          control={edit || undefined}
        >
          {form || undefined}
        </SettingsRow>
        {dialogs}
      </>
    );
  return (
    <Section title={title} spacing="none" {...(description ? { description } : {})} actions={edit || undefined}>
      {form || (networks.length === 0 ? <Text tone="secondary">{empty}</Text> : list)}
      {dialogs}
    </Section>
  );
}
