import { useEffect, useRef, useState } from "react";
import { Button, icons } from "@logicplanes/kaeso-ui";
import { ResponseMetrics, ResponseView, Thread, UserMessage, type ResponseMetricsProps, type ResponseViewProps } from "@logicplanes/kaeso-ui/playground";
import { answers, prompts } from "~/fixtures/playground";
import { StateSection } from "~/lib/states";

const gpt = answers["gpt-6.2-sol"]![0]!;
const sonnet = answers["claude-sonnet-5-6"]![1]!;
const haiku = answers["claude-haiku-5-5"]![0]!;
const half = gpt.text.slice(0, 160);

export const meta = {
  title: "ResponseView",
  description: "What a model answers, while it arrives and after: what it thought, what it says, what that took, and what one can do with it next.",
  group: "Requests and routes",
  entry: "playground",
  import: "ResponseView, UserMessage, Thread",
  barrel: false,
  keyboard: [["Enter Space", "Opens and closes Thinking"]],
  a11y: [
    "Each response is an article named by aria-label (“GPT-6.2 Sol response” in a comparison) and is aria-busy while it streams, so its words aren't read out one by one.",
    "Thinking is a disclosure button; closed, its row shows the latest line of the summary, hidden from screen readers, which read the summary when opened.",
    "A failure is an alert in place of the response: “No response”, then the error.",
    "When a response finishes, stops or is cut off, a status message says so once, by name: “GPT-6.2 Sol response finished”.",
    "Retry gives way to the new response, which takes the focus: Tab goes on from there.",
  ],
  instead: [
    { when: "Text with headings, lists and code that no model is writing", use: "markdown" },
    { when: "What a tool was given or gave back", use: "json-view" },
    { when: "Writing the prompt itself", use: "composer" },
  ],
};
export const examples = [
  {
    id: "thread",
    title: "A question and its answer",
    description: "Retry asks again: the answer is thought about and written once more.",
    fn: "Conversation",
    minHeight: 560,
  },
  { id: "prompts", title: "Prompts with files, and long ones", fn: "Prompts" },
];
export const kinds = [
  { name: "Words alone", says: "where nobody asks what they cost", fn: "Alone" },
  { name: "With its numbers", says: "where models are compared", fn: "Measured" },
  { name: "With what it thought", says: "for a model that reasons before it answers; closed until somebody wants to know", fn: "Thought", wide: true },
  { name: "With a table or code", says: "which take the whole width, while words keep to a readable line", fn: "Mixed", wide: true },
];
export const conditions = [
  { name: "Thinking", fn: "Thinking" },
  { name: "Writing", fn: "Writing" },
  { name: "Stopped", fn: "Stopped" },
  { name: "Cut off by the model", fn: "CutOff" },
  { name: "Nothing in it", fn: "Nothing" },
  { name: "Failed", fn: "Failed", wide: true },
  { name: "Failed partway", fn: "Partway", wide: true },
];

