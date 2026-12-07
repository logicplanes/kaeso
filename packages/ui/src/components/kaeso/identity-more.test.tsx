import { afterEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { KeyDisplay, ModelLabel, ProviderBadge, StatusCode, KAESO_IDENTITY_VARIANTS, providerName } from "./identity.js";
import { providerMark } from "@logicplanes/kaeso-tokens";
import { PROVIDER_MARKS, type ProviderMark, type ProviderMarkPart } from "./provider-marks.js";
import { VENDOR_MARKS } from "./vendor-marks.js";
import { SOURCE_MARK_LOOKS } from "./source-badge.js";
import { CLIENT_MARK_COLORS } from "./client-button.js";
import { Slider } from "../slider/slider.js";
import { icons } from "../../icons/vocabulary.js";
import { LocaleProvider, loadUiMessages } from "../../i18n/index.js";
import { TooltipProvider } from "../tooltip/tooltip-provider.js";
import { hoverWithMouse } from "../../../test/hover.js";
import { lazyModulesSettled } from "../../utils/lazy-module.js";
import { ProviderMarksProvider } from "../../utils/provider-marks.js";

afterEach(() => vi.useRealTimers());

describe("identity parts", () => {
  it("draws provider marks, names from the caller, and the provider icon for a provider without a mark, never a letter", () => {
    render(
      <>
        <ProviderBadge provider="openai" name="OpenAI" withName />
        <ProviderBadge provider="custom:acme" name="Zenith Labs" size="xl" />
        <ProviderBadge provider="sglang" name="SGLang" />
        <ProviderBadge provider="mlx-lm" name="MLX LM" />
      </>,
    );
    expect(screen.getByText("OpenAI")).toBeInTheDocument();
    const other = screen.getByRole("img", { name: "Zenith Labs" });
    expect(other).toHaveTextContent(/^$/);
    expect(other.querySelector("svg")).toHaveClass("size-24");
    // SGLang's logo licence allows no altered copies and MLX LM has no logo of its own (NOTICE.md), so they show the provider
    // icon like a custom provider.
    for (const name of ["SGLang", "MLX LM"]) {
      const badge = screen.getByRole("img", { name });
      expect(badge).toHaveTextContent(/^$/);
      expect(badge).toHaveClass("text-fg-secondary");
      expect(badge.querySelector("svg")).not.toBeNull();
    }
  });

  it("shows the mark of a model's maker in a row about the model, and names the maker and the provider", async () => {
    render(
      <>
        <ProviderBadge provider="amazon-bedrock" name="Amazon Bedrock" model="global.openai.gpt-6.2-astra" />
        <ProviderBadge provider="amazon-bedrock" name="Amazon Bedrock" model="us.meta.llama4-maverick-17b-instruct-v1:0" />
        <ProviderBadge provider="openai" name="OpenAI" model="gpt-6.2-astra" />
        <ProviderBadge provider="openrouter" name="OpenRouter" model="thedrummer/cydonia-24b-v4.1" />
        <ModelLabel provider="openrouter" providerName="OpenRouter" model="anthropic/claude-opus-5" name="Claude Opus 5" />
      </>,
    );
    const gpt = screen.getByRole("img", { name: "OpenAI model on Amazon Bedrock" });
    expect(gpt.querySelector("path")).toHaveAttribute("d", PROVIDER_MARKS.openai!.d);
    expect(screen.getByRole("img", { name: "OpenAI" }).querySelector("path")).toHaveAttribute("d", PROVIDER_MARKS.openai!.d);
    expect(screen.getByRole("img", { name: "OpenRouter" }).querySelector("path")).toHaveAttribute("d", PROVIDER_MARKS.openrouter!.d);
    expect(screen.getByRole("img", { name: "Anthropic model on OpenRouter" }).querySelector("path")).toHaveAttribute("d", PROVIDER_MARKS.anthropic!.d);
    const llama = screen.getByRole("img", { name: "Meta model on Amazon Bedrock" });
    expect(llama).toHaveTextContent(/^$/);
    await act(() => lazyModulesSettled());
    expect(llama.querySelector("path")).toHaveAttribute("d", VENDOR_MARKS.meta!.d);
  });

  it("shows Amazon Bedrock's mark for Amazon's models and Baidu Qianfan's for Baidu's, on their own platforms and elsewhere", () => {
    render(
      <>
        <ProviderBadge provider="amazon-bedrock" name="Amazon Bedrock" model="us.amazon.nova-pro-v1:0" />
        <ProviderBadge provider="openrouter" name="OpenRouter" model="amazon/nova-2-lite-v1" />
        <ProviderBadge provider="qianfan" name="Baidu Qianfan" model="ernie-5.1" />
        <ProviderBadge provider="novita-ai" name="Novita AI" model="baidu/ernie-4.5-300b-a47b-paddle" />
      </>,
    );
    for (const [name, mark] of [
      ["Amazon Bedrock", "amazon-bedrock"],
      ["Amazon model on OpenRouter", "amazon-bedrock"],
      ["Baidu Qianfan", "qianfan"],
      ["Baidu model on Novita AI", "qianfan"],
    ] as const) {
      const tile = screen.getByRole("img", { name });
      expect(tile).not.toHaveClass("text-fg-secondary");
      expect([...tile.querySelectorAll("path")].map((path) => path.getAttribute("d"))).toEqual(PROVIDER_MARKS[mark]!.parts!.map((part) => part.d));
    }
  });

  it("reads the maker's mark in German and Chinese too", async () => {
    for (const [locale, name] of [
      ["de", "Modell von OpenAI bei Amazon Bedrock"],
      ["zh-CN", "Amazon Bedrock 上的 OpenAI 模型"],
    ] as const) {
      const { unmount } = render(
        <LocaleProvider locale={locale} messages={await loadUiMessages(locale)}>
          <ProviderBadge provider="amazon-bedrock" name="Amazon Bedrock" model="openai.gpt-6.2-sol" />
        </LocaleProvider>,
      );
      expect(screen.getByRole("img", { name })).toBeInTheDocument();
      unmount();
    }
  });

  it("draws an icon for a choice that isn't one provider, and a mark over the icon", () => {
    render(
      <>
        <ProviderBadge provider="other" name="Any other server" icon={icons.instance} />
        <ProviderBadge provider="jan" name="Jan" icon={icons.instance} />
      </>,
    );
    const other = screen.getByRole("img", { name: "Any other server" });
    expect(other).toHaveTextContent("");
    expect(other.querySelector("svg")).toHaveClass("size-12");
    expect(screen.getByRole("img", { name: "Jan" }).querySelectorAll("svg path")).toHaveLength(PROVIDER_MARKS.jan!.parts!.length);
  });

  it("draws the mark a caller or a ProviderMarksProvider names for a provider id without one", () => {
    render(
      <ProviderMarksProvider markOf={(id) => (id === "home-ollama" ? "ollama-cloud" : undefined)}>
        <ProviderBadge provider="home-ollama" name="Home Ollama" />
        <ProviderBadge provider="lab" name="Lab" mark="groq" />
        <ProviderBadge provider="home-ollama" name="Plain" mark="kestrel" />
        <ModelLabel provider="home-ollama" providerName="Ollama box" model="qwen3:0.6b" />
        <ProviderBadge provider="lab-2" name="Lab two" />
      </ProviderMarksProvider>,
    );
    for (const name of ["Home Ollama", "Lab", "Alibaba model on Ollama box", "Plain", "Lab two"]) {
      const tile = screen.getByRole("img", { name });
      expect(tile.querySelector("svg")).not.toBeNull();
      expect(tile).toHaveTextContent("");
    }
    expect(screen.getByRole("img", { name: "Alibaba model on Ollama box" }).querySelector("path")).toHaveAttribute("d", PROVIDER_MARKS.alibaba!.parts![0]!.d);
  });

  it("falls back to the provider id without a name", () => {
    render(
      <>
        <ProviderBadge provider="gemini" withName />
        <ProviderBadge provider="kestrel" name="" />
        <ModelLabel provider="vellum" model="gemini-3-pro" />
      </>,
    );
    expect(screen.getByText("gemini")).toBeVisible();
    expect(screen.getByRole("img", { name: "kestrel" })).toHaveTextContent(/^$/);
    expect(screen.getByRole("img", { name: "Google model on vellum" })).toHaveTextContent(/^$/);
    expect(providerName("gemini")).toBe("gemini");
    expect(providerName("gemini", "  ")).toBe("gemini");
    expect(providerName("gemini", "Gemini")).toBe("Gemini");
  });

  it("names the provider of a model label for screen readers", () => {
    render(<ModelLabel provider="anthropic" providerName="Anthropic" model="claude-sonnet-4-5" name="Claude Sonnet 4.5" />);
    expect(screen.getByRole("img", { name: "Anthropic" })).toBeInTheDocument();
  });

  it("stacked, puts the whole model id on its own line under the name", () => {
    render(<ModelLabel provider="openai" model="gpt-daybreak-blue-latest" name="Daybreak Blue" mark={false} stacked />);
    const id = screen.getByText("gpt-daybreak-blue-latest");
    expect(id.parentElement).toBe(screen.getByText("Daybreak Blue").parentElement);
    expect(id.parentElement).toHaveClass("flex-col");
  });

  it("names a model's capabilities", () => {
    render(<ModelLabel provider="anthropic" model="claude-sonnet-4-5" name="Claude Sonnet 4.5" capabilities={["tools", "vision", "structuredOutput"]} />);
    const img = screen.getByRole("img", { name: "Capabilities: Tool calling, Image input, Structured output" });
    expect(img.querySelectorAll("a[href], button, input, select, textarea, [tabindex]")).toHaveLength(0);
  });

  it("keeps a model's capabilities out of the tab order and still names each one on hover after the delay", async () => {
    render(
      <TooltipProvider>
        <ModelLabel provider="anthropic" model="claude-sonnet-4-5" capabilities={["tools", "reasoning"]} />
        <button type="button">After</button>
      </TooltipProvider>,
    );
    await userEvent.tab();
    expect(screen.getByRole("button", { name: "After" })).toHaveFocus();
    const img = screen.getByRole("img", { name: "Capabilities: Tool calling, Reasoning" });
    await act(() => lazyModulesSettled());
    const tip = () => [...document.querySelectorAll("[data-side]")].find((el) => el.textContent === "Tool calling");
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    hoverWithMouse(img.firstElementChild!);
    await act(() => vi.advanceTimersByTimeAsync(499));
    expect(tip()).toBeUndefined();
    await act(() => vi.advanceTimersByTimeAsync(1));
    expect(tip()).toHaveAttribute("data-open");
  });

  it("writes status codes with their text, and unknown codes plainly", () => {
    render(
      <>
        <StatusCode code={429} showText />
        <StatusCode code={503} />
        <StatusCode code={299} />
      </>,
    );
    expect(screen.getByText("429").nextSibling).toHaveTextContent(/./);
    expect(screen.getByText("503")).toHaveClass("text-danger-text");
    expect(screen.getByText("299")).toHaveClass("text-fg");
  });

  it("shows a key with its state and access, without copy", () => {
    render(<KeyDisplay redacted="sk-kso-••••1a2b" state="expired" access="both" copy={false} />);
    expect(screen.getByText("Expired")).toBeInTheDocument();
    expect(screen.getByText("Inference + platform")).toBeInTheDocument();
    expect(screen.queryByRole("button")).toBeNull();
  });
});

describe("Slider", () => {
  it("reports changes and commits, with ticks", () => {
    const onChange = vi.fn();
    const onCommit = vi.fn();
    const { container } = render(
      <Slider aria-label="Temperature" defaultValue={1} min={0} max={2} step={0.5} ticks onValueChange={onChange} onValueCommitted={onCommit} name="t" />,
    );
    fireEvent.keyDown(screen.getByRole("slider", { name: "Temperature" }), { key: "ArrowRight" });
    expect(onChange).toHaveBeenCalledWith(1.5);
    expect(container.querySelectorAll("[aria-hidden] > span.absolute")).toHaveLength(5);
  });

  it("names both ends of a range and writes German numbers", () => {
    const onChange = vi.fn();
    render(
      <LocaleProvider locale="de" messages={{}}>
        <Slider
          value={[0.2, 0.8]}
          min={0}
          max={1}
          step={0.1}
          ticks={[0, 0.5, 1]}
          getAriaLabel={(i) => (i === 0 ? "From" : "To")}
          onValueChange={onChange}
          data-force="focus dragging"
          disabled
        />
      </LocaleProvider>,
    );
    expect(screen.getByRole("slider", { name: "From" })).toBeInTheDocument();
    expect(screen.getByRole("slider", { name: "To" })).toBeInTheDocument();
    expect(screen.getAllByText("0,2").length).toBeGreaterThan(0);
  });
});

const MARKED_PROVIDERS = {
  openai: "OpenAI",
  anthropic: "Anthropic",
  deepseek: "DeepSeek",
  xai: "SpaceX",
  togetherai: "Together AI",
  groq: "Groq",
  openrouter: "OpenRouter",
  mistral: "Mistral",
  vercel: "Vercel",
  cohere: "Cohere",
  "ollama-cloud": "Ollama Cloud",
  moonshotai: "Moonshot",
  alibaba: "QwenCloud",
  cerebras: "Cerebras",
  zai: "Z.ai",
  minimax: "MiniMax",
  elevenlabs: "ElevenLabs",
  google: "Google AI Studio",
  "gemini-agent-platform": "Gemini Enterprise Agent Platform",
  "fireworks-ai": "Fireworks AI",
  nebius: "Nebius Token Factory",
  sambanova: "SambaNova",
  scaleway: "Scaleway",
  huggingface: "Hugging Face",
  nvidia: "NVIDIA",
  baseten: "Baseten",
  siliconflow: "SiliconFlow",
  standardcompute: "Standard Compute",
  "cloudflare-ai-gateway": "Cloudflare AI Gateway",
  perplexity: "Perplexity",
  typesafe: "TypeSafe",
  deepinfra: "DeepInfra",
  upstage: "Upstage",
  ionos: "IONOS AI Model Hub",
  "novita-ai": "Novita AI",
  volcengine: "Volcengine Ark",
  ovhcloud: "OVHcloud AI Endpoints",
  "stepfun-ai": "StepFun",
  "tencent-tokenhub": "Tencent TokenHub",
  venice: "Venice",
  azure: "Azure",
  voyage: "Voyage AI",
  jina: "Jina AI",
  replicate: "Replicate",
  deepgram: "Deepgram",
  cartesia: "Cartesia",
  assemblyai: "AssemblyAI",
  "amazon-bedrock": "Amazon Bedrock",
  fal: "fal",
  qianfan: "Baidu Qianfan",
  vllm: "vLLM",
  ollama: "Ollama",
  "lm-studio": "LM Studio",
  "llama-cpp": "llama.cpp",
  tgi: "Text Generation Inference",
  nim: "NVIDIA NIM",
  "docker-model-runner": "Docker Model Runner",
  xinference: "Xinference",
  lmdeploy: "LMDeploy",
  localai: "LocalAI",
  jan: "Jan",
  koboldcpp: "KoboldCpp",
  tabbyapi: "TabbyAPI",
};
const PARAMS: Record<string, number> = { m: 2, l: 2, h: 1, v: 1, c: 6, s: 4, q: 4, t: 2, a: 7, z: 0 };

function pathEndpoints(d: string) {
  const NUMBER = /^[\s,]*(-?(?:\d+\.?\d*|\.\d+)(?:e[-+]?\d+)?)/;
  const FLAG = /^[\s,]*([01])/;
  let rest = d;
  const take = (pattern: RegExp) => {
    const match = pattern.exec(rest);
    expect(match, `a number at "${rest.slice(0, 12)}"`).not.toBeNull();
    rest = rest.slice(match![0].length);
    return Number(match![1]);
  };
  const points: [number, number][] = [];
  let x = 0;
  let y = 0;
  let startX = 0;
  let startY = 0;
  let command = "";
  while ((rest = rest.trimStart())) {
    if (/^[a-zA-Z]/.test(rest)) {
      command = rest[0]!;
      rest = rest.slice(1);
    }
    const lower = command.toLowerCase();
    expect(Object.keys(PARAMS)).toContain(lower);
    const relative = command === lower;
    if (lower === "z") {
      x = startX;
      y = startY;
      continue;
    }
    const args = Array.from({ length: PARAMS[lower]! }, (_, n) => take(lower === "a" && (n === 3 || n === 4) ? FLAG : NUMBER));
    if (lower === "h") x = relative ? x + args[0]! : args[0]!;
    else if (lower === "v") y = relative ? y + args[0]! : args[0]!;
    else {
      const [ex, ey] = args.slice(-2) as [number, number];
      x = relative ? x + ex : ex;
      y = relative ? y + ey : ey;
    }
    if (lower === "m") {
      startX = x;
      startY = y;
      command = relative ? "l" : "L";
    }
    points.push([x, y]);
  }
  return points;
}

const ALL_MARKS: Record<string, ProviderMark> = { ...PROVIDER_MARKS, ...VENDOR_MARKS };

describe("provider marks", () => {
  const single = Object.entries(PROVIDER_MARKS).filter(([, mark]) => mark.d !== undefined);
  const multi = Object.entries(PROVIDER_MARKS).filter(([, mark]) => mark.parts !== undefined);
  const partsOf = (mark: ProviderMark): readonly ProviderMarkPart[] => mark.parts ?? [{ d: mark.d, color: mark.color }];

  it.each(single)("draws %s's own mark in one colour", (id, mark) => {
    const name = MARKED_PROVIDERS[id as keyof typeof MARKED_PROVIDERS];
    render(<ProviderBadge provider={id} name={name} />);
    const badge = screen.getByRole("img", { name });
    const svg = badge.querySelector("svg");
    expect(badge).toHaveTextContent(/^$/);
    expect(badge).toHaveClass(mark.color!);
    expect(svg).toHaveAttribute("viewBox", "0 0 24 24");
    expect(svg).toHaveAttribute("fill", "currentColor");
    expect(svg).toHaveAttribute("aria-hidden", "true");
    expect(svg).toHaveAttribute("focusable", "false");
    const paths = svg!.querySelectorAll("path");
    expect(paths).toHaveLength(1);
    expect(paths[0]).toHaveAttribute("d", mark.d);
    expect(paths[0]!.getAttributeNames()).toEqual(["d"]);
  });

  it.each(multi)("draws each part of %s's mark in its own colour or gradient", (id, mark) => {
    const name = MARKED_PROVIDERS[id as keyof typeof MARKED_PROVIDERS];
    render(<ProviderBadge provider={id} name={name} />);
    const badge = screen.getByRole("img", { name });
    const svg = badge.querySelector("svg")!;
    expect(badge).toHaveTextContent(/^$/);
    expect(svg).toHaveAttribute("aria-hidden", "true");
    const paths = svg.querySelectorAll("path");
    expect(paths).toHaveLength(mark.parts!.length);
    mark.parts!.forEach((part, i) => {
      const path = paths[i]!;
      expect(path).toHaveAttribute("d", part.d);
      if (part.gradient) {
        const ref = /^url\(#(.+)\)$/.exec(path.getAttribute("fill") ?? "")?.[1];
        const gradient = svg.querySelector(`linearGradient[id="${ref}"]`);
        expect(gradient, `${id} part ${i}`).not.toBeNull();
        expect(gradient).toHaveAttribute("x1", String(part.gradient.x1));
        expect(gradient).toHaveAttribute("y2", String(part.gradient.y2));
        const stops = gradient!.querySelectorAll("stop");
        expect([...stops].map((stop) => [stop.getAttribute("offset"), stop.getAttribute("stop-color"), stop.getAttribute("class")])).toEqual(
          part.gradient.stops.map((stop) => [String(stop.offset), "currentColor", stop.color]),
        );
      } else {
        expect(path).toHaveClass(part.color!);
        expect(path).not.toHaveAttribute("fill");
      }
    });
  });

  it("has a mark for every built-in provider and server software, and for nothing else", () => {
    expect(Object.keys(PROVIDER_MARKS).sort()).toEqual(Object.keys(MARKED_PROVIDERS).sort());
  });

  it.each(Object.entries(VENDOR_MARKS))("draws the maker %s's mark like a provider's", async (id, mark) => {
    render(<ProviderBadge provider={id} mark={id} name={id} />);
    await act(() => lazyModulesSettled());
    expect(screen.getByRole("img", { name: id }).querySelectorAll("svg path")).toHaveLength(mark.parts?.length ?? 1);
  });

  it("gives every drawn gradient its own id, so two marks on one page never share one", () => {
    const { container } = render(
      <>
        <ProviderBadge provider="alibaba" name="QwenCloud" />
        <ProviderBadge provider="alibaba" name="QwenCloud" size="xl" withName />
      </>,
    );
    const ids = [...container.querySelectorAll("linearGradient")].map((gradient) => gradient.id);
    const perMark = PROVIDER_MARKS.alibaba!.parts!.filter((part) => part.gradient).length;
    expect(ids).toHaveLength(perMark * 2);
    expect(new Set(ids).size).toBe(ids.length);
    for (const svg of container.querySelectorAll("svg")) {
      const own = new Set([...svg.querySelectorAll("linearGradient")].map((gradient) => gradient.id));
      for (const path of svg.querySelectorAll("path[fill]")) expect(own).toContain(/^url\(#(.+)\)$/.exec(path.getAttribute("fill")!)?.[1]);
    }
  });

  it("colours every part with the text colour or one of the owner's colour tokens, and leaves no token unused", () => {
    const used = new Set<string>();
    for (const [id, mark] of Object.entries(ALL_MARKS)) {
      const classes = partsOf(mark).flatMap((part) => (part.gradient ? part.gradient.stops.map((stop) => stop.color) : [part.color!]));
      for (const cls of classes) {
        if (cls === "text-fg") continue;
        const token = cls.replace(/^text-mark-/, "");
        expect(cls, id).toBe(`text-mark-${token}`);
        expect(token === id || token.startsWith(`${id}-`), `${cls} belongs to ${id}`).toBe(true);
        expect(providerMark, id).toHaveProperty(token);
        used.add(token);
      }
    }
    const sourceAndClientColours = [
      ...Object.values(SOURCE_MARK_LOOKS).flatMap((mark) =>
        partsOf(mark).flatMap((part) => (part.gradient ? part.gradient.stops.map((stop) => stop.color) : [part.color!])),
      ),
      ...Object.values(CLIENT_MARK_COLORS),
    ];
    for (const cls of sourceAndClientColours) {
      if (cls === "text-fg") continue;
      const token = cls.replace(/^text-mark-/, "");
      expect(providerMark, cls).toHaveProperty(token);
      used.add(token);
    }
    expect([...used].sort()).toEqual(Object.keys(providerMark).sort());
    expect(providerMark.openrouter).toEqual({ light: "#03080a", dark: "#fcfcfe" });
    expect(providerMark.groq).toEqual({ light: "#f43e01", dark: "#f43e01" });
    expect(providerMark["alibaba-violet"]).toEqual({ light: "#4f21ff", dark: "#6e72ff" });
  });

  it.each(Object.entries(ALL_MARKS))("keeps %s's mark on the 24px grid with at most three decimals", (_, mark) => {
    const parts = partsOf(mark);
    const points = parts.flatMap((part) => {
      expect(part.d).toMatch(/^M/);
      expect(part.d).not.toMatch(/\d\.\d{4}/);
      return pathEndpoints(part.d);
    });
    expect(points.length).toBeGreaterThan(2);
    const xs = points.map((p) => p[0]);
    const ys = points.map((p) => p[1]);
    for (const v of [...xs, ...ys]) {
      expect(v).toBeGreaterThanOrEqual(-0.25);
      expect(v).toBeLessThanOrEqual(24.25);
    }
    expect(Math.max(...xs) - Math.min(...xs)).toBeGreaterThan(12);
  });

  it.each(Object.keys(KAESO_IDENTITY_VARIANTS.provider))("draws every mark at the %s size", (size) => {
    render(
      <>
        {Object.entries(MARKED_PROVIDERS).map(([id, name]) => (
          <ProviderBadge key={id} provider={id} name={name} size={size as keyof typeof KAESO_IDENTITY_VARIANTS.provider} />
        ))}
      </>,
    );
    for (const badge of screen.getAllByRole("img")) expect(badge.querySelector("svg path")).not.toBeNull();
  });

  it("writes the name next to the mark and hides the mark from screen readers", () => {
    const { container } = render(<ProviderBadge provider="togetherai" name="Together AI" withName size="sm" />);
    expect(screen.getByText("Together AI")).toBeVisible();
    expect(screen.queryByRole("img")).not.toBeInTheDocument();
    expect(container.querySelector("[aria-hidden='true'] svg path")).not.toBeNull();
  });
});
