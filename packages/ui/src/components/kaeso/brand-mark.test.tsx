import { describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Button } from "../button/button.js";
import { TooltipProvider } from "../tooltip/tooltip-provider.js";
import { CLIENT_MARK_COLORS, CLIENT_MARKS, ClientButton } from "./client-button.js";
import { ClientLogo } from "./client-logo.js";
import { useHasClientLogo, type ClientMark } from "./client-marks.js";
import { KAESO_PROVIDER_BADGE_VARIANTS, ProviderBadge } from "./identity.js";
import { SOURCE_MARK_LOOKS, SourceBadge } from "./source-badge.js";
import { VENDOR_MARKS } from "./vendor-marks.js";
import { lazyModulesSettled } from "../../utils/lazy-module.js";
import { ProviderMarksProvider } from "../../utils/provider-marks.js";

vi.mock("./brand-keys.js", () => ({
  BRAND_ROOMS: { "provider roomy": { width: 82, height: 66 } },
  BRAND_KEYS: {
    provider: " square pair app round small own-icon roomy never alone clear ",
    maker: " meta ",
    client: " chatgpt claude lone ",
    source: " gemini_cli codex own-icon lone ",
  },
}));
const brandMarks = vi.hoisted(() => vi.fn());
vi.mock("./brands.js", () => {
  const plain = { image: "/square.svg", size: [70, 35] };
  return {
    brandMarks: brandMarks.mockImplementation(() => ({
      provider: {
        square: plain,
        pair: { image: "/light.svg", dark: "/dark.svg", size: [70, 70], darkSize: [140, 140, 10, -5] },
        app: { image: "/app.png", fill: true },
        round: { image: "/round.png", dark: "/round-dark.png", fill: true, behind: "#ff6900", darkBehind: "#fcfaf6" },
        "own-icon": { image: "/large.svg", size: [70, 80], from: 40, small: { image: "/favicon.png", size: [60, 68] } },
        small: { image: "/small.svg", size: [70, 70], from: 28 },
        roomy: { image: "/roomy.svg", size: [70, 42], from: 0, room: { tile: { width: 82, height: 66 }, ground: "bg-mark-docker-model-runner-ground" } },
        never: { image: "/never.svg", size: [70, 70], on: "dark" },
        alone: { image: "/alone.svg", fill: true, alone: true },
        clear: { image: "/clear.svg", size: [150, 150], alone: true },
      },
      maker: { meta: { image: "/meta.svg", size: [80, 54] } },
      client: { chatgpt: plain, claude: { image: "/claude.svg", size: [70, 70], on: "light" }, lone: { image: "/lone.svg", size: [150, 150], alone: true } },
      source: {
        "own-icon": { image: "/large.svg", size: [70, 80], from: 40, small: { image: "/favicon.png", size: [60, 68] } },
        gemini_cli: plain,
        codex: { image: "/codex.svg", size: [70, 70], on: "light" },
        lone: { image: "/lone.svg", fill: true, alone: true },
      },
    })),
  };
});

const loaded = () => act(() => lazyModulesSettled());
const pictures = (root: ParentNode) => [...root.querySelectorAll("img")];

