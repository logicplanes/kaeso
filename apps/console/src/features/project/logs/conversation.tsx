import { Badge, Banner, JsonView, Link, MediaView, Separator, Text, type ConversationMessage } from "@logicplanes/kaeso-ui";
import type { ReactNode } from "react";
import { Files, KeptMedia, LeftOutMedia } from "./kept-media";
import { formatName } from "./left-out";
import type { LogBlock, LogMessage } from "./render";
import { t } from "~/i18n";
import { tRich } from "~/i18n/rich";
import { Markdown, safeHref } from "@logicplanes/kaeso-ui/markdown";
import {
  DecisionQuestions as DecisionQuestionList,
  DecisionResponse,
  Reasoning,
  type DecisionAnswer,
  type DecisionQuestion,
} from "@logicplanes/kaeso-ui/playground";

const roleLabel = (role: ConversationMessage["role"]): string =>
  ({
    system: t("logs.role.system", "System"),
    developer: t("logs.role.developer", "Developer"),
    user: t("logs.role.user", "User"),
    assistant: t("logs.role.assistant", "Assistant"),
    tool: t("logs.role.tool", "Tool"),
  })[role];

const isJson = (s: string) => {
  const text = s.trim();
  if (!/^[[{]/.test(text)) return false;
  try {
    JSON.parse(text);
    return true;
  } catch {
    return false;
  }
};

// Only bitmap formats a browser draws without running anything: an SVG is a document, so a logged one is never drawn.
const DATA_IMAGE = /^data:image\/(png|jpeg|gif|webp|avif);base64,/i;

function webHref(src: string): string | null {
  const href = safeHref(src);
  return href && /^https?:/.test(href) ? href : null;
}

function WebFile({ href, children }: { href: string; children: string }) {
  return (
    <Link href={href} external target="_blank" rel="noopener noreferrer nofollow" className="col-span-full mx-12 w-max max-w-full wrap-anywhere">
      {children}
    </Link>
  );
}

function ImageInput({ src, alt, mediaType }: { src: string | undefined; alt: string | undefined; mediaType: string | undefined }) {
  const href = src ? webHref(src) : null;
  if (href) return <WebFile href={href}>{t("logs.conversation.imageFrom", "Image from {host}", { host: new URL(href).host })}</WebFile>;
  return (
    <MediaView
      src={src && DATA_IMAGE.test(src) ? src : undefined}
      label={alt ?? t("logs.conversation.image", "Image")}
      detail={formatName(mediaType ?? "") || undefined}
    />
  );
}

function VideoInput({ src, mediaType }: { src: string | undefined; mediaType: string | undefined }) {
  const href = src ? webHref(src) : null;
  if (href) return <WebFile href={href}>{t("logs.conversation.videoFrom", "Video from {host}", { host: new URL(href).host })}</WebFile>;
  return <MediaView kind="video" label={t("logs.conversation.video", "Video")} detail={formatName(mediaType ?? "") || undefined} />;
}

const FILES = new Set<LogBlock["type"]>(["image", "document", "audio", "video", "left_out", "kept"]);

function Said({ transcript, children }: { transcript: string | undefined; children: ReactNode }) {
  if (!transcript) return children;
  return (
    <div className="col-span-full flex min-w-0 flex-col gap-8">
      {children}
      <Markdown text={transcript} className="mx-12" />
    </div>
  );
}

function Blocks({ blocks }: { blocks: LogBlock[] }) {
  // Files sent one after the other stand together, as they do in the message somebody wrote.
  const runs: { files: boolean; from: number; blocks: LogBlock[] }[] = [];
  blocks.forEach((b, from) => {
    const files = FILES.has(b.type);
    const last = runs.at(-1);
    if (files && last?.files) last.blocks.push(b);
    else runs.push({ files, from, blocks: [b] });
  });
  return (
    <div className="flex min-w-0 flex-col gap-12">
      {runs.map(({ files, from, blocks: run }) => {
        const drawn = run.map((b, i) => <Block key={from + i} block={b} index={from + i} />);
        return files ? <Files key={from}>{drawn}</Files> : drawn;
      })}
    </div>
  );
}

function Block({ block: b, index: i }: { block: LogBlock; index: number }) {
  switch (b.type) {
    case "text":
      return <Markdown text={b.text} className="mx-12" />;
    case "tool_call":
      return (
        <div className="flex flex-col gap-8">
          <Text variant="small" weight="medium" tone="secondary" className="flex min-w-0 flex-wrap items-baseline gap-x-8 mx-12">
            {/* One element: the space between the words is the sentence's own, not the row's gap. */}
            <span>
              {tRich("logs.conversation.called", "Called {tool}", {
                tool: (
                  <Text as="span" variant="small" mono>
                    {b.name}
                  </Text>
                ),
              })}
            </span>
            {b.id && (
              <Text as="span" variant="small" mono tone="secondary">
                {b.id}
              </Text>
            )}
          </Text>
          <JsonView value={b.arguments} defaultDepth={3} />
        </div>
      );
    case "tool_result":
      return (
        <div className="mx-12 flex gap-16">
          <Separator aria-hidden orientation="vertical" tone="default" />
          <div className="flex min-w-0 flex-1 flex-col gap-8">
            {/* Blocks keep their words 12 further in than a plain text does; the heading stands on the edge of what it heads. */}
            <Text
              variant="small"
              weight="medium"
              tone="secondary"
              className={`flex flex-wrap items-center gap-x-8 ${typeof b.content === "string" ? "" : "mx-12"}`}
            >
              {t("logs.conversation.result", "Result")}
              {b.tool_call_id && (
                <Text as="span" variant="small" mono tone="secondary">
                  {b.tool_call_id}
                </Text>
              )}
              {b.is_error && <Badge tone="danger">{t("logs.inspector.error", "Error")}</Badge>}
            </Text>
            {typeof b.content !== "string" ? (
              <Blocks blocks={b.content} />
            ) : isJson(b.content) ? (
              <Text as="pre" variant="small" mono className="whitespace-pre-wrap wrap-anywhere">
                {b.content}
              </Text>
            ) : (
              <Markdown text={b.content} />
            )}
          </div>
        </div>
      );
    case "reasoning":
      return (
        <Reasoning
          title={t("logs.conversation.reasoning", "Reasoning")}
          hint={
            b.redacted
              ? t("logs.conversation.redacted", "Redacted by the provider")
              : b.text
                ? undefined
                : t("logs.conversation.hidden", "Hidden by the display setting")
          }
          text={b.text}
        >
          {b.redacted ? (
            <Text variant="small" tone="secondary">
              {t("logs.conversation.redactedHint", "The provider redacted this reasoning; only its encrypted form was returned.")}
            </Text>
          ) : b.text ? undefined : (
            <Text variant="small" tone="secondary">
              {t("logs.conversation.hiddenHint", "The model reasoned, but the request did not ask to show its reasoning.")}
            </Text>
          )}
        </Reasoning>
      );
    case "image":
      return <ImageInput src={b.src} alt={b.alt} mediaType={b.media_type} />;
    case "document":
      return <MediaView kind="file" label={b.name ?? t("logs.conversation.document", "Document")} />;
    case "audio":
      return (
        <Said transcript={b.transcript}>
          <MediaView kind="audio" label={t("logs.conversation.audio", "Audio")} detail={formatName(b.media_type ?? "") || undefined} />
        </Said>
      );
    case "video":
      return <VideoInput src={b.src} mediaType={b.media_type} />;
    case "left_out":
      return (
        <Said transcript={b.transcript}>
          <LeftOutMedia media={b.media} name={b.name} />
        </Said>
      );
    case "kept":
      return (
        <Said transcript={b.transcript}>
          <KeptMedia media={b.media} name={b.name} index={i} />
        </Said>
      );
    case "refusal":
      return (
        <Banner tone="warning" title={t("logs.conversation.refused", "The model refused.")}>
          {b.text}
        </Banner>
      );
  }
}

export default function Conversation({ messages }: { messages: LogMessage[] }) {
  return (
    <div className="flex flex-col gap-24">
      {messages.map((m, i) => {
        const blocks = typeof m.content === "string" ? [{ type: "text" as const, text: m.content }] : m.content;
        return (
          <section key={i} aria-label={roleLabel(m.role)} className="flex flex-col gap-8">
            <Text as="span" variant="caption" tone={m.role === "assistant" ? "default" : "secondary"} className="mx-12">
              {roleLabel(m.role)}
            </Text>
            <Blocks blocks={blocks} />
          </section>
        );
      })}
    </div>
  );
}

/** A logged decision's answers, each with its probabilities and its question's instructions, in the order the app asked. */
export function DecisionAnswers({ questions, answers }: { questions: DecisionQuestion[]; answers: DecisionAnswer[] }) {
  return <DecisionResponse questions={questions} answers={answers} status="done" showInstructions aria-label={t("logs.decision.answers", "Answers")} />;
}

/** What a logged decision's questions are about, when the app sent it as text: as the log shows a message's text. */
export function DecisionState({ text }: { text: string }) {
  return <Markdown text={text} className="mx-12" />;
}

/** A logged decision's questions as the app sent them: instructions, and what yes and no, each option or each level means. */
export function DecisionQuestions({ questions }: { questions: DecisionQuestion[] }) {
  return <DecisionQuestionList questions={questions} aria-label={t("logs.decision.questions", "Questions")} />;
}
