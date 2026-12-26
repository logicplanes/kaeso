import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { renderToString } from "react-dom/server";
import { hydrateRoot } from "react-dom/client";
import { CodeBlock } from "./code-block.js";
import { highlightNow } from "./highlighter.js";

const highlights = vi.hoisted(() => new Set<Promise<unknown>>());
vi.mock("./highlighter.js", async (importOriginal) => {
  const actual = await importOriginal<typeof import("./highlighter.js")>();
  return {
    ...actual,
    highlight: (...args: Parameters<typeof actual.highlight>) => {
      const result = actual.highlight(...args);
      highlights.add(result);
      return result;
    },
  };
});
const highlighted = () =>
  act(async () => {
    await Promise.all(highlights);
  });

beforeEach(() => vi.useFakeTimers({ toFake: ["Date"] }));
afterEach(() => vi.useRealTimers());

const long = Array.from({ length: 30 }, (_, i) => `const line${i} = ${i};`).join("\n");

describe("CodeBlock", () => {
  it("fades long lines out at the edge it can still scroll to, and fades none when everything fits", () => {
    render(
      <CodeBlock code={'{ "error_message": "The server had an error while processing your request. Sorry about that!" }'} title="Metadata" copy={false} />,
    );
    const region = screen.getByRole("group", { name: "Metadata code" });
    expect(region).toHaveClass("overflow-x-auto", "scroll-fade-x", "py-16");
    expect(region.querySelector("code > span")).toHaveClass("px-16");
    expect(region.style.getPropertyValue("--scroll-area-overflow-x-end")).toBe("");
    Object.defineProperty(region, "scrollWidth", { configurable: true, value: 765 });
    Object.defineProperty(region, "clientWidth", { configurable: true, value: 271 });
    region.scrollLeft = 0;
    fireEvent.scroll(region);
    expect(region.style.getPropertyValue("--scroll-area-overflow-x-start")).toBe("");
    expect(region.style.getPropertyValue("--scroll-area-overflow-x-end")).toBe("494px");
    region.scrollLeft = 494;
    fireEvent.scroll(region);
    expect(region.style.getPropertyValue("--scroll-area-overflow-x-start")).toBe("494px");
    expect(region.style.getPropertyValue("--scroll-area-overflow-x-end")).toBe("");
  });

  it("highlights code once the highlighter loads", async () => {
    const { container } = render(<CodeBlock code={'const key = "sk-kso";\n'} title="client.ts" lineNumbers highlightLines={[1]} />);
    expect(screen.getByText("client.ts")).toBeInTheDocument();
    expect(container.querySelector(".bg-fill-2")).not.toBeNull();
    expect(screen.getByText('const key = "sk-kso";')).toBeInTheDocument();
    await highlighted();
    expect(screen.getByText('"sk-kso"')).toHaveClass("text-code-string");
    expect(screen.getByText("const")).toHaveClass("text-code-keyword");
    expect(screen.getByText("key")).not.toHaveAttribute("class");
    expect(container.querySelector("[style]")).toBeNull();
  });

  it("draws code in colour on its first frame once its language has loaded", async () => {
    const first = render(<CodeBlock code={'const first = "one";'} />);
    await highlighted();
    first.unmount();
    render(<CodeBlock code={'const second = "two";'} />);
    expect(screen.getByText('"two"')).toHaveClass("text-code-string");
    expect(screen.getByText("const")).toHaveClass("text-code-keyword");
  });

  it("hydrates a server-drawn block without a mismatch when its language has already loaded", async () => {
    const first = render(<CodeBlock code={'const first = "one";'} />);
    await highlighted();
    first.unmount();
    const block = <CodeBlock code={'const second = "two";'} />;
    const container = document.createElement("div");
    container.innerHTML = renderToString(block);
    document.body.append(container);
    const onRecoverableError = vi.fn();
    const root = await act(async () => hydrateRoot(container, block, { onRecoverableError }));
    expect(onRecoverableError).not.toHaveBeenCalled();
    expect(within(container).getByText('"two"')).toHaveClass("text-code-string");
    act(() => root.unmount());
    container.remove();
  });

  describe("with tabs", () => {
    const curl = { label: "curl", code: "curl https://kaeso.example.com/v1/models -H 'Accept: application/json'", lang: "bash" } as const;
    const idle: (() => void)[] = [];
    const colours = () => [...screen.getByRole("tabpanel").querySelectorAll("[class*=text-code-]")].map((el) => el.textContent);
    beforeEach(() => {
      idle.length = 0;
      vi.stubGlobal("requestIdleCallback", (run: () => void) => idle.push(run));
      vi.stubGlobal("cancelIdleCallback", () => undefined);
    });
    afterEach(() => {
      cleanup();
      vi.unstubAllGlobals();
    });

    it.each([
      ["the page is idle", "kotlin", () => idle.forEach((run) => run())],
      ["the pointer reaches the tabs", "swift", () => fireEvent.pointerEnter(screen.getByRole("tablist"))],
      ["the focus reaches the tabs", "php", () => act(() => screen.getByRole("tab", { name: "curl" }).focus())],
    ] as const)(
      "readies the other tabs when %s, so a press draws one in colour at once",
      async (_, lang, near) => {
        render(<CodeBlock tabs={[curl, { label: "App", code: '"kaeso"', lang }]} />);
        await highlighted();
        near();
        await vi.waitFor(() => expect(highlightNow('"kaeso"', lang)?.whole).toBe(true), 15_000);
        fireEvent.click(screen.getByRole("tab", { name: "App" }));
        expect(colours().join("")).toBe('"kaeso"');
        fireEvent.click(screen.getByRole("tab", { name: "curl" }));
        expect(colours()).toContain("curl");
      },
      20_000,
    );

    it("loads no language of a tab nobody opened before the page is idle", async () => {
      render(<CodeBlock tabs={[curl, { label: "App", code: "x = 1", lang: "ruby" }]} />);
      await highlighted();
      expect(highlightNow("x = 1", "ruby")).toBeUndefined();
    });

    it("ends on the last tab when they are pressed quickly one after another", async () => {
      const tabs = [curl, { label: "Java", code: 'String a = "one";', lang: "java" }, { label: "C#", code: 'string b = "two";', lang: "csharp" }] as const;
      render(<CodeBlock tabs={[...tabs]} />);
      const press = (...names: string[]) => names.forEach((name) => fireEvent.click(screen.getByRole("tab", { name })));
      press("Java", "C#", "curl", "Java");
      await highlighted();
      expect(screen.getByRole("tabpanel", { name: "Java" })).toHaveTextContent('String a = "one";');
      expect(colours()).toContain('"one"');
      idle.forEach((run) => run());
      await vi.waitFor(() => expect(highlightNow(tabs[2].code, "csharp")?.whole).toBe(true), 15_000);
      press("curl", "Java", "curl", "C#");
      expect(screen.getByRole("tabpanel", { name: "C#" })).toHaveTextContent('string b = "two";');
      expect(colours()).toContain('"two"');
    }, 20_000);

    const lines = (count: number) => Array.from({ length: count }, (_, i) => `line ${i + 1}`).join("\n");
    const block = (...counts: number[]) => <CodeBlock collapseAfter={0} tabs={counts.map((n) => ({ label: `${n}`, code: lines(n), lang: "text" }))} />;
    const open = (count: number) => fireEvent.click(screen.getByRole("tab", { name: `${count}` }));
    const height = () => {
      const pre = screen.getByRole("tabpanel").querySelector("pre")!;
      return Math.max(pre.querySelectorAll("code > span").length, pre.querySelector(":scope > [aria-hidden]")?.textContent?.split("\n").length ?? 0);
    };

    it("is as tall as its tallest tab from the start, so nothing below moves when the tab changes", () => {
      render(block(13, 14, 7));
      const heights = [13, 14, 7, 13].map((n) => (open(n), height()));
      expect([...new Set(heights)]).toEqual([14]);
      expect(screen.getByRole("tabpanel").querySelector("code")).toHaveTextContent("line 13");
    });

    it("starts at the height of a tab much shorter than the others, then grows once and never shrinks", () => {
      render(block(4, 8, 14));
      expect(height()).toBe(4);
      expect([8, 4, 14, 4].map((n) => (open(n), height()))).toEqual([14, 14, 14, 14]);
    });

    it("gives a very long tab its height only while it is shown", () => {
      render(block(12, 200, 10));
      expect(height()).toBe(12);
      expect([200, 10, 12].map((n) => (open(n), height()))).toEqual([200, 12, 12]);
    });

    it("leaves the others their height beside a very long tab that is folded", () => {
      render(<CodeBlock tabs={[16, 200, 4].map((n) => ({ label: `${n}`, code: lines(n), lang: "text" }))} />);
      expect(height()).toBe(16);
      expect([200, 4, 16].map((n) => (open(n), height()))).toEqual([24, 16, 16]);
    });

    it("lets go of the height when its code changes to shorter code", () => {
      const { rerender } = render(block(4, 13));
      open(13);
      rerender(block(4, 5));
      expect(height()).toBe(5);
    });
  });

  it("switches between tabs", async () => {
    const { container } = render(
      <CodeBlock
        tabs={[
          { label: "Python", code: "print('hi')", lang: "python" },
          { label: "curl", code: "curl https://kaeso.app", lang: "bash" },
        ]}
      />,
    );
    await userEvent.click(screen.getByRole("tab", { name: "curl" }));
    expect(container.querySelector("code")).toHaveTextContent("curl https://kaeso.app");
    await highlighted();
    expect(container.querySelector("code")).toHaveTextContent("curl https://kaeso.app");
    expect(within(screen.getByRole("tabpanel", { name: "curl" })).getByText("curl")).not.toHaveTextContent("https");
  });

  it("opens on the tab it is told, reports a choice, and keeps its own when it lacks the label", async () => {
    const tabs = [
      { label: "curl", code: "curl https://kaeso.example.com", lang: "bash" as const },
      { label: "Python", code: "print('hi')", lang: "python" as const },
    ];
    const chosen: string[] = [];
    const { rerender } = render(<CodeBlock tabs={tabs} tab="Python" onTabChange={(label) => chosen.push(label)} />);
    expect(screen.getByRole("tab", { name: "Python" })).toHaveAttribute("aria-selected", "true");
    expect(screen.getByRole("tabpanel", { name: "Python" })).toHaveTextContent("print('hi')");
    await userEvent.click(screen.getByRole("tab", { name: "curl" }));
    expect(chosen).toEqual(["curl"]);
    rerender(<CodeBlock tabs={tabs} tab="curl" onTabChange={(label) => chosen.push(label)} />);
    expect(screen.getByRole("tabpanel", { name: "curl" })).toHaveTextContent("curl https://kaeso.example.com");
    rerender(<CodeBlock tabs={tabs} tab="TypeScript" />);
    expect(screen.getByRole("tab", { name: "curl" })).toHaveAttribute("aria-selected", "true");
  });

  it("moves between tabs with the arrow keys and names the code by its tab", async () => {
    render(
      <CodeBlock
        tabs={[
          { label: "Python", code: "print('hi')", lang: "python" },
          { label: "curl", code: "curl https://kaeso.app", lang: "bash" },
        ]}
      />,
    );
    const python = screen.getByRole("tab", { name: "Python" });
    const curl = screen.getByRole("tab", { name: "curl" });
    expect(python).toHaveAttribute("tabindex", "0");
    expect(curl).toHaveAttribute("tabindex", "-1");
    expect(screen.getByRole("tabpanel", { name: "Python" })).toHaveTextContent("print('hi')");
    expect(python).toHaveAttribute("aria-controls", screen.getByRole("tabpanel").id);
    python.focus();
    await userEvent.keyboard("{ArrowRight}");
    expect(curl).toHaveFocus();
    await userEvent.keyboard("{Enter}");
    expect(curl).toHaveAttribute("aria-selected", "true");
    expect(screen.getByRole("tabpanel", { name: "curl" })).toHaveTextContent("curl https://kaeso.app");
  });

  it("collapses long code and expands on request", async () => {
    const line = (text: string) => screen.queryByText((_, el) => el?.parentElement?.tagName === "CODE" && el.textContent === text);
    render(<CodeBlock code={long} lang="text" wrap surface="plain" copy={false} />);
    expect(line("const line29 = 29;")).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: "Show all 30 lines" }));
    expect(line("const line29 = 29;")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Show less" }));
    expect(line("const line29 = 29;")).toBeNull();
  });

  it("hangs a wrapped line from its own indent, and copies the code as written", () => {
    const code = '{\n    "message": "You need the right `models.manage` in this project; ask one of its admins for it."\n}';
    const { container } = render(<CodeBlock code={code} lang="text" wrap copy={false} />);
    const row = container.querySelectorAll("code > span")[1] as HTMLElement;
    const [indent, body] = [...row.children] as HTMLElement[];
    expect(indent).toHaveClass("shrink-0", "whitespace-pre");
    expect(indent?.textContent).toBe("    ");
    expect(body).toHaveClass("flex-1", "pl-16", "-indent-16");
    expect(body?.textContent?.startsWith('"message"')).toBe(true);
    expect(row.textContent).toBe(code.split("\n")[1]);
  });

  it("wraps long lines on phones or at every width when asked, indenting the part that wraps", () => {
    const line = 'curl https://kaeso.example.com/v1/responses -H "Authorization: Bearer $KAESO_API_KEY"';
    const { container, rerender } = render(<CodeBlock code={line} lang="text" wrap="phone" copy={false} />);
    const row = () => container.querySelector("code > span") as HTMLElement;
    expect(container.querySelector("code")).toHaveClass("sm:min-w-max");
    expect(container.querySelector("code")).not.toHaveClass("min-w-max");
    expect(row()).toHaveClass("max-sm:whitespace-pre-wrap", "max-sm:wrap-anywhere");
    expect(row().lastElementChild).toHaveClass("max-sm:flex-1", "max-sm:pl-16", "max-sm:-indent-16");
    rerender(<CodeBlock code={line} lang="text" wrap copy={false} />);
    expect(row()).toHaveClass("whitespace-pre-wrap");
    expect(row()).not.toHaveClass("max-sm:whitespace-pre-wrap");
    expect(row().lastElementChild).toHaveClass("flex-1", "pl-16", "-indent-16");
    rerender(<CodeBlock code={line} lang="text" copy={false} />);
    expect(container.querySelector("code")).toHaveClass("min-w-max");
  });

  it.each([
    ["plain", "text"],
    ["highlighted", "bash"],
  ] as const)("breaks a wrapped %s line only between words, never inside a flag or an identifier", async (_, lang) => {
    const line = "docker compose up -d --wait --force-recreate kaeso_gateway";
    const { container } = render(<CodeBlock code={line} lang={lang} wrap copy={false} />);
    await highlighted();
    const body = container.querySelector("code > span")!.lastElementChild as HTMLElement;
    const words = [...body.children] as HTMLElement[];
    expect(words.map((w) => w.textContent)).toEqual(["docker", "compose", "up", "-d", "--wait", "--force-recreate", "kaeso_gateway"]);
    for (const word of words) expect(word).toHaveClass("inline-block", "max-w-full", "wrap-anywhere", "indent-0");
    expect(body.textContent).toBe(line);
    if (lang === "bash") expect(container.querySelector(".text-code-keyword, .text-code-function, .text-code-string, .text-code-variable")).not.toBeNull();
  });

  it("keeps the code clear of the copy button on touch screens, where the button always shows", () => {
    const { rerender } = render(<CodeBlock code="echo KAESO_MAIL_TRANSPORT=log >> .env" lang="bash" />);
    expect(screen.getByRole("button", { name: "Copy code" })).toBeInTheDocument();
    expect(screen.getByRole("group", { name: "Code" })).toHaveClass("coarse:mr-40");
    rerender(<CodeBlock code="echo KAESO_MAIL_TRANSPORT=log >> .env" lang="bash" copy={false} />);
    expect(screen.queryByRole("button", { name: "Copy code" })).toBeNull();
    expect(screen.getByRole("group", { name: "Code" })).not.toHaveClass("coarse:mr-40");
  });

  it("keeps empty lines and shows everything when collapsing is off", () => {
    render(<CodeBlock code={"a\n\nb"} lang="text" collapseAfter={0} />);
    expect(screen.getByText("a")).toBeInTheDocument();
    expect(screen.getByText("b")).toBeInTheDocument();
  });

  it("tints added and removed lines of a diff, but not its file headers", () => {
    render(<CodeBlock code={"--- a.json\n+++ b.json\n  same\n- old\n+ new"} lang="diff" copy={false} />);
    const rows = [...screen.getByRole("group", { name: "Code" }).querySelectorAll("code > span")];
    expect(rows.map((r) => (r.classList.contains("bg-diff-added") ? "+" : r.classList.contains("bg-diff-removed") ? "-" : " "))).toEqual([
      " ",
      " ",
      " ",
      "-",
      "+",
    ]);
  });

  it("marks the chosen tab apart from a hovered one, and keeps copy in the header", () => {
    render(
      <CodeBlock
        tabs={[
          { label: "Python", code: "print('hi')", lang: "python" },
          { label: "curl", code: "curl https://kaeso.example.com", lang: "bash" },
        ]}
      />,
    );
    expect(screen.getByRole("tab", { name: "Python" })).toHaveClass("segment-indicator-raised", "shadow-segment", "text-fg", "tap-target");
    expect(screen.getByRole("tab", { name: "curl" })).toHaveClass("text-fg-secondary", "hover:text-fg");
    expect(screen.getByRole("tab", { name: "curl" })).not.toHaveClass("segment-indicator-raised");
    const copy = screen.getByRole("button", { name: "Copy code" });
    expect(copy.closest(".hairline-b-strong")).not.toBeNull();
    expect(copy.closest(".opacity-0")).toBeNull();
  });

  it("keeps tab labels on one line in a tab bar that scrolls sideways, and names the chosen tab's file", async () => {
    render(
      <CodeBlock
        tabs={[
          { label: "Claude Code", code: '{"env": {}}', lang: "json", title: "~/.claude/settings.json" },
          { label: "Grok Build", code: "{}", lang: "json", title: ".cursor/mcp.json" },
          { label: "OpenCode", code: "{}", lang: "json" },
        ]}
      />,
    );
    const list = screen.getByRole("tablist");
    expect(list).toHaveClass("min-w-0", "overflow-x-auto");
    for (const tab of screen.getAllByRole("tab")) expect(tab).toHaveClass("shrink-0", "whitespace-nowrap");
    expect(screen.getByText("~/.claude/settings.json")).toHaveClass("truncate");
    await userEvent.click(screen.getByRole("tab", { name: "Grok Build" }));
    expect(screen.getByText(".cursor/mcp.json")).toBeInTheDocument();
    expect(screen.queryByText("~/.claude/settings.json")).toBeNull();
    await userEvent.click(screen.getByRole("tab", { name: "OpenCode" }));
    expect(screen.queryByText(".cursor/mcp.json")).toBeNull();
  });

  it("breaks a wrapped word too long for its line after its separators, and copies it whole", () => {
    const { container } = render(<CodeBlock code="curl https://kaeso.example.com/v1/responses" lang="bash" wrap />);
    const url = [...container.querySelectorAll("code span.inline-block")].find((w) => w.textContent === "https://kaeso.example.com/v1/responses");
    expect(url?.querySelectorAll("wbr")).toHaveLength(5);
    expect(screen.getByRole("button", { name: "Copy code" })).toBeInTheDocument();
  });

  it("sizes line numbers by the largest one and keeps a highlighted line's number and comment legible", async () => {
    const code = Array.from({ length: 1002 }, (_, i) => `// line ${i + 1}`).join("\n");
    const { container } = render(<CodeBlock code={code} lang="ts" lineNumbers highlightLines={[2]} collapseAfter={4} />);
    await highlighted();
    const numbers = [...container.querySelectorAll("code > span > span:first-child")];
    expect(numbers[0]).toHaveClass("w-32", "text-fg-tertiary");
    expect(numbers[1]).toHaveClass("w-32", "text-fg-secondary");
    expect(container.querySelector("code > span:nth-child(2) .text-code-comment")).toHaveTextContent("// line 2");
    expect(container.querySelector("pre")).toHaveClass("scroll-fade-y");
    expect(screen.getByRole("button", { name: "Show all 1002 lines" })).toHaveClass("tap-target");
  });

  it("hangs the collapse toggle from the code's edge and says whether the block is open", () => {
    const code = Array.from({ length: 30 }, (_, i) => `line ${i + 1}`).join("\n");
    render(<CodeBlock code={code} lang="text" collapseAfter={4} />);
    const toggle = screen.getByRole("button", { name: "Show all 30 lines" });
    expect(toggle).toHaveAttribute("aria-expanded", "false");
    expect(toggle.parentElement).toHaveClass("px-6");
    expect(toggle.parentElement).not.toHaveClass("justify-center");
    fireEvent.click(toggle);
    expect(screen.getByRole("button", { name: "Show less" })).toHaveAttribute("aria-expanded", "true");
    expect(screen.getByRole("button", { name: "Show less" }).querySelector(".rotate-180")).not.toBeNull();
  });

  it("highlights every language it is given, and shows an unknown one plain", async () => {
    const { container, rerender } = render(<CodeBlock code={"fn main() {}"} lang="rust" copy={false} />);
    await highlighted();
    expect(screen.getByText("fn")).toHaveClass("text-code-keyword");
    expect(screen.getByText("main")).toHaveClass("text-code-function");
    rerender(<CodeBlock code={"kaeso.example.com {\n  reverse_proxy gateway:8080\n}"} lang={"caddyfile" as never} copy={false} />);
    await highlighted();
    expect(container.querySelector("[class*=text-code-]")).toBeNull();
    expect(container.querySelector("code")).toHaveTextContent("reverse_proxy gateway:8080");
  });

  it("shows Windows line endings as lines, copies them as plain newlines, and keeps tabs", async () => {
    const user = userEvent.setup();
    const writeText = vi.fn(() => Promise.resolve());
    Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText } });
    const { container } = render(<CodeBlock code={"package main\r\n\r\nfunc main() {\r\n\treturn\r\n}\r\n"} lang="go" />);
    await highlighted();
    const rows = [...container.querySelectorAll("code > span")].map((r) => r.textContent);
    expect(rows).toEqual(["package main", " ", "func main() {", "\treturn", "}"]);
    expect(screen.getByText("func")).toHaveClass("text-code-keyword");
    await user.click(screen.getByRole("button", { name: "Copy code" }));
    expect(writeText).toHaveBeenCalledWith("package main\n\nfunc main() {\n\treturn\n}");
  });

  it("shows nothing but an empty line for empty code", async () => {
    const { container } = render(<CodeBlock code="" lang="ts" copy={false} />);
    await highlighted();
    expect(container.querySelectorAll("code > span")).toHaveLength(1);
    expect(container.querySelector("code")?.textContent).toBe(" ");
  });

  it("names its code after a long title, which ends in an ellipsis with the whole title on hover", () => {
    render(<CodeBlock title="deploy/kaeso/production/eu-west-1/gateway/compose.override.yaml" lang="yaml" code="services:" />);
    expect(screen.getByText("deploy/kaeso/production/eu-west-1/gateway/compose.override.yaml")).toHaveClass("truncate");
    expect(screen.getByRole("group", { name: "deploy/kaeso/production/eu-west-1/gateway/compose.override.yaml code" })).toHaveAttribute("tabindex", "0");
  });
});