describe("an owner's mark on a provider's tile", () => {
  it("leaves the tile empty until the mark arrives, then draws the owner's file in the size that weighs the same as the others", async () => {
    render(<ProviderBadge provider="square" name="Square" size="xl" />);
    const tile = screen.getByRole("img", { name: "Square" });
    expect(tile).toBeEmptyDOMElement();
    expect(tile).toHaveClass("size-40", "bg-raised");
    await loaded();
    const [picture] = pictures(tile);
    expect(picture).toHaveAttribute("src", "/square.svg");
    expect(picture).toHaveStyle({ width: "28px", height: "14px" });
  });

  it("says nothing itself: the name beside the tile or the tile's own label does", async () => {
    render(<ProviderBadge provider="square" name="Square" withName />);
    await loaded();
    const picture = document.querySelector("img")!;
    expect(picture).toHaveAttribute("loading", "lazy");
    expect(picture).toHaveAttribute("alt", "");
    expect(picture).toHaveAttribute("aria-hidden", "true");
    expect(screen.queryByRole("img")).toBeNull();
    expect(screen.getByText("Square")).toBeVisible();
  });

  it("shows the owner's light version in light and its dark one in dark", async () => {
    render(<ProviderBadge provider="pair" name="Pair" />);
    await loaded();
    expect(pictures(document).map((picture) => [picture.getAttribute("src"), picture.className.match(/theme-\w+-only/)?.[0]])).toEqual([
      ["/light.svg", "theme-light-only"],
      ["/dark.svg", "theme-dark-only"],
    ]);
    const [light, dark] = pictures(document);
    expect(light).toHaveStyle({ width: "14px" });
    expect(light!.style.translate).toBeFalsy();
    expect(dark).toHaveStyle({ width: "28px", translate: "2px -1px" });
  });

  it("gives a mark with one version the background it needs in both themes", async () => {
    render(
      <>
        <ProviderBadge provider="never" name="Dark" />
        <SourceBadge kind="codex" />
      </>,
    );
    await loaded();
    expect(screen.getByRole("img", { name: "Dark" })).toHaveAttribute("data-theme", "dark");
    const codex = screen.getByRole("img", { name: "Codex" });
    expect(codex).toHaveAttribute("data-theme", "light");
    expect(codex).not.toHaveClass("shadow-ring");
    expect(codex.lastElementChild).toHaveClass("absolute", "inset-0");
  });

  it("fills the tile with an app icon, cut at the tile's corners and under its edge", async () => {
    render(<ProviderBadge provider="app" name="App" size="lg" />);
    await loaded();
    const tile = screen.getByRole("img", { name: "App" });
    expect(tile).toHaveClass("overflow-hidden", "rounded-org");
    expect(pictures(tile)[0]).toHaveStyle({ width: "28px", height: "28px" });
    expect(tile.lastElementChild).toHaveClass("absolute", "inset-0");
  });

  it("carries an app icon's own background on to the tile's corners, in each version's color", async () => {
    render(
      <>
        <ProviderBadge provider="round" name="Round" />
        <ProviderBadge provider="app" name="App" />
      </>,
    );
    await loaded();
    const [light, dark] = pictures(screen.getByRole("img", { name: "Round" }));
    expect(light).toHaveStyle({ width: "20px", height: "20px", backgroundColor: "#ff6900" });
    expect(dark).toHaveStyle({ width: "20px", height: "20px", backgroundColor: "#fcfaf6" });
    expect(pictures(screen.getByRole("img", { name: "App" }))[0]!.style.backgroundColor).toBe("");
  });

  it("puts nothing of its own around a mark that stands alone: no ring, no background, no line over it, no corner cut", async () => {
    render(
      <>
        <ProviderBadge provider="alone" name="Icon" size="xl" />
        <ProviderBadge provider="clear" name="Symbol" size="xl" />
        <SourceBadge kind="lone" name="Source" size="xl" />
      </>,
    );
    await loaded();
    for (const [name, side] of [
      ["Icon", "40px"],
      ["Symbol", "60px"],
      ["Source", "40px"],
    ] as const) {
      const tile = screen.getByRole("img", { name });
      expect(tile).toHaveClass("size-40", "contain-layout");
      for (const own of ["shadow-ring", "bg-raised", "overflow-hidden"]) expect(tile, name).not.toHaveClass(own);
      expect(tile.children).toHaveLength(1);
      expect(pictures(tile)[0]).toHaveStyle({ width: side, height: side });
    }
  });

  it.each([
    ["md", "gap-8"],
    ["xl", "gap-12"],
  ] as const)("leaves the space around a mark free between a %s tile and the name beside it", (size, gap) => {
    render(
      <>
        <ProviderBadge provider="clear" name="Symbol" size={size} withName />
        <SourceBadge kind="lone" name="Source" size={size} withName />
      </>,
    );
    for (const name of ["Symbol", "Source"]) expect(screen.getByText(name).parentElement).toHaveClass(gap);
  });

  it("gives a mark that stands alone a background in forced colors and in print only, where a dark one would vanish", async () => {
    render(<ProviderBadge provider="clear" name="Symbol" />);
    await loaded();
    const tile = screen.getByRole("img", { name: "Symbol" });
    expect(tile).toHaveClass("forced-colors:bg-raised", "print:bg-raised");
    expect(tile.getAttribute("style")).toMatch(/forced-color-adjust: none/);
  });

  it.each(Object.keys(KAESO_PROVIDER_BADGE_VARIANTS.size))("draws no mark smaller than its owner allows on a %s tile", async (name) => {
    const size = name as keyof typeof KAESO_PROVIDER_BADGE_VARIANTS.size;
    render(<ProviderBadge provider="small" name="Small" size={size} />);
    await loaded();
    const tile = screen.getByRole("img", { name: "Small" });
    const shown = size !== "sm" && size !== "md";
    expect(pictures(tile)).toHaveLength(shown ? 1 : 0);
    expect(tile.querySelectorAll("svg")).toHaveLength(shown ? 0 : 1);
  });

  it("draws an owner's site icon on the tiles below its minimum size", async () => {
    render(
      <>
        <ProviderBadge provider="own-icon" name="List" size="md" />
        <ProviderBadge provider="own-icon" name="Card" size="xl" />
      </>,
    );
    await loaded();
    const [small] = pictures(screen.getByRole("img", { name: "List" }));
    expect(small).toHaveAttribute("src", "/favicon.png");
    expect(small).toHaveStyle({ width: "12px", height: "14px" });
    expect(pictures(screen.getByRole("img", { name: "Card" }))[0]).toHaveAttribute("src", "/large.svg");
  });

  it("keeps the clear space an owner asks for on a page of its own, and Kaeso's icon where there is no room", async () => {
    render(
      <>
        <ProviderBadge provider="roomy" name="Page" size="page" />
        <ProviderBadge provider="roomy" name="List" size="xl" />
      </>,
    );
    await loaded();
    const page = screen.getByRole("img", { name: "Page" });
    expect(page).toHaveStyle({ width: "82px", height: "66px" });
    expect(page).toHaveClass("bg-mark-docker-model-runner-ground");
    expect(pictures(page)[0]).toHaveStyle({ height: "24px" });
    expect(pictures(screen.getByRole("img", { name: "List" }))).toHaveLength(0);
    expect(screen.getByRole("img", { name: "List" }).querySelectorAll("svg")).toHaveLength(1);
  });

  it("never leaves one provider's picture beside another's name", async () => {
    const { rerender } = render(<ProviderBadge provider="square" name="Square" />);
    await loaded();
    const before = document.querySelector("img");
    rerender(<ProviderBadge provider="small" name="Small" size="lg" />);
    expect(document.querySelector("img")).toHaveAttribute("src", "/small.svg");
    expect(document.querySelector("img")).not.toBe(before);
  });

  it("tries the next provider's mark after one that couldn't load", async () => {
    const { rerender } = render(<ProviderBadge provider="square" name="Square" size="lg" />);
    await loaded();
    fireEvent.error(document.querySelector("img")!);
    expect(document.querySelector("img")).toBeNull();
    rerender(<ProviderBadge provider="small" name="Small" size="lg" />);
    expect(document.querySelector("img")).toHaveAttribute("src", "/small.svg");
  });

  it("keeps a tile's background in forced colors and in print, where a dark mark on black would vanish", async () => {
    render(<ProviderBadge provider="square" name="Square" />);
    await loaded();
    expect(screen.getByRole("img", { name: "Square" }).getAttribute("style")).toMatch(/forced-color-adjust: none.*print-color-adjust: exact/);
  });

  it("shows Kaeso's icon when the picture can't load", async () => {
    render(<ProviderBadge provider="square" name="Square" />);
    await loaded();
    const tile = screen.getByRole("img", { name: "Square" });
    fireEvent.error(pictures(tile)[0]!);
    expect(pictures(tile)).toHaveLength(0);
    expect(tile.querySelectorAll("svg")).toHaveLength(1);
  });

  it("shows a maker's mark in a row about its model, and the provider's when that can't load", async () => {
    render(<ProviderBadge provider="square" name="Square" model="meta-llama/llama-4-maverick" />);
    await loaded();
    const tile = screen.getByRole("img", { name: "Meta model on Square" });
    expect(pictures(tile)[0]).toHaveAttribute("src", "/meta.svg");
    fireEvent.error(pictures(tile)[0]!);
    await loaded();
    expect(pictures(screen.getByRole("img", { name: "Square" }))[0]).toHaveAttribute("src", "/square.svg");
  });
});

