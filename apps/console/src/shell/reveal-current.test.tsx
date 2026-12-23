import { useRef } from "react";
import { render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { useRevealCurrent } from "./reveal-current";

const TOP: Record<string, number> = { Profile: 100, Updates: 900 };

function Rows({ current }: { current: string | null }) {
  const list = useRef<HTMLDivElement>(null);
  useRevealCurrent(list);
  return (
    <div ref={list} data-testid="list">
      {Object.keys(TOP).map((name) => (
        <a key={name} href={`#${name}`} {...(name === current ? { "aria-current": "page" as const } : {})}>
          {name}
        </a>
      ))}
    </div>
  );
}

afterEach(() => void vi.restoreAllMocks());

describe("useRevealCurrent", () => {
  it("brings the current page's row into view when it becomes the current one, and leaves the list where the person scrolls it", async () => {
    vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
      const list = this.matches("[data-testid=list]");
      return new DOMRect(0, list ? 60 : (TOP[this.textContent ?? ""] ?? 0), 200, list ? 600 : 32);
    });
    const { rerender } = render(<Rows current={null} />);
    const list = screen.getByTestId("list");
    rerender(<Rows current="Profile" />);
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(list.scrollTop).toBe(0);
    rerender(<Rows current="Updates" />);
    await waitFor(() => expect(list.scrollTop).toBe(556));
    list.scrollTop = 20;
    rerender(<Rows current="Updates" />);
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(list.scrollTop).toBe(20);
  });
});