export function Conversation() {
  const [answer, setAnswer] = useState<ResponseViewProps>({
    ...gpt,
    reasoningDuration: 3800,
    metrics: { timeToFirstToken: 1180, duration: 6120, inputTokens: 412, outputTokens: 268, reasoningTokens: 96, cost: "0.003195" },
  });
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useEffect(() => () => clearTimeout(timer.current), []);
  const ask = () => {
    const startedAt = Date.now();
    let thought = 0;
    let written = 0;
    let metrics: ResponseMetricsProps = { live: true, startedAt };
    let reasoningDuration: number | undefined;
    setAnswer({ status: "pending", metrics });
    const next = () => {
      metrics = { timeToFirstToken: Date.now() - startedAt, ...metrics };
      if (thought < gpt.reasoning!.length) thought += 8;
      else {
        reasoningDuration ??= Date.now() - startedAt;
        written += 6;
      }
      const done = written >= gpt.text.length;
      if (done)
        metrics = { ...metrics, live: false, duration: Date.now() - startedAt, inputTokens: 412, outputTokens: 268, reasoningTokens: 96, cost: "0.003195" };
      setAnswer({
        status: done ? "done" : "streaming",
        reasoning: gpt.reasoning!.slice(0, thought),
        text: gpt.text.slice(0, written),
        reasoningDuration,
        metrics,
      });
      if (!done) timer.current = setTimeout(next, 24);
    };
    timer.current = setTimeout(next, 700);
  };
  return (
    <Thread className="w-full max-w-640">
      <div className="flex flex-col gap-12">
        <UserMessage>{prompts[0]}</UserMessage>
        <ResponseView
          aria-label="GPT-6.2 Sol response"
          {...answer}
          onRetry={ask}
          actions={<Button size="sm" variant="quiet" icon={icons.requestLog} aria-label="View in request log" />}
        />
      </div>
    </Thread>
  );
}
export function Prompts() {
  return (
    <Thread className="w-full max-w-640">
      <UserMessage
        attachments={[
          { id: "receipt", name: "receipt-northwind.svg", type: "image/svg+xml", src: "/demos/receipt.svg" },
          { id: "invoice", name: "invoice-2026-10.pdf", type: "application/pdf" },
        ]}
        actions={
          <Button size="sm" variant="quiet" leadingIcon={icons.edit}>
            Edit
          </Button>
        }
      >
        What did we pay Northwind in October?
      </UserMessage>
      <UserMessage>{Array.from({ length: 3 }, () => prompts[0]).join(" ")}</UserMessage>
    </Thread>
  );
}
export function Alone() {
  return <ResponseView text="Order #4471 is on its way again and arrives on Thursday." className="w-full" />;
}
export function Measured() {
  return (
    <ResponseView
      text="Order #4471 is on its way again and arrives on Thursday."
      metrics={{ timeToFirstToken: 280, duration: 1460, inputTokens: 98, outputTokens: 41, cost: "0.000026" }}
      onRetry={() => undefined}
      className="w-full"
    />
  );
}
export function Thought() {
  return (
    <ResponseView
      text="It left our warehouse on time; the carrier held it up for three days."
      reasoning={gpt.reasoning}
      reasoningDuration={3800}
      defaultReasoningOpen
      className="w-full max-w-640"
    />
  );
}
export function Mixed() {
  return <ResponseView text={TABLE} className="w-full max-w-640" />;
}
export function Thinking() {
  return <ResponseView status="streaming" reasoning={gpt.reasoning!.slice(0, 220)} metrics={{ live: true, timeToFirstToken: 412 }} className="w-full" />;
}
export function Writing() {
  return <ResponseView status="streaming" text="Your order #4471 left our" metrics={{ live: true, timeToFirstToken: 412 }} className="w-full" />;
}
export function Stopped() {
  return <ResponseView status="stopped" text="Your order #4471 left our" onRetry={() => undefined} className="w-full" />;
}
export function CutOff() {
  return (
    <ResponseView status="incomplete" incompleteReason="max_output_tokens" text="Your order #4471 left our" onRetry={() => undefined} className="w-full" />
  );
}
export function Failed() {
  return <ResponseView status="error" error="Budget used up: the project's $5.00 per month." onRetry={() => undefined} className="w-full max-w-640" />;
}
export function Partway() {
  return (
    <ResponseView
      status="error"
      text="Your order #4471 left our"
      error="The stream ended before the model finished. Try again."
      onRetry={() => undefined}
      className="w-full max-w-640"
    />
  );
}
export function Nothing() {
  return <ResponseView text="" onRetry={() => undefined} className="w-full" />;
}

const TABLE =
  'Two did:\n\n| Model | Errors | Rate |\n|---|--:|--:|\n| gpt-6.2-sol | 41 | 0.9% |\n| claude-haiku-5-5 | 12 | 0.3% |\n\nMost were **429s** from the project\'s limit.\n\n```json\n{ "model": "gpt-6.2-sol", "errors": 41 }\n```';

function ThreadDemo() {
  return (
    <Thread className="w-full max-w-560">
      <div className="flex flex-col gap-12">
        <UserMessage>{prompts[1]}</UserMessage>
        <ResponseView
          aria-label="Claude Sonnet 5.6 response"
          text={sonnet.text}
          reasoning={sonnet.reasoning}
          reasoningDuration={2100}
          metrics={{ timeToFirstToken: 2920, duration: 4380, inputTokens: 412, outputTokens: 168, reasoningTokens: 64, cost: "0.003756" }}
        />
      </div>
      <div className="flex flex-col gap-12">
        <UserMessage
          actions={
            <Button size="sm" variant="quiet" leadingIcon={icons.edit}>
              Edit
            </Button>
          }
        >
          Shorter subject line, please.
        </UserMessage>
        <ResponseView aria-label="Claude Sonnet 5.6 response" status="streaming" text={'```json\n{\n  "subject": "Order #4471 is'} />
      </div>
    </Thread>
  );
}