describe("a site that shows no company's logo", () => {
  const tiles = (
    <>
      <ProviderBadge provider="square" name="Square" />
      <ProviderBadge provider="never" name="Chosen" mark="square" />
      <ProviderBadge provider="square" name="Square" model="llama-4-maverick" />
      <SourceBadge kind="gemini_cli" />
      <ClientButton client="chatgpt" aria-label="Add to ChatGPT" name="ChatGPT" />
    </>
  );

  it("draws the neutral icon at once where markOf answers null, asks for no file and still names the maker", async () => {
    brandMarks.mockClear();
    render(<ProviderMarksProvider markOf={() => null}>{tiles}</ProviderMarksProvider>);
    for (const name of ["Square", "Chosen", "Meta model on Square", "Gemini CLI"])
      expect(screen.getByRole("img", { name }).querySelector("svg")).not.toBeNull();
    await loaded();
    expect(pictures(document)).toEqual([]);
    expect(brandMarks).not.toHaveBeenCalled();
    expect(screen.getByRole("button", { name: "Add to ChatGPT" })).toHaveTextContent("ChatGPT");
  });

  it("shows every logo where markOf answers undefined, which is no opinion", async () => {
    render(<ProviderMarksProvider markOf={() => undefined}>{tiles}</ProviderMarksProvider>);
    await loaded();
    expect(pictures(document)).toHaveLength(5);
  });
});

