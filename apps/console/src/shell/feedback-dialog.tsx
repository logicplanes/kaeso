import { useState } from "react";
import { useMutation, useQuery } from "@tanstack/react-query";
import { useRouterState } from "@tanstack/react-router";
import { Banner, Button, Checkbox, CodeBlock, Collapsible, Dialog, DialogScope, Input, Link, Segmented, Skeleton, Text, Textarea } from "@logicplanes/kaeso-ui";
import { formatNumber } from "@logicplanes/kaeso-ui/format";
import { api, data } from "~/api/client";
import type { ApiError } from "~/api/errors";
import { fieldError } from "~/api/field-error";
import type { components } from "~/api/generated/schema";
import { browserInfo } from "~/format/browser";
import { locale, t, type Locale } from "~/i18n";
import { disabledUntil } from "./disabled-until";

type Feedback = components["schemas"]["Feedback"];
type FeedbackInfo = components["schemas"]["FeedbackInfo"];
type Kind = Feedback["kind"];

const feedbackInfoQuery = {
  queryKey: ["me", "feedback"] as const,
  queryFn: async () => data(await api.GET("/platform/v1/me/feedback")),
};

const PRIVACY: Record<Locale, string> = {
  en: "https://kaeso.app/datenschutz#feedback",
  de: "https://kaeso.app/de/datenschutz#feedback",
  "zh-CN": "https://kaeso.app/zh-CN/datenschutz#feedback",
};
const OUR_HOST = "update.kaeso.app";
const SEGMENT = /^(?:[a-z0-9][a-z0-9-]*|\$[A-Za-z]*)$/;

/** The route the person is on, as the router names it: `$org` where the org's id is, never an id, a name or the query. */
export function routePattern(fullPath: string | undefined): string {
  const segments = (fullPath ?? "/")
    .split("/")
    .filter(Boolean)
    .map((s) => (SEGMENT.test(s) ? s : "$"))
    .slice(0, 12);
  return `/${segments.join("/")}`;
}

export const codePoints = (text: string): number => [...text].length;

interface Form {
  kind: Kind;
  message: string;
  replyTo: string | null;
  details: boolean;
}

/** Exactly what the gateway forwards: the preview shows this object, and the console sends it. */
export function feedbackBody(
  form: Form,
  info: Pick<FeedbackInfo, "version" | "deploy">,
  page: string,
  client = browserInfo(navigator.userAgent, navigator.maxTouchPoints),
): Feedback {
  return {
    schema: 1,
    kind: form.kind,
    message: form.message,
    reply_to: form.replyTo,
    details: form.details ? { version: info.version, deploy: info.deploy, browser: client.browser, system: client.system, page } : null,
  };
}

// Closed by a slip or on purpose, the dialog keeps what was written until it is sent.
export default function FeedbackDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const [message, setMessage] = useState("");
  return (
    <DialogScope open={open}>
      <FeedbackForm open={open} onClose={onClose} message={message} setMessage={setMessage} />
    </DialogScope>
  );
}

function kinds(): { value: Kind; label: string; placeholder: string }[] {
  return [
    {
      value: "problem",
      label: t("shell.feedback.problem", "Problem"),
      placeholder: t("shell.feedback.problemHint", "What happened, and what did you expect?"),
    },
    { value: "idea", label: t("shell.feedback.idea", "Idea"), placeholder: t("shell.feedback.ideaHint", "What would you like Kaeso to do?") },
    { value: "other", label: t("shell.feedback.other", "Something else"), placeholder: t("shell.feedback.otherHint", "What's on your mind?") },
  ];
}

function unavailable(info: FeedbackInfo, host: string): string | null {
  if (info.state === "offline")
    return t("shell.feedback.offline", "This install couldn't reach {host} at its last check, so feedback can't be sent now. Try again later.", { host });
  if (info.state === "closed") return t("shell.feedback.closed", "{host} isn't taking feedback right now. Try again later.", { host });
  if (info.state === "off") return t("shell.feedback.off", "Sending feedback is turned off on this install.");
  return null;
}

