import { t } from "~/i18n";

// A route names two formats side by side, so each has its short name.
const SHORT_DIALECTS: Record<string, string> = {
  anthropic_messages: "Messages",
  openai_chat: "Chat",
  openai_responses: "Responses",
  openai_embeddings: "Embeddings",
  gemini: "Gemini",
  gemini_embeddings: "Gemini Embeddings",
  openai_images: "Images",
  openai_speech: "Speech",
  openai_transcriptions: "Transcriptions",
  openai_videos: "Videos",
  elevenlabs: "ElevenLabs",
  minimax_images: "MiniMax Images",
  minimax_speech: "MiniMax Speech",
  minimax_videos: "MiniMax Videos",
  xai_videos: "SpaceX Videos",
  zai_videos: "Z.ai Videos",
  openrouter_videos: "OpenRouter Videos",
  veo: "Veo",
  gemini_interactions: "Gemini Interactions",
  dashscope: "DashScope",
  deepgram: "Deepgram",
  openai_decisions: "Decisions",
  system_one: "System One",
  gemini_decisions: "Gemini Decisions",
  cohere_rerank: "Rerank",
  voyage_rerank: "Voyage Rerank",
  jina_rerank: "Jina Rerank",
  fal: "fal",
  replicate: "Replicate",
  cartesia: "Cartesia",
  assemblyai: "AssemblyAI",
};
const shortDialectLabel = (d: string) => SHORT_DIALECTS[d] ?? d;

/** A route as usage names it, `ingress:egress:provider`: the app's format and the one it was sent on in, and who answered. */
export function routeOf(id: string): { label: string; provider?: string } {
  const [ingress = "", egress = "", provider = ""] = id.split(":");
  if (!ingress) return { label: t("project.overview.routeNotRecorded", "Route not recorded") };
  const label = egress ? `${shortDialectLabel(ingress)} → ${shortDialectLabel(egress)}` : shortDialectLabel(ingress);
  return provider ? { label, provider } : { label };
}