describe("an owner's mark on a source and a client", () => {
  it("draws a client app's mark on a source's tile by the client's id", async () => {
    render(<SourceBadge kind="chatgpt" name="ChatGPT" />);
    await loaded();
    expect(pictures(screen.getByRole("img", { name: "ChatGPT" }))[0]).toHaveAttribute("src", "/square.svg");
  });

  it("draws a source's mark on the same tile as a provider's", async () => {
    render(<SourceBadge kind="gemini_cli" />);
    await loaded();
    expect(pictures(screen.getByRole("img", { name: "Gemini CLI" }))[0]).toHaveAttribute("src", "/square.svg");
  });

  it("gives a small source's mark the site icon its owner asks for", async () => {
    render(<SourceBadge kind="own-icon" size="md" />);
    await loaded();
    expect(pictures(screen.getByRole("img", { name: "own-icon" }))[0]).toHaveAttribute("src", "/favicon.png");
  });

  it("keeps the deprecated tables of drawings, empty, until the next minor release", () => {
    expect([CLIENT_MARKS, CLIENT_MARK_COLORS, SOURCE_MARK_LOOKS, VENDOR_MARKS]).toEqual([{}, {}, {}, {}]);
  });

  it("draws a client's logo alone in a round button, which its label and tooltip name", async () => {
    render(
      <TooltipProvider delay={0}>
        <Button size="sm" icon={<ClientLogo client="chatgpt" />} aria-label="Add to ChatGPT" />
      </TooltipProvider>,
    );
    const button = screen.getByRole("button", { name: "Add to ChatGPT" });
    expect(button).toHaveClass("rounded-pill", "size-32");
    await loaded();
    expect(pictures(button).map((picture) => picture.getAttribute("src"))).toEqual(["/square.svg"]);
    expect(button).toHaveTextContent(/^$/);
    await userEvent.hover(button);
    expect(await screen.findByRole("tooltip")).toHaveTextContent("Add to ChatGPT");
  });

  it("shows Kaeso's agent icon in the button when the logo can't load", async () => {
    render(<Button size="sm" icon={<ClientLogo client="chatgpt" />} aria-label="Add to ChatGPT" />);
    await loaded();
    const button = screen.getByRole("button", { name: "Add to ChatGPT" });
    fireEvent.error(pictures(button)[0]!);
    expect(pictures(button)).toHaveLength(0);
    expect(button.querySelectorAll("svg")).toHaveLength(1);
  });

  it("gives a client's logo with one version the background it needs", async () => {
    render(<ClientLogo client="claude" />);
    await loaded();
    expect(document.querySelector("[data-client=claude]")).toHaveAttribute("data-theme", "light");
    expect(document.querySelector("[data-client=claude]")).toHaveClass("bg-raised");
  });

  it("draws a client's logo with its clear space in the file as wide as the round button, so the drawing is as large as the others", async () => {
    render(
      <>
        <ClientLogo client={"lone" as ClientMark} />
        <ClientLogo client="chatgpt" />
      </>,
    );
    await loaded();
    const lone = document.querySelector("[data-client=lone]")!;
    expect(pictures(lone)[0]).toHaveStyle({ width: "34px", height: "34px" });
    for (const logo of [lone, document.querySelector("[data-client=chatgpt]")!])
      for (const own of ["shadow-ring", "bg-raised", "overflow-hidden"]) expect(logo).not.toHaveClass(own);
  });

  it("says which client has a logo, and none has on a site that shows no company's", () => {
    const Has = () => {
      const hasLogo = useHasClientLogo();
      return <p>{`${hasLogo("chatgpt")} ${hasLogo("cursor")}`}</p>;
    };
    render(
      <>
        <Has />
        <ProviderMarksProvider markOf={() => null}>
          <Has />
        </ProviderMarksProvider>
      </>,
    );
    expect([...document.querySelectorAll("p")].map((p) => p.textContent)).toEqual(["true false", "false false"]);
  });
});

