import { Badge, Banner, JsonView, Link, Tag, Separator, Text, Thumbnail, type ConversationMessage } from "@logicplanes/kaeso-ui";
import { KeptMedia } from "./kept-media";
import { leftOutLabel } from "./left-out";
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

function ImageInput({ src, alt, mediaType }: { src: string | undefined; alt: string | undefined; mediaType: string | undefined }) {
  if (src && DATA_IMAGE.test(src)) return <Thumbnail src={src} alt={alt ?? t("logs.conversation.imageInput", "Image input")} />;
  const href = src ? webHref(src) : null;
  if (href)
    return (
      <Link href={href} external target="_blank" rel="noopener noreferrer nofollow" className="w-max max-w-full wrap-anywhere">
        {t("logs.conversation.imageFrom", "Image from {host}", { host: new URL(href).host })}
      </Link>
    );
  return (
    <Tag size="sm" className="w-max">
      {mediaType ? t("logs.conversation.imageType", "Image {type}", { type: mediaType }) : t("logs.conversation.image", "Image")}
    </Tag>
  );
}

function VideoInput({ src, mediaType }: { src: string | undefined; mediaType: string | undefined }) {
  const href = src ? webHref(src) : null;
  if (href)
    return (
      <Link href={href} external target="_blank" rel="noopener noreferrer nofollow" className="w-max max-w-full wrap-anywhere">
        {t("logs.conversation.videoFrom", "Video from {host}", { host: new URL(href).host })}
      </Link>
    );
  return (
    <Tag size="sm" className="w-max">
      {mediaType ? t("logs.conversation.videoType", "Video {type}", { type: mediaType }) : t("logs.conversation.video", "Video")}
    </Tag>
  );
}

function Blocks({ blocks }: { blocks: LogBlock[] }) {
  return (
    <div className="flex min-w-0 flex-col gap-12">
      {blocks.map((b, i) => {
        switch (b.type) {
          case "text":
            return <Markdown key={i} text={b.text} className="mx-12" />;
          case "tool_call":
            return (
              <div key={i} className="flex flex-col gap-8">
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
              <div key={i} className="flex gap-16">
                <Separator orientation="vertical" />
                <div className="flex min-w-0 flex-1 flex-col gap-8">
                  <Text variant="small" weight="medium" tone="secondary" className="flex flex-wrap items-center gap-x-8">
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
                key={i}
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
            return <ImageInput key={i} src={b.src} alt={b.alt} mediaType={b.media_type} />;
          case "document":
            return (
              <Tag key={i} size="sm" className="w-max">
                {b.name ?? t("logs.conversation.document", "Document")}
              </Tag>
            );
          case "audio":
            return (
              <div key={i} className="flex flex-col gap-8">
                <Tag size="sm" className="w-max">
                  {b.media_type ? t("logs.conversation.audioType", "Audio {type}", { type: b.media_type }) : t("logs.conversation.audio", "Audio")}
                </Tag>
                {b.transcript && <Markdown text={b.transcript} className="mx-12" />}
              </div>
            );
          case "video":
            return <VideoInput key={i} src={b.src} mediaType={b.media_type} />;
          case "left_out":
            return (
              <div key={i} className="flex flex-col gap-8">
                <Text variant="small" tone="secondary" className="mx-12">
                  {leftOutLabel(b.media, b.name)}
                </Text>
                {b.transcript && <Markdown text={b.transcript} className="mx-12" />}
              </div>
            );
          case "kept":
            return (
              <div key={i} className="flex flex-col gap-8">
                <KeptMedia media={b.media} name={b.name} index={i} />
                {b.transcript && <Markdown text={b.transcript} className="mx-12" />}
              </div>
            );
          case "refusal":
            return (
              <Banner key={i} tone="warning" title={t("logs.conversation.refused", "The model refused.")}>
                {b.text}
              </Banner>
            );
        }
      })}
    </div>
  );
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