export function States() {
  return (
    <div className="flex w-560 flex-col">
      <StateSection title="Pending: nothing until the first token">
        <ResponseView status="pending" footer={<ResponseMetrics live />} />
      </StateSection>
      <StateSection title="Thinking, closed: the latest line">
        <ResponseView status="streaming" reasoning={gpt.reasoning!.slice(0, 220)} />
      </StateSection>
      <StateSection title="Thinking, open">
        <ResponseView status="streaming" reasoning={gpt.reasoning!.slice(0, 220)} defaultReasoningOpen />
      </StateSection>
      <StateSection title="Writing">
        <ResponseView status="streaming" reasoning={gpt.reasoning} reasoningDuration={3800} text={half} />
      </StateSection>
      <StateSection title="Writing, reasoning open">
        <ResponseView status="streaming" reasoning={gpt.reasoning} reasoningDuration={3800} text={half} defaultReasoningOpen />
      </StateSection>
      <StateSection title="Done">
        <ResponseView text={gpt.text} reasoning={gpt.reasoning} reasoningDuration={3800} />
      </StateSection>
      <StateSection title="Done, no reasoning, with metrics">
        <ResponseView
          text={haiku.text}
          footer={<ResponseMetrics timeToFirstToken={280} duration={1460} inputTokens={98} outputTokens={41} cost="0.000026" />}
        />
      </StateSection>
      <StateSection title="A table and code">
        <ResponseView text={TABLE} />
      </StateSection>
      <StateSection title="Stopped">
        <ResponseView status="stopped" text={half} onRetry={() => undefined} />
      </StateSection>
      <StateSection title="Stopped before a response">
        <ResponseView status="stopped" onRetry={() => undefined} />
      </StateSection>
      <StateSection title="Cut off at the output limit">
        <ResponseView status="incomplete" incompleteReason="max_output_tokens" text={half} onRetry={() => undefined} />
      </StateSection>
      <StateSection title="Cut off by the content filter">
        <ResponseView status="incomplete" incompleteReason="content_filter" text={half} onRetry={() => undefined} />
      </StateSection>
      <StateSection title="Ended early, no reason given">
        <ResponseView status="incomplete" text={half} />
      </StateSection>
      <StateSection title="Failed">
        <ResponseView status="error" error="Budget used up: the project's $5.00 per month." onRetry={() => undefined} />
      </StateSection>
      <StateSection title="Failed partway">
        <ResponseView status="error" text={half} error="The stream ended before the model finished. Try again." onRetry={() => undefined} />
      </StateSection>
      <StateSection title="Failed, no Retry">
        <ResponseView status="error" error="The key `sk-kso-…wxyz` can't use GPT-6.2 Sol. Ask an owner to allow it." />
      </StateSection>
      <StateSection title="Empty">
        <ResponseView text="" />
      </StateSection>
      <StateSection title="A long prompt, clamped">
        <UserMessage>{Array.from({ length: 3 }, () => prompts[0]).join(" ")}</UserMessage>
      </StateSection>
      <StateSection title="A prompt with files">
        <UserMessage
          attachments={[
            { id: "receipt", name: "receipt-northwind.svg", type: "image/svg+xml", src: "/demos/receipt.svg" },
            { id: "invoice", name: "invoice-2026-10.pdf", type: "application/pdf" },
          ]}
        >
          What did we pay Northwind in October?
        </UserMessage>
      </StateSection>
      <StateSection title="Files alone">
        <UserMessage attachments={[{ id: "receipt", name: "receipt-northwind.svg", type: "image/svg+xml", src: "/demos/receipt.svg" }]}>{""}</UserMessage>
      </StateSection>
      <StateSection title="Streaming, with metrics">
        <ResponseView status="streaming" text={half} footer={<ResponseMetrics live timeToFirstToken={412} />} />
      </StateSection>
      <StateSection title="A thread">
        <ThreadDemo />
      </StateSection>
    </div>
  );
}
