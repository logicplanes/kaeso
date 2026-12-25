import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { MODEL_MAKERS, modelMaker } from "./model-makers.js";
import { PROVIDER_MARKS } from "./provider-marks.js";
import { VENDOR_MARKS } from "./vendor-marks.js";

const repo = join(__dirname, "../../../../..");
interface CatalogueModel {
  id: string;
  family: string | null;
}
const catalogue = JSON.parse(readFileSync(join(repo, "crates/kaeso-core/data/kpmr.json"), "utf8")) as {
  providers: Record<string, { name: string; models: Record<string, CatalogueModel> }>;
};
const providers = Object.keys(catalogue.providers);
const models = Object.entries(catalogue.providers).flatMap(([provider, p]) => Object.values(p.models).map((m) => ({ provider, ...m })));
const servers = [...readFileSync(join(repo, "crates/kaeso-core/src/servers.rs"), "utf8").matchAll(/suggested_id: "([^"]+)"/g)].map((m) => m[1]!);

// The namespaces in the catalogue's model ids that show their host's mark, with the reason for each.
const UNMARKED_NAMESPACES: Record<string, string> = {
  aisingapore: "publishes its logo only as a raster too detailed to redraw",
  convaiinnovations: "publishes its logo only as a raster with small text",
  scaledown: "publishes its logo only as a raster of gradient halos",
  "aleph-alpha": "Kaeso has no mark for Aleph Alpha",
  antdigital: "Kaeso has no mark for Ant Digital Technologies",
  bosonai: "Kaeso has no mark for Boson AI",
  bria: "Kaeso has no mark for Bria",
  celeris: "Kaeso has no mark for Celeris",
  clarityai: "Kaeso has no mark for Clarity AI",
  inworld: "Kaeso has no mark for Inworld AI",
  juice: "Kaeso has no mark for Juice",
  "inworld-ai": "Kaeso has no mark for Inworld AI",
  krea: "Kaeso has no mark for Krea",
  langchain: "Kaeso has no mark for LangChain",
  leonardo: "Kaeso has no mark for Leonardo.Ai",
  levanto: "Kaeso has no mark for Levanto",
  lightricks: "Kaeso has no mark for Lightricks",
  modaic: "Kaeso has no mark for Modaic",
  "prime-intellect": "Kaeso has no mark for Prime Intellect",
  primeintellect: "Kaeso has no mark for Prime Intellect",
  pruna: "Kaeso has no mark for Pruna AI",
  prunaai: "Kaeso has no mark for Pruna AI",
  resembleai: "Kaeso has no mark for Resemble AI",
  rundiffusion: "Kaeso has no mark for RunDiffusion",
  sesame: "Kaeso has no mark for Sesame",
  sourceful: "Kaeso has no mark for Sourceful",
  speechify: "Kaeso has no mark for Speechify",
  subquadratic: "Kaeso has no mark for Subquadratic",
  veed: "Kaeso has no mark for VEED",
  "sentence-transformers": "an open-source library without a logo",
  hexgrad: "a developer's own account",
  jaredpalmer: "a developer's own account",
  shibing624: "a developer's own account",
  whereisai: "a developer's own account",
  alpindale: "a developer's own account",
  "anthracite-org": "a community group that fine-tunes other makers' models",
  gryphe: "a community group that fine-tunes other makers' models",
  mancer: "a community group that fine-tunes other makers' models",
  sao10k: "a community group that fine-tunes other makers' models",
  thedrummer: "a community group that fine-tunes other makers' models",
  undi95: "a community group that fine-tunes other makers' models",
  radixark: "an inference company whose model is post-trained from another maker's",
  tngtech: "a consultancy that merges other makers' models",
  "stable-audio-25": "a host's folder named for the model, not its maker",
  stealth: "a code name for an unannounced model",
  tbc: "a code name for an unannounced model",
};

