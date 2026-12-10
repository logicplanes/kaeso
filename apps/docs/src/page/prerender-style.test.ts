import { describe, expect, it } from "vitest";
import { STYLE_ATTRIBUTE, restoreStyles } from "./prerender-style";

describe("the styles the build moved out of the page", () => {
  it("go back onto their elements as inline styles, and the attribute that carried them goes", () => {
    const root = document.createElement("div");
    root.innerHTML = `<nav ${STYLE_ATTRIBUTE}="--k-sidebar-width:248px"><div ${STYLE_ATTRIBUTE}="width:248px;overflow:scroll"></div></nav><p>Text</p>`;
    restoreStyles(root);
    const nav = root.querySelector<HTMLElement>("nav");
    const column = root.querySelector<HTMLElement>("nav > div");
    expect(nav?.style.getPropertyValue("--k-sidebar-width")).toBe("248px");
    expect(column?.style.width).toBe("248px");
    expect(column?.style.overflow).toBe("scroll");
    expect(root.querySelectorAll(`[${STYLE_ATTRIBUTE}]`)).toHaveLength(0);
    expect(root.querySelector("p")?.hasAttribute("style")).toBe(false);
  });
});
