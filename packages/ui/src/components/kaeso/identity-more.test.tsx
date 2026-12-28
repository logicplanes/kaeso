import { afterEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { CapabilityIcons, KAESO_PROVIDER_BADGE_VARIANTS, KeyDisplay, ModelLabel, ProviderBadge, StatusCode, providerName } from "./identity.js";
import { providerMark } from "@logicplanes/kaeso-tokens";
import { OWN_ICONS } from "./own-drawings.js";
import { MarkGlyph } from "./mark-glyph.js";
import { PROVIDER_MARKS } from "./provider-marks.js";
import { Slider } from "../slider/slider.js";
import { icons } from "../../icons/vocabulary.js";
import { LocaleProvider, loadUiMessages } from "../../i18n/index.js";
import { TooltipProvider } from "../tooltip/tooltip-provider.js";
import { hoverWithMouse } from "../../../test/hover.js";
import { lazyModulesSettled } from "../../utils/lazy-module.js";
import { ProviderMarksProvider } from "../../utils/provider-marks.js";

// Without any owner's mark, so these hold whichever marks the registry lists; brand-mark.test.tsx covers the marks.
vi.mock("./brand-keys.js", () => ({ BRAND_ROOMS: {}, BRAND_KEYS: { provider: " ", maker: " ", client: " ", source: " " } }));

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

  it("names a model's maker and its provider, on Kaeso's icon for the host or the provider icon where the maker has no mark", async () => {
    render(
      <>
        <ProviderBadge provider="amazon-bedrock" name="Amazon Bedrock" model="global.openai.gpt-6.2-astra" />
        <ProviderBadge provider="amazon-bedrock" name="Amazon Bedrock" model="us.meta.llama4-maverick-17b-instruct-v1:0" />
        <ProviderBadge provider="openai" name="OpenAI" model="gpt-6.2-astra" />
        <ProviderBadge provider="openrouter" name="OpenRouter" model="thedrummer/cydonia-24b-v4.1" />
        <ModelLabel provider="openrouter" providerName="OpenRouter" model="anthropic/claude-opus-5" name="Claude Opus 5" />
      </>,
    );
    await act(() => lazyModulesSettled());
    for (const name of ["OpenAI model on Amazon Bedrock", "Meta model on Amazon Bedrock"])
      expect(screen.getByRole("img", { name }).querySelector("path")).toHaveAttribute("d", OWN_ICONS["amazon-bedrock"]!.d);
    for (const name of ["OpenAI", "OpenRouter", "Anthropic model on OpenRouter"]) {
      const tile = screen.getByRole("img", { name });
      expect(tile).toHaveClass("text-fg-secondary");
      expect(tile.querySelectorAll("svg")).toHaveLength(1);
      expect(tile).toHaveTextContent(/^$/);
    }
  });

  it("shows the Kaeso icons for Amazon and Baidu models on their own platforms and elsewhere", () => {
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
      expect(tile.querySelector("path")).toHaveAttribute("d", OWN_ICONS[mark]!.d);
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
        <ProviderBadge provider="fal" name="fal" icon={icons.instance} />
      </>,
    );
    const other = screen.getByRole("img", { name: "Any other server" });
    expect(other).toHaveTextContent("");
    expect(other.querySelector("svg")).toHaveClass("size-12");
    expect(screen.getByRole("img", { name: "fal" }).querySelector("path")).toHaveAttribute("d", OWN_ICONS.fal!.d);
  });

  it("draws the mark a caller or a ProviderMarksProvider names for a provider id without one", async () => {
    render(
      <ProviderMarksProvider markOf={(id) => (id === "home-ollama" ? "ollama" : id === "bedrock-proxy" ? "amazon-bedrock" : undefined)}>
        <ProviderBadge provider="home-ollama" name="Home Ollama" />
        <ProviderBadge provider="bedrock-proxy" name="Bedrock proxy" />
        <ProviderBadge provider="lab" name="Lab" mark="qianfan" />
        <ProviderBadge provider="home-ollama" name="Plain" mark="kestrel" />
        <ModelLabel provider="home-ollama" providerName="Ollama box" model="qwen3:0.6b" />
        <ProviderBadge provider="lab-2" name="Lab two" />
      </ProviderMarksProvider>,
    );
    await act(() => lazyModulesSettled());
    for (const name of ["Home Ollama", "Bedrock proxy", "Lab", "Alibaba model on Ollama box", "Plain", "Lab two"]) {
      const tile = screen.getByRole("img", { name });
      expect(tile.querySelector("svg")).not.toBeNull();
      expect(tile).toHaveTextContent("");
    }
    expect(screen.getByRole("img", { name: "Bedrock proxy" }).querySelector("path")).toHaveAttribute("d", OWN_ICONS["amazon-bedrock"]!.d);
    expect(screen.getByRole("img", { name: "Lab" }).querySelector("path")).toHaveAttribute("d", OWN_ICONS.qianfan!.d);
    expect(screen.getByRole("img", { name: "Home Ollama" })).toHaveClass("text-fg-secondary");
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

  it("names the maker and the provider in the tile's tooltip, so a logo beside a model's name says whose it is", async () => {
    render(
      <TooltipProvider>
        <ModelLabel provider="siliconflow" providerName="SiliconFlow" model="deepseek-ai/DeepSeek-V4.1-Flash" name="DeepSeek V4.1 Flash" />
      </TooltipProvider>,
    );
    const tile = screen.getByRole("img", { name: "DeepSeek model on SiliconFlow" });
    await act(() => lazyModulesSettled());
    expect(tile).not.toBeEmptyDOMElement();
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    hoverWithMouse(tile);
    await act(() => vi.advanceTimersByTimeAsync(600));
    expect([...document.querySelectorAll("[data-side]")].map((el) => el.textContent)).toContain("DeepSeek model on SiliconFlow");
  });

  it("wrapped, gives the name two lines and leaves the id out, or the id two lines without a name", () => {
    const { rerender } = render(<ModelLabel provider="openai" model="text-embedding-3-large" name="Text Embedding 3 Large" mark={false} wrap />);
    expect(screen.getByText("Text Embedding 3 Large")).toHaveClass("line-clamp-2", "text-wrap");
    expect(screen.queryByText("text-embedding-3-large")).not.toBeInTheDocument();
    rerender(<ModelLabel provider="openai" model="text-embedding-3-large" mark={false} wrap />);
    expect(screen.getByText("text-embedding-3-large")).toHaveClass("line-clamp-2", "mono");
  });
  it("wrapped and stacked, keeps the id in the name's second line, and lets a long name have it", () => {
    render(<ModelLabel provider="openai" model="gpt-5.4-mini" name="GPT-5.4 mini" mark={false} wrap stacked keepId />);
    const id = screen.getByText("gpt-5.4-mini");
    const box = screen.getByText("GPT-5.4 mini").parentElement;
    expect(id.parentElement).toBe(box);
    expect(box).toHaveStyle({ maxHeight: "2lh" });
    expect(box).toHaveClass("overflow-hidden");
  });

  it("wrapped, breaks an id anywhere, so two lines hold what a break at its hyphens would cut", () => {
    render(<ModelLabel provider="openai" model="text-embedding-3-small" mark={false} wrap stacked />);
    expect(screen.getByText("text-embedding-3-small")).toHaveClass("break-all");
  });

  it("stacked, puts the whole model id on its own line under the name", () => {
    render(<ModelLabel provider="openai" model="gpt-daybreak-blue-latest" name="Daybreak Blue" mark={false} stacked />);
    const id = screen.getByText("gpt-daybreak-blue-latest");
    expect(id.parentElement).toBe(screen.getByText("Daybreak Blue").parentElement);
    expect(id.parentElement).toHaveClass("flex-col");
  });

  const tips = () => [...document.querySelectorAll("[data-side]")].map((el) => el.textContent);

  it.each([
    ["Claude Haiku 5.5", "claude-haiku-5-5"],
    ["GPT-5.4 mini", "gpt-5.4-mini"],
    ["通义千问 Max", "通义千问-max"],
  ])("leaves out an id that only repeats the name %s, and says it on hover", async (name, id) => {
    render(
      <TooltipProvider>
        <ModelLabel provider="openai" model={id} name={name} />
      </TooltipProvider>,
    );
    expect(screen.queryByText(id)).toBeNull();
    expect(screen.getByText(name)).toHaveAccessibleDescription(id);
    await act(() => lazyModulesSettled());
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    hoverWithMouse(screen.getByText(name));
    await act(() => vi.advanceTimersByTimeAsync(600));
    expect(tips()).toContain(id);
  });

  it("keeps an id that says more than the name, and any id where people look ids up", () => {
    const { rerender } = render(<ModelLabel provider="amazon-bedrock" model="openai.gpt-6.2-sol" name="GPT-6.2 Sol" />);
    expect(screen.getByText("openai.gpt-6.2-sol")).toBeInTheDocument();
    for (const stacked of [false, true]) {
      rerender(<ModelLabel provider="openai" model="gpt-6.2-sol" name="GPT-6.2 Sol" stacked={stacked} />);
      expect(screen.queryByText("gpt-6.2-sol")).toBeNull();
      rerender(<ModelLabel provider="openai" model="gpt-6.2-sol" name="GPT-6.2 Sol" stacked={stacked} keepId />);
      expect(screen.getByText("gpt-6.2-sol")).toBeInTheDocument();
    }
  });

  it("is a stop for the keyboard where it stands alone, never within a button", async () => {
    render(
      <>
        <ModelLabel provider="openai" model="gpt-6.2-sol" name="GPT-6.2 Sol" />
        <button type="button">
          <ModelLabel provider="openai" model="gpt-5.4-mini" name="GPT-5.4 mini" />
        </button>
      </>,
    );
    await userEvent.tab();
    expect(screen.getByText("GPT-6.2 Sol")).toHaveFocus();
    await userEvent.tab();
    expect(screen.getByRole("button")).toHaveFocus();
    expect(screen.getByRole("button").querySelector("[tabindex]")).toBeNull();
  });

  it("says the name of a mark that stands alone, and nothing beside the name", async () => {
    const { container } = render(
      <TooltipProvider>
        <ProviderBadge provider="mistral" name="Mistral" />
        <ProviderBadge provider="groq" name="Groq" decorative />
        <ProviderBadge provider="cohere" name="Cohere" withName />
      </TooltipProvider>,
    );
    expect(screen.getAllByRole("img")).toEqual([screen.getByRole("img", { name: "Mistral" })]);
    expect(container.querySelectorAll("[aria-hidden=true].shadow-ring")).toHaveLength(2);
    await act(() => lazyModulesSettled());
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    hoverWithMouse(screen.getByRole("img"));
    await act(() => vi.advanceTimersByTimeAsync(600));
    expect(tips()).toContain("Mistral");
  });

  it("stands on its name's line, whatever the owner's picture is as high as", () => {
    render(<ProviderBadge provider="cohere" name="Cohere" size="sm" withName />);
    expect(screen.getByText("Cohere")).toHaveClass("self-baseline");
  });

  it("keeps a place for every capability in a column, in one order, also for a model without any", () => {
    const { container } = render(
      <>
        <CapabilityIcons aligned capabilities={["pdf", "tools"]} />
        <CapabilityIcons aligned capabilities={[]} />
      </>,
    );
    const [some, none] = [...container.children];
    expect([...some!.children].map((c) => !!c.querySelector("svg"))).toEqual([true, false, false, false, true]);
    expect(none!.children).toHaveLength(5);
    expect(none).toHaveAttribute("aria-hidden", "true");
    expect(screen.getAllByRole("img")).toEqual([some]);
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
    expect(screen.getByText("299")).toHaveClass("text-fg-secondary");
  });

  it("shows a key with its state and access, without copy", () => {
    render(<KeyDisplay redacted="sk-kso-••••1a2b" state="expired" access="both" copy={false} />);
    expect(screen.getByText("Expired")).toBeInTheDocument();
    expect(screen.getByText("Models and Platform API")).toBeInTheDocument();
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

const NAMES = { "amazon-bedrock": "Amazon Bedrock", fal: "fal", qianfan: "Baidu Qianfan" };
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

describe("Kaeso's own icons for providers", () => {
  it.each(Object.entries(OWN_ICONS))("draws %s's in one colour", (id, mark) => {
    const name = NAMES[id as keyof typeof NAMES];
    render(<ProviderBadge provider={id} name={name} size="page" />);
    const badge = screen.getByRole("img", { name });
    const svg = badge.querySelector("svg");
    expect(badge).toHaveTextContent(/^$/);
    expect(badge).toHaveClass(mark.color);
    expect(svg).toHaveAttribute("viewBox", "0 0 24 24");
    expect(svg).toHaveAttribute("aria-hidden", "true");
    expect([...svg!.querySelectorAll("path")].map((path) => path.getAttribute("d"))).toEqual([mark.d]);
  });

  it("are three, each with its own colour token", () => {
    expect(Object.keys(OWN_ICONS).sort()).toEqual(Object.keys(NAMES).sort());
    for (const { color } of Object.values(OWN_ICONS)) expect(providerMark).toHaveProperty(color.replace(/^text-mark-/, ""));
  });

  it.each(Object.entries(OWN_ICONS))("keep %s's on the 24px grid with at most three decimals", (_, mark) => {
    expect(mark.d).toMatch(/^M/);
    expect(mark.d).not.toMatch(/\d\.\d{4}/);
    const points = pathEndpoints(mark.d);
    expect(points.length).toBeGreaterThan(2);
    const xs = points.map((p) => p[0]);
    const ys = points.map((p) => p[1]);
    for (const v of [...xs, ...ys]) {
      expect(v).toBeGreaterThanOrEqual(-0.25);
      expect(v).toBeLessThanOrEqual(24.25);
    }
    expect(Math.max(...xs) - Math.min(...xs)).toBeGreaterThan(12);
  });

  it.each(Object.keys(KAESO_PROVIDER_BADGE_VARIANTS.size))("are drawn at the %s size", (size) => {
    render(
      <>
        {Object.entries(NAMES).map(([id, name]) => (
          <ProviderBadge key={id} provider={id} name={name} size={size as keyof typeof KAESO_PROVIDER_BADGE_VARIANTS.size} />
        ))}
      </>,
    );
    for (const badge of screen.getAllByRole("img")) expect(badge.querySelectorAll("svg")).toHaveLength(1);
  });

  it("writes the name next to the mark and hides the mark from screen readers", () => {
    const { container } = render(<ProviderBadge provider="togetherai" name="Together AI" withName size="sm" />);
    expect(screen.getByText("Together AI")).toBeVisible();
    expect(screen.queryByRole("img")).not.toBeInTheDocument();
    expect(container.querySelector("[aria-hidden='true'] svg path")).not.toBeNull();
  });
});

describe("the drawings that go with the next minor release", () => {
  it("still draw every one of PROVIDER_MARKS, each gradient under an id of its own", () => {
    const { container } = render(
      <>
        {Object.entries(PROVIDER_MARKS).map(([id, mark]) => (
          <MarkGlyph key={id} mark={mark} className="size-12" />
        ))}
        <MarkGlyph mark={PROVIDER_MARKS.xinference!} className="size-24" />
        <MarkGlyph mark={{ image: "/picture.png" }} className="size-24" />
      </>,
    );
    expect(container.querySelectorAll("svg")).toHaveLength(Object.keys(PROVIDER_MARKS).length + 2);
    for (const svg of container.querySelectorAll("svg")) expect(svg.querySelector("path, image")).not.toBeNull();
    const ids = [...container.querySelectorAll("linearGradient")].map((gradient) => gradient.id);
    expect(ids).toHaveLength(6);
    expect(new Set(ids).size).toBe(6);
  });
});
