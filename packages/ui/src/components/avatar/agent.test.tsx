import { describe, expect, it, onTestFinished, vi } from "vitest";
import { render, renderHook, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ReactNode } from "react";
import { LocaleContext } from "../../i18n/context.js";
import de from "../../i18n/locales/de.js";
import zhCN from "../../i18n/locales/zh-CN.js";
import { Avatar, agentModel, modelName, useModelName } from "./index.js";
import { AGENT_MODELS } from "./models.js";

const glyphOf = (el: HTMLElement) => el.querySelector("svg")?.innerHTML;

function inLocale(locale: string, messages: Record<string, string>) {
  return function Wrapper({ children }: { children: ReactNode }) {
    return <LocaleContext.Provider value={{ locale, messages }}>{children}</LocaleContext.Provider>;
  };
}

describe("an agent Avatar", () => {
  it("is a picture named after the agent", () => {
    render(<Avatar kind="agent" name="Release helper" />);
    expect(screen.getByRole("img", { name: "Release helper" }).querySelector("svg")).toBeInTheDocument();
  });

  it("draws the same face for every agent and every size", () => {
    render(
      <>
        <Avatar kind="agent" name="Release helper" size={20} />
        <Avatar kind="agent" name="Docs bot" size={40} />
      </>,
    );
    expect(glyphOf(screen.getByRole("img", { name: "Release helper" }))).toBe(glyphOf(screen.getByRole("img", { name: "Docs bot" })));
  });

  it("leaves the reading to the text beside it when decorative", () => {
    const { container } = render(<Avatar kind="agent" name="Release helper" size={40} decorative />);
    expect(screen.queryByRole("img")).not.toBeInTheDocument();
    expect(container.firstElementChild).toHaveAttribute("aria-hidden", "true");
  });
});

describe("an Avatar with an agent", () => {
  it("names the person and the agent that acted for them", () => {
    render(<Avatar name="Ada Okafor" agent={{ name: "Release helper", model: "claude" }} />);
    const picture = screen.getByRole("img", { name: "Ada Okafor via Release helper (Claude)" });
    expect(picture).toHaveTextContent(/^A$/);
    expect(picture.querySelector("svg[data-agent-badge]")).toBeInTheDocument();
    expect(screen.getAllByRole("img")).toHaveLength(1);
  });

  it("keeps the badge inside the avatar's square at every size, so no cell clips it", () => {
    for (const size of [20, 24, 28, 32, 40] as const) {
      const { container, unmount } = render(<Avatar name="Ada Okafor" agent={{ name: "Release helper", model: "claude" }} size={size} />);
      const badge = container.querySelector("[data-agent-badge]");
      expect(badge).toHaveClass("end-0", "bottom-0");
      expect(badge?.getAttribute("class")).not.toMatch(/-end-|-bottom-/);
      unmount();
    }
  });

  it("shows the person's picture under the badge", () => {
    const loaded = vi.spyOn(HTMLImageElement.prototype, "naturalWidth", "get").mockReturnValue(64);
    onTestFinished(() => loaded.mockRestore());
    const { container } = render(<Avatar name="Ada Okafor" src="https://example.com/ada.png" size={40} agent={{ name: "Nightly fixer", model: "falcon" }} />);
    expect(container.querySelector("img")).toHaveAttribute("src", "https://example.com/ada.png");
    expect(screen.getByRole("img", { name: "Ada Okafor via Nightly fixer" })).toBeInTheDocument();
  });

  it("speaks the page's language", () => {
    render(
      <>
        <Avatar name="Ada Okafor" agent={{ name: "Docs bot", model: "unknown" }} />
        <Avatar name="Lin Park" agent={{ name: "Key rotation", model: "deepseek" }} />
      </>,
      { wrapper: inLocale("de", de) },
    );
    expect(screen.getByRole("img", { name: "Ada Okafor über Docs bot" })).toBeInTheDocument();
    expect(screen.getByRole("img", { name: "Lin Park über Key rotation (DeepSeek)" })).toBeInTheDocument();
  });
});

describe("modelName", () => {
  it("names each family as it names itself and anything else Unknown", () => {
    expect(AGENT_MODELS.map((m) => modelName(m))).toEqual([
      "Claude",
      "GPT",
      "Gemini",
      "Gemma",
      "Grok",
      "Llama",
      "Mistral",
      "DeepSeek",
      "Qwen",
      "Kimi",
      "GLM",
      "MiniMax",
      "Command",
      "Nova",
      "Phi",
      "Granite",
      "Jamba",
      "ERNIE",
      "Hunyuan",
      "Doubao",
      "Yi",
      "Nemotron",
      "OLMo",
      "Sonar",
      "Reka",
      "Unknown",
    ]);
    expect(modelName("falcon")).toBe("Unknown");
    expect(agentModel("toString")).toBe("unknown");
    expect(agentModel("qwen")).toBe("qwen");
  });

  it("translates Unknown and keeps the product names", () => {
    const { result } = renderHook(() => useModelName(), { wrapper: inLocale("zh-CN", zhCN) });
    expect(result.current("gemini")).toBe("Gemini");
    expect(result.current("falcon")).toBe("未知");
  });
});

describe("an Avatar with an agent, legibility", () => {
  it("draws the agent's head at half the face, parted from it by a gap on any surface and at its end in both directions", () => {
    const { container } = render(<Avatar name="Ada Okafor" agent={{ name: "Release helper", model: "claude" }} size={24} />);
    expect(container.querySelector("[data-agent-badge]")).toHaveClass("size-12", "end-0");
    const face = container.querySelector<HTMLElement>(".cutout")!;
    expect(face.style.getPropertyValue("--k-cut-r")).toBe("7px");
    expect(face.style.getPropertyValue("--k-cut-x-ltr")).toBe("18px");
    expect(face.style.getPropertyValue("--k-cut-x-rtl")).toBe("6px");
  });

  it("says who acted to the pointer too", async () => {
    render(<Avatar name="Ada Okafor" agent={{ name: "Release helper", model: "claude" }} />);
    await userEvent.setup().hover(screen.getByRole("img"));
    expect(await screen.findByText("Ada Okafor via Release helper (Claude)")).toBeInTheDocument();
  });

  it("leaves the reading to the text beside it when decorative", () => {
    const { container } = render(<Avatar name="Ada Okafor" agent={{ name: "Release helper", model: "claude" }} decorative />);
    expect(screen.queryByRole("img")).toBeNull();
    expect(container.firstElementChild).toHaveAttribute("aria-hidden", "true");
  });
});