describe("ClientButton, until the next minor release removes it", () => {
  it("shows the client's logo in an ordinary round button", async () => {
    const onClick = vi.fn();
    render(<ClientButton client="chatgpt" aria-label="Add to ChatGPT" name="ChatGPT" onClick={onClick} className="ml-8" data-force="hover" />);
    await loaded();
    const button = screen.getByRole("button", { name: "Add to ChatGPT" });
    expect(pictures(button)).toHaveLength(1);
    expect(button).toHaveTextContent(/^$/);
    expect(button).toHaveClass("size-32", "tap-target", "ml-8");
    expect(button).toHaveAttribute("data-client", "chatgpt");
    expect(button).toHaveAttribute("data-force", "hover");
    await userEvent.click(button);
    expect(onClick).toHaveBeenCalledExactlyOnceWith();
  });

  it("shows the client's name, or its label, where there is no logo", () => {
    render(
      <>
        <ClientButton client="cursor" aria-label="Add to Grok Build" name="Grok Build" />
        <ClientButton client="github-copilot" aria-label="Add to GitHub Copilot" />
      </>,
    );
    expect(screen.getByRole("button", { name: "Add to Grok Build" })).toHaveTextContent(/^Grok Build$/);
    expect(screen.getByRole("button", { name: "Add to GitHub Copilot" })).toHaveTextContent(/^Add to GitHub Copilot$/);
    expect(pictures(document)).toHaveLength(0);
  });
});
