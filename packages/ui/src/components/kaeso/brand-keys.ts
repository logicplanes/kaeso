// Written by `node scripts/brand-assets.mjs --write` from brand-assets.json; change the registry, not this file.
import type { BrandKind } from "./brand-mark.js";

/** The keys that have a mark, between spaces, so a tile knows whether to wait for one without loading the table. */
export const BRAND_KEYS: Readonly<Record<BrandKind, string>> = {
  provider:
    " alibaba anthropic assemblyai azure baseten cartesia cerebras cloudflare-ai-gateway cohere deepgram deepinfra deepseek digitalocean docker-model-runner elevenlabs fal fireworks-ai gemini-agent-platform google groq hetzner huggingface ionos jan jina koboldcpp llama-cpp lm-studio lmdeploy localai minimax mistral moonshotai nebius nim nvidia ollama ollama-cloud openai openrouter orcarouter ovhcloud perplexity qianfan replicate sambanova scaleway siliconflow standardcompute stepfun-ai tencent-tokenhub tgi togetherai typesafe upstage venice vercel vllm volcengine voyage xai xinference zai ",
  maker:
    " aionlabs alibaba anthropic apodex assemblyai baai baichuan baseten bfl bytedance callstack canopylabs cartesia cohere daily-co deepgram deepseek dotsstudio elevenlabs elorian essentialai fireworks-ai fishaudio google heygen humansand ibm ideogram inception inclusionai inference-net interfaze jina kling lightonai liquid meituan meta microsoft mindai minimax mistral mixedbread moondream moonshotai morph motif-technologies nace-ai nex-agi nomic nousresearch nvidia openai openrouter orcarouter paperinstruments parallel particle perceptron perplexity pixverse poolside prism-ml qianfan quiverai recraft recursive reflection reka relace respan ricursiveai runway sdaia stability stepfun-ai swiss-ai tencent togetherai topaz typesafe unbiased upstage vidu voyage writer xai xiaomi xingchen-agi zai ",
  client: " chatgpt claude cursor github-copilot ",
  source: " antigravity claude_code codex gemini_cli grok opentelemetry ",
};

/** The tile an owner asks for on a page of its own, which stands before its mark has loaded. */
export const BRAND_ROOMS: Readonly<Record<string, { width: number; height: number }>> = {
  "provider docker-model-runner": { width: 82, height: 66 },
};
