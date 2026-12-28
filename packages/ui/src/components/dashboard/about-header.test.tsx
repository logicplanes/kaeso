import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { AboutHeader } from "./about-header.js";

describe("AboutHeader", () => {
  it("leads with the wordmark, then the tagline, the version named for screen readers, its line and badge, and the actions", () => {
    const { container } = render(
      <AboutHeader
        tagline="The open-source AI gateway you run yourself"
        versionLabel="Version"
        version="40.5.0-rc.1"
        badge={<span>Pre-release</span>}
        meta="Published 2 Dec 2026"
        actions={<button type="button">What's new in Kaeso</button>}
      />,
    );
    const head = container.firstElementChild as HTMLElement;
    expect(head.firstElementChild).toBe(screen.getByRole("img", { name: "Kaeso" }));
    expect(head).toHaveTextContent(/^The open-source AI gateway you run yourselfVersion 40\.5\.0-rc\.1Published 2 Dec 2026Pre-releaseWhat's new in Kaeso$/);
    expect(screen.getByText("Version").parentElement).toHaveClass("text-title-lg");
  });

  it("draws no picture or colour of its own besides the wordmark", () => {
    const { container } = render(<AboutHeader versionLabel="Version" version="40.5.0" />);
    expect(container.querySelectorAll("svg")).toHaveLength(1);
    expect(container.querySelector("[style]")).toBeNull();
  });

  it("draws the name alone until the version is known", () => {
    const { container } = render(<AboutHeader tagline="The open-source AI gateway you run yourself" versionLabel="Version" />);
    expect(container.firstElementChild).toHaveTextContent(/^The open-source AI gateway you run yourself$/);
  });

  it("leaves out the parts it isn't given and takes another name", () => {
    const { container } = render(<AboutHeader name="Acme" versionLabel="Version" version="1.0.0" />);
    expect(screen.getByRole("img", { name: "Acme" })).toBeInTheDocument();
    expect(container.firstElementChild).toHaveTextContent(/^Version 1\.0\.0$/);
    expect(screen.queryByRole("button")).not.toBeInTheDocument();
  });
});
