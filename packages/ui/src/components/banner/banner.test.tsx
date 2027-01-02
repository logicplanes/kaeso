import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { TASO_BANNER_VARIANTS } from "@logicplanes/taso/banner";
import { PageHeader } from "../page-header/page-header.js";
import { KAESO_APP_FRAME_BODY_VARIANTS } from "../app-frame/app-frame.js";

describe("Banner", () => {
  it("full width shares the page's 24px side inset with the page header and a content page", () => {
    render(<PageHeader title="Request logs" />);
    const header = screen.getByRole("banner");
    expect(TASO_BANNER_VARIANTS.layout.full.classes).toContain("px-gutter");
    expect(header).toHaveClass("px-gutter");
    expect(KAESO_APP_FRAME_BODY_VARIANTS.padding.page.classes).toContain("px-gutter");
  });
});