// Providers and inference servers whose logo Kaeso doesn't show (NOTICE.md): their tiles show the provider icon.
const UNMARKED_PROVIDERS: Record<string, string> = {
  digitalocean: "DigitalOcean comes without a mark for now",
  hetzner: "Hetzner comes without a mark for now",
  sglang: "SGLang's logo is licensed CC BY-NC-ND 4.0, which allows no altered copies",
  "mlx-lm": "MLX LM has no logo of its own, and Apple's guidelines don't allow its logo for compatibility references",
};

interface HeldAsset {
  distribution: { status: string };
  restore?: { file: string; keys: string[] };
}
const registry = JSON.parse(readFileSync(join(repo, "packages/ui/brand-assets.json"), "utf8")) as { assets: HeldAsset[] };
// The marks the registry holds back until their owners' rights are cleared, by the module they were drawn in.
const heldBack = (file: string) =>
  registry.assets.filter((a) => a.distribution.status === "excluded" && a.restore?.file.endsWith(file)).flatMap((a) => a.restore!.keys);
const HELD_PROVIDER_MARKS = heldBack("provider-marks.ts");
const HELD_VENDOR_MARKS = heldBack("vendor-marks.ts");

// Namespaces that are part of how a host writes ids, not a maker.
const HOST_SEGMENTS = new Set(["cf", "accounts", "models", "routers", "fal-ai", "decision-models"]);

// The maker of each model family the catalogue names, where the family says it.
const FAMILY_MAKERS: readonly (readonly [RegExp, string])[] = [
  [/^(gpt|o|o-mini|o-pro|whisper)(-|$)/, "OpenAI"],
  [/^claude-/, "Anthropic"],
  [/^deepseek/, "DeepSeek"],
  [/^grok/, "SpaceX"],
  [/^(mistral-|magistral|ministral|devstral|pixtral|voxtral|codestral|leanstral)/, "Mistral"],
  [/^command-/, "Cohere"],
  [/^kimi/, "Moonshot"],
  [/^(qwen|qvq|wan$|gte$)/, "Alibaba"],
  [/^glm/, "Z.ai"],
  [/^minimax/, "MiniMax"],
  [/^(gemini|gemma|veo|lyria)/, "Google"],
  [/^nemotron/, "NVIDIA"],
  [/^step$/, "StepFun"],
  [/^(sonar|pplx-decider)/, "Perplexity"],
  [/^solar/, "Upstage"],
  [/^jina-/, "Jina AI"],
  [/^voyage/, "Voyage AI"],
  [/^(llama|muse)$/, "Meta"],
  [/^(nova|ergo$)/, "Amazon"],
  [/^(phi|mai|e5)$/, "Microsoft"],
  [/^granite$/, "IBM"],
  [/^palmyra$/, "Writer"],
  [/^ernie$/, "Baidu"],
  [/^bge$/, "BAAI"],
  [/^flux$/, "Black Forest Labs"],
  [/^(seed|seedream)$/, "ByteDance"],
  [/^kling$/, "Kling AI"],
  [/^(Hy|hunyuan)$/, "Tencent"],
  [/^mimo$/, "Xiaomi"],
  [/^longcat$/, "Meituan"],
  [/^liquid$/, "Liquid AI"],
  [/^hermes$/, "Nous Research"],
  [/^reka$/, "Reka"],
  [/^(fugu|sakana-namazu)$/, "Sakana AI"],
  [/^recraft$/, "Recraft"],
  [/^morph$/, "Morph"],
  [/^mercury$/, "Inception"],
  [/^laguna$/, "poolside"],
  [/^beam$/, "Reflection AI"],
  [/^inkling$/, "Thinking Machines"],
  [/^rnj$/, "Essential AI"],
  [/^baichuan$/, "Baichuan"],
  [/^canopylabs$/, "Canopy Labs"],
  [/^mxbai$/, "Mixedbread"],
  [/^nomic$/, "Nomic AI"],
];
// Models whose catalogue family names a maker that didn't make them: another company's model of the same name, and
// fine-tunes of another maker's model by a group whose namespace the id names.
const NOT_THE_FAMILY_MAKER = new Set([
  "deepgram/nova-2",
  "deepgram/nova-3",
  "openrouter/aion-labs/aion-rp-llama-3.1-8b",
  "openrouter/sao10k/l3-lunaris-8b",
  "openrouter/sao10k/l3.1-euryale-70b",
  "openrouter/tngtech/deepseek-r1t2-chimera",
  "venice/olafangensan-glm-4.7-flash-heretic",
  "venice/obliteratus-kimi-k3-1-pro",
]);
const familyMaker = (family: string | null) => (family ? FAMILY_MAKERS.find(([pattern]) => pattern.test(family))?.[1] : undefined);

