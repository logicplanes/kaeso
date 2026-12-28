import { JsonView, type ContentBlock, type ConversationMessage } from "@logicplanes/kaeso-ui";
import { Markdown } from "@logicplanes/kaeso-ui/markdown";

export function LoggedMessage({ message }: { message: ConversationMessage }) {
  const blocks: ContentBlock[] = typeof message.content === "string" ? [{ type: "text", text: message.content }] : message.content;
  return blocks.map((block, i) => {
    if (block.type === "text") return <Markdown key={i} text={block.text} />;
    if (block.type === "tool_call") return <JsonView key={i} value={block.arguments} />;
    return null;
  });
}
