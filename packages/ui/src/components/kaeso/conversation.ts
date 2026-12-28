export type ContentBlock =
  | { type: "text"; text: string }
  | { type: "tool_call"; id?: string | undefined; name: string; arguments: unknown }
  | { type: "tool_result"; tool_call_id?: string | undefined; content: string | ContentBlock[]; is_error?: boolean | undefined }
  | { type: "reasoning"; text: string; redacted?: boolean | undefined }
  | { type: "image"; src?: string | undefined; alt?: string | undefined; media_type?: string | undefined }
  | { type: "document"; name?: string | undefined; media_type?: string | undefined }
  | { type: "audio"; media_type?: string | undefined; transcript?: string | undefined }
  | { type: "video"; src?: string | undefined; media_type?: string | undefined }
  | { type: "refusal"; text: string };

export interface ConversationMessage {
  role: "system" | "user" | "assistant" | "tool" | "developer";
  content: string | ContentBlock[];
}
