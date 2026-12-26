import { afterEach, describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import { Figure } from "./figure.js";

describe("Figure", () => {
  it("shows its content in a named region with the caption under it", () => {
    render(
      <Figure label="Diagram: route of a request" caption="Route of a request">
        <img src="/route.svg" alt="Route of a request: app, Kaeso, provider" />
      </Figure>,
    );
    const figure = screen.getByRole("figure");
    const region = screen.getByRole("region", { name: "Diagram: route of a request" });
    expect(figure).toContainElement(region);
    expect(region).toContainElement(screen.getByRole("img", { name: "Route of a request: app, Kaeso, provider" }));
    expect(figure.querySelector("figcaption")).toHaveTextContent("Route of a request");
  });

  it("is one plate with its caption at the foot, under a hairline and hung from the left edge", () => {
    render(
      <Figure label="Diagram: route of a request" caption="Route of a request">
        <span>Drawing</span>
      </Figure>,
    );
    const figure = screen.getByRole("figure");
    expect(figure).toHaveClass("rounded-group", "bg-fill-1");
    const caption = figure.querySelector("figcaption");
    expect(caption).toHaveClass("hairline-t-strong", "px-16");
    expect(caption).not.toHaveClass("text-center");
  });

  it("leaves the caption out when none is given and keeps layout classes on the figure", () => {
    const { container } = render(
      <Figure label="Diagram" surface="plain" className="mt-16">
        <span>Drawing</span>
      </Figure>,
    );
    expect(container.querySelector("figcaption")).toBeNull();
    expect(container.firstElementChild).toHaveClass("mt-16");
  });

  afterEach(() => vi.restoreAllMocks());

  it("starts a figure wider than its column scrolled to the middle, so a top-down diagram shows its main path", () => {
    vi.spyOn(HTMLElement.prototype, "scrollWidth", "get").mockReturnValue(800);
    vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(300);
    render(
      <Figure label="Diagram: a wide one">
        <span>Drawing</span>
      </Figure>,
    );
    expect(screen.getByRole("region", { name: "Diagram: a wide one" }).scrollLeft).toBe(250);
  });

  it("starts a wide figure on the part it is about, as far as the edges allow", () => {
    vi.spyOn(HTMLElement.prototype, "scrollWidth", "get").mockReturnValue(800);
    vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(300);
    const { rerender } = render(
      <Figure label="Diagram: focused" focus={0.6}>
        <span>Drawing</span>
      </Figure>,
    );
    const region = () => screen.getByRole("region", { name: "Diagram: focused" });
    expect(region().scrollLeft).toBe(330);
    rerender(
      <Figure label="Diagram: focused" focus={0.1}>
        <span>Drawing</span>
      </Figure>,
    );
    expect(region().scrollLeft).toBe(0);
    rerender(
      <Figure label="Diagram: focused" focus={0.95}>
        <span>Drawing</span>
      </Figure>,
    );
    expect(region().scrollLeft).toBe(500);
  });

  it("shrinks a screenshot to its column instead of scrolling, and keeps its name", () => {
    render(
      <Figure label="Image: the API keys page" caption="The API keys page" fit="shrink">
        <img alt="The API keys page" src="keys.png" />
      </Figure>,
    );
    const figure = screen.getByRole("figure", { name: "Image: the API keys page" });
    expect(figure).toContainElement(screen.getByRole("img", { name: "The API keys page" }));
    expect(screen.queryByRole("region")).toBeNull();
    expect(figure.querySelector("figcaption")).toHaveTextContent("The API keys page");
  });
});