const namespacesOf = (id: string) => {
  const segments = id
    .toLowerCase()
    .replace(/^accounts\/[^/]+\/models\//, "")
    .split("/")
    .slice(0, -1)
    .map((segment) => segment.replace(/^[~@]/, ""));
  return segments.filter((segment) => !HOST_SEGMENTS.has(segment) && !/^v\d/.test(segment));
};

// The id as far as one of its namespaces, with a placeholder name: `fal-ai/flux/dev` up to `flux` is `fal-ai/flux/x`.
const upTo = (id: string, space: string) => {
  const lower = id.toLowerCase();
  return `${lower.slice(0, lower.indexOf(space) + space.length)}/x`;
};

describe("model makers", () => {
  it.each([
    ["global.openai.gpt-6.2-astra", "OpenAI"],
    ["us.openai.gpt-6.2-sol", "OpenAI"],
    ["openai.gpt-6.2-astra", "OpenAI"],
    ["eu.anthropic.claude-sonnet-4-5-20250929-v1:0", "Anthropic"],
    ["apac.amazon.nova-lite-v1:0", "Amazon"],
    ["Amazon-FMR/Ergo", "Amazon"],
    ["ergo:cloud", "Amazon"],
    ["us-gov.anthropic.claude-sonnet-4-5", "Anthropic"],
    ["us.meta.llama4-maverick-17b-instruct-v1:0", "Meta"],
    ["us.writer.palmyra-x5-v1:0", "Writer"],
    ["moonshotai.kimi-k2.5", "Moonshot"],
    ["qwen.qwen3-coder-480b-a35b-v1:0", "Alibaba"],
    ["alibaba/wan-3.0/text-to-video", "Alibaba"],
    ["fal-ai/veo3.1", "Google"],
    ["fal-ai/flux/dev", "Black Forest Labs"],
    ["decision-models/baseten-mammoth-27b-latest", "Baseten"],
    ["kling/v4/text-to-video", "Kling AI"],
    ["bytedance/seedream/v5.5/edit", "ByteDance"],
    ["qwen3.5-397b-a17b", "Alibaba"],
    ["ernie-5.1", "Baidu"],
    ["bge-large-zh", "BAAI"],
    ["glm-5.3-flash", "Z.ai"],
    ["openai/gpt-oss-120b", "OpenAI"],
    ["@cf/qwen/qwen3-30b-a3b-fp8", "Alibaba"],
    ["@cf/meta/llama-3.1-8b-instruct", "Meta"],
    ["accounts/fireworks/models/kimi-k3", "Moonshot"],
    ["fw-glm-5.3", "Z.ai"],
    ["elorian-labs/glimpse-1.0", "Elorian"],
    ["~anthropic/claude-latest", "Anthropic"],
    ["openai-gpt-62-astra", "OpenAI"],
    ["zai-org-glm-5-2", "Z.ai"],
    ["phi-4-reasoning", "Microsoft"],
    ["o4-mini", "OpenAI"],
    ["MiniMax-M3", "MiniMax"],
    ["Meta-Llama-3.3-70B-Instruct", "Meta"],
    ["us.stability.sd3-5-large-v1:0", "Stability AI"],
    ["cartesia/sonic-3", "Cartesia"],
    ["mongodb/rerank-2.5", "Voyage AI"],
  ])("reads %s as a model by %s", (id, maker) => {
    expect(modelMaker(id)?.name).toBe(maker);
  });

  it.each([
    "aura-2",
    "nova-3",
    "universal-3-6-pro",
    "venice-uncensored-1-2",
    "constructor/x",
    "toString",
    "",
    // Someone else's model, whatever its name says.
    "EleutherAI/gpt-j-6b",
    "AI-Sweden-Models/gpt-sw3-20b",
    "thedrummer/glm-4.5-air-steam",
    "thedrummer/mistral-small-ft",
    "mattshumer/reflection-llama-3.1-70b",
  ])("names no maker for %j", (id) => {
    expect(modelMaker(id)).toBeUndefined();
  });

  it("draws every maker with a provider or vendor mark unless the registry holds it back, and keeps no vendor mark nobody uses", () => {
    const held = new Set([...HELD_PROVIDER_MARKS, ...HELD_VENDOR_MARKS]);
    for (const maker of Object.values(MODEL_MAKERS))
      expect(PROVIDER_MARKS[maker.mark] ?? VENDOR_MARKS[maker.mark] ?? (held.has(maker.mark) || undefined), maker.name).toBeDefined();
    for (const mark of held) expect(PROVIDER_MARKS[mark] ?? VENDOR_MARKS[mark], mark).toBeUndefined();
    const used = new Set([...Object.values(MODEL_MAKERS).map((maker) => maker.mark), ...servers]);
    expect(Object.keys(VENDOR_MARKS).filter((mark) => !used.has(mark))).toEqual([]);
    expect(Object.keys(VENDOR_MARKS).filter((mark) => PROVIDER_MARKS[mark])).toEqual([]);
  });

  it("has a mark for every provider in the shipped catalogue and every inference server a custom provider can run, unless the registry holds it back", () => {
    expect(providers.length).toBeGreaterThan(40);
    expect(servers.length).toBeGreaterThan(10);
    const known = new Set([...providers, ...servers]);
    expect([...providers, ...servers].filter((id) => !PROVIDER_MARKS[id] && !VENDOR_MARKS[id]).sort()).toEqual(
      [...Object.keys(UNMARKED_PROVIDERS), ...HELD_PROVIDER_MARKS.filter((id) => known.has(id))].sort(),
    );
    expect(Object.keys(UNMARKED_PROVIDERS).filter((id) => PROVIDER_MARKS[id])).toEqual([]);
  });

  it("knows the maker behind every namespace in the shipped catalogue's model ids, or why it has no mark", () => {
    const unknown = new Set<string>();
    for (const m of models)
      for (const space of namespacesOf(m.id))
        if (!modelMaker(upTo(m.id, space)) && !(space in UNMARKED_NAMESPACES) && !providers.includes(space)) unknown.add(space);
    expect([...unknown].sort()).toEqual([]);
    const seen = new Set(models.flatMap((m) => namespacesOf(m.id)));
    expect(Object.keys(UNMARKED_NAMESPACES).filter((space) => !seen.has(space))).toEqual([]);
  });

  it("names a maker for every model of the shipped catalogue whose family names one, and the same one", () => {
    const makerMark = (name: string | undefined) => Object.values(MODEL_MAKERS).find((maker) => maker.name === name)?.mark;
    // A provider's own model whose id names no maker shows the provider's mark, which is its maker's.
    const ownModel = (m: (typeof models)[number]) => !modelMaker(m.id) && makerMark(familyMaker(m.family)) === m.provider;
    const wrong = models
      .filter((m) => !NOT_THE_FAMILY_MAKER.has(`${m.provider}/${m.id}`) && !ownModel(m))
      .filter((m) => familyMaker(m.family) !== undefined && modelMaker(m.id)?.name !== familyMaker(m.family))
      .map((m) => `${m.provider}/${m.id} (${m.family}): ${modelMaker(m.id)?.name ?? "none"}, not ${familyMaker(m.family)}`);
    expect(wrong).toEqual([]);
  });
});
