// Written by `node scripts/brand-assets.mjs --write` from brand-assets.json; change the registry, not this file.
import type { BrandKind } from "./brand-mark.js";

/** The keys that have a mark, between spaces, so a tile knows whether to wait for one without loading the table. */
export const BRAND_KEYS: Readonly<Record<BrandKind, string>> = {
  provider:
    " assemblyai azure baseten cartesia cerebras cloudflare-ai-gateway deepgram deepinfra deepseek docker-model-runner fal fireworks-ai groq jan jina koboldcpp llama-cpp lm-studio lmdeploy localai moonshotai nebius ollama ollama-cloud openrouter ovhcloud qianfan replicate scaleway siliconflow standardcompute stepfun-ai typesafe upstage venice vercel vllm xinference ",
  maker:
    " aionlabs apodex assemblyai baai baichuan baseten bfl bytedance callstack canopylabs cartesia daily-co deepgram deepseek dotsstudio elorian essentialai fireworks-ai fishaudio heygen humansand ibm ideogram inception inclusionai inference-net interfaze jina kling lightonai liquid meituan meta microsoft mindai mixedbread moondream moonshotai morph motif-technologies nace-ai nex-agi nomic nousresearch openrouter paperinstruments parallel particle perceptron pixverse poolside prism-ml qianfan quiverai recraft recursive reflection reka relace respan ricursiveai runway sdaia stability stepfun-ai swiss-ai topaz typesafe unbiased upstage vidu writer xiaomi xingchen-agi ",
  client: " github-copilot ",
  source: " opentelemetry ",
};

/** The tile an owner asks for on a page of its own, which stands before its mark has loaded. */
export const BRAND_ROOMS: Readonly<Record<string, { width: number; height: number }>> = {
  "provider docker-model-runner": { width: 82, height: 66 },
};