function FeedbackForm({ open, onClose, message, setMessage }: { open: boolean; onClose: () => void; message: string; setMessage: (message: string) => void }) {
  const info = useQuery({ ...feedbackInfoQuery, refetchOnMount: "always", staleTime: 0 });
  const page = useRouterState({ select: (s) => routePattern(s.matches.at(-1)?.fullPath) });
  const [kind, setKind] = useState<Kind>("problem");
  const [reply, setReply] = useState(false);
  const [replyTo, setReplyTo] = useState<string | null>(null);
  const [details, setDetails] = useState(false);
  const send = useMutation<components["schemas"]["FeedbackSent"], ApiError, Feedback>({
    mutationFn: async (body) => data(await api.POST("/platform/v1/me/feedback", { body })),
    onSuccess: () => setMessage(""),
  });
  // A busy dialog ignores Escape, Cancel and the close button, so a send underway can't be closed away.
  const dismiss = (open: boolean) => !open && onClose();
  const title = send.isSuccess ? t("shell.feedback.thanks", "Thanks for your feedback") : t("shell.feedback", "Send feedback");

  if (info.isPending) {
    return (
      <Dialog open={open} onOpenChange={dismiss} size="md" title={title}>
        <Skeleton shape="fields" announce />
      </Dialog>
    );
  }
  if (info.isError) {
    return (
      <Dialog
        open={open}
        onOpenChange={dismiss}
        size="md"
        title={title}
        footer={
          <>
            <Dialog.Close>
              <Button>{t("common.close", "Close")}</Button>
            </Dialog.Close>
            <Button variant="primary" loading={info.isFetching} onClick={() => void info.refetch()}>
              {t("common.tryAgain", "Try again")}
            </Button>
          </>
        }
      >
        <Banner tone="danger">{info.error.message}</Banner>
      </Dialog>
    );
  }

  const i = info.data;
  const host = i.destination ?? OUR_HOST;
  const privacy = host === OUR_HOST ? PRIVACY[locale()] : null;
  const reason = unavailable(i, host);
  const address = replyTo ?? i.reply_to ?? "";
  const body = feedbackBody({ kind, message, replyTo: reply ? address.trim() : null, details }, i, page);
  const length = codePoints(message);
  const over = length - i.max_message;
  const why = reason
    ? reason
    : !message.trim()
      ? t("shell.feedback.writeFirst", "Write a message first")
      : over > 0
        ? t("shell.feedback.tooLongReason", "Shorten the message first")
        : reply && !address.trim()
          ? t("shell.feedback.addressFirst", "Enter the address Kaeso may answer at")
          : undefined;
  const submit = () => {
    if (!why) send.mutate(body);
  };
  const refusal = send.error;
  const fieldParams = ["message", "reply_to", "kind"];
  const general = refusal && !(refusal.param && fieldParams.includes(refusal.param)) ? refusal.message : null;
  const choices = kinds();
  const placeholder = choices.find((c) => c.value === kind)?.placeholder;
  const privacyLink = privacy ? (
    <Link href={privacy} external>
      {t("shell.feedback.privacy", "How Kaeso handles feedback")}
    </Link>
  ) : undefined;

  if (send.isSuccess) {
    return (
      <Dialog
        open={open}
        onOpenChange={dismiss}
        size="md"
        title={title}
        description={t("shell.feedback.thanksText", "Kaeso's maintainers read every message.")}
        footer={
          <Dialog.Close>
            <Button variant="primary" autoFocus>
              {t("common.close", "Close")}
            </Button>
          </Dialog.Close>
        }
      >
        <Banner tone="success">
          {body.reply_to
            ? t("shell.feedback.sentReply", "{host} took it as {id}. If there's a question, the answer goes to {email}.", {
                host: send.data.destination,
                id: send.data.id,
                email: body.reply_to,
              })
            : t("shell.feedback.sent", "{host} took it as {id}.", { host: send.data.destination, id: send.data.id })}
        </Banner>
      </Dialog>
    );
  }

  return (
    <Dialog
      open={open}
      onOpenChange={dismiss}
      busy={send.isPending}
      persistent
      size="md"
      title={title}
      description={t("shell.feedback.description", "Tell Kaeso's maintainers what went wrong or what you'd like; this install sends it to {host}.", { host })}
      onSubmit={submit}
      footerStart={privacyLink}
      footer={
        <>
          <Dialog.Close>
            <Button>{t("common.cancel", "Cancel")}</Button>
          </Dialog.Close>
          <Button variant="primary" loading={send.isPending} {...disabledUntil(why)} onClick={submit}>
            {t("shell.feedback.send", "Send feedback")}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-16">
        {reason && <Banner tone="warning">{reason}</Banner>}
        {general && <Banner tone="danger">{general}</Banner>}
        <Segmented
          aria-label={t("shell.feedback.kind", "Kind of feedback")}
          options={choices.map((c) => ({ value: c.value, label: c.label }))}
          value={kind}
          onValueChange={(v) => setKind(v as Kind)}
          disabled={send.isPending}
          fullWidth
        />
        <Textarea
          label={t("shell.feedback.message", "Message")}
          placeholder={placeholder}
          value={message}
          onChange={(e) => {
            setMessage(e.target.value);
            if (send.isError) send.reset();
          }}
          rows={5}
          maxRows={12}
          autoFocus
          disabled={send.isPending}
          description={
            over > 0 ? undefined : t("shell.feedback.count", "{count} of {max} characters", { count: formatNumber(length), max: formatNumber(i.max_message) })
          }
          error={
            over > 0
              ? t("shell.feedback.tooLong", "{count, plural, one {# character too many} other {# characters too many}}", { count: over })
              : fieldError(refusal, "message")
          }
        />
        <div className="flex flex-col gap-12">
          <Checkbox label={t("shell.feedback.reply", "Kaeso may answer me by email")} checked={reply} onCheckedChange={setReply} disabled={send.isPending} />
          {reply && (
            <Input
              type="email"
              autoComplete="email"
              label={t("shell.feedback.replyTo", "Answer at")}
              value={address}
              onChange={(e) => setReplyTo(e.target.value)}
              disabled={send.isPending}
              error={fieldError(refusal, "reply_to")}
              maxLength={254}
            />
          )}
          <Checkbox
            label={t("shell.feedback.details", "Attach technical details")}
            description={t("shell.feedback.detailsHint", "The version, how Kaeso runs, your browser and system, and this page without ids")}
            checked={details}
            onCheckedChange={setDetails}
            disabled={send.isPending}
          />
        </div>
        <Collapsible className="sm:-mx-12" title={t("shell.feedback.preview", "What's sent")}>
          <div className="flex flex-col gap-8">
            <Text variant="small" tone="secondary">
              {t("shell.feedback.previewHint", "Nothing else: no logs, keys, prompts or names.")}
            </Text>
            <CodeBlock lang="json" code={JSON.stringify(body, null, 2)} wrap collapseAfter={0} />
          </div>
        </Collapsible>
      </div>
    </Dialog>
  );
}
