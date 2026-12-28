import { describe, expect, it } from "vitest";
import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { ProviderMarksProvider } from "../../utils/provider-marks.js";
import { ModelPicker } from "../playground/model-picker.js";
import { KAESO_PROVIDER_BADGE_VARIANTS, ModelLabel, ProviderBadge } from "./identity.js";
import { brandMarks } from "./brands.js";
import { lazyModulesSettled } from "../../utils/lazy-module.js";
import { ProviderPicker } from "./provider-picker.js";

const DOCKER = "docker-model-runner";
const NAME = "Docker Model Runner";
const mark = brandMarks().provider[DOCKER];
const symbols = (root: ParentNode) => [...root.querySelectorAll("img")].filter((img) => [mark?.image, mark?.dark].includes(img.src));
const loaded = () => act(() => lazyModulesSettled());
// The symbol's own proportions: 1251.74 by 754.66 units.
const RATIO = 1251.74 / 754.66;

// Docker's guidelines ask for a symbol at least 24px tall with half its width clear on every side. No square tile has that
// room, so lists, pickers and tables show the provider icon on purpose; see BRAND_ASSETS.md.
describe.skipIf(!mark)("Docker's symbol", () => {
  it("has half its width clear on every side inside its tile's border, at 24px tall", async () => {
    render(<ProviderBadge provider={DOCKER} name={NAME} size="page" />);
    await loaded();
    const tile = screen.getByRole("img", { name: NAME });
    expect(symbols(tile)).toHaveLength(2);
    for (const symbol of symbols(tile)) expect(symbol).toHaveStyle({ height: "24px" });
    const height = 24;
    const width = height * RATIO;
    const border = 1;
    expect(tile).toHaveClass("shadow-ring", "shrink-0", "items-center", "justify-center");
    expect((parseFloat(tile.style.width) - width) / 2 - border).toBeGreaterThanOrEqual(width / 2);
    expect((parseFloat(tile.style.height) - height) / 2 - border).toBeGreaterThanOrEqual(width / 2);
  });

  it("stands on an opaque background Docker approves, never on the tile's own", async () => {
    render(<ProviderBadge provider={DOCKER} name={NAME} size="page" />);
    await loaded();
    const tile = screen.getByRole("img", { name: NAME });
    expect(tile).toHaveClass(`bg-mark-${DOCKER}-ground`);
    expect(tile).not.toHaveClass("bg-raised");
  });

  it.each(Object.keys(KAESO_PROVIDER_BADGE_VARIANTS.size).filter((size) => size !== "page"))("gives way to the provider icon in a %s tile", async (size) => {
    render(<ProviderBadge provider={DOCKER} name={NAME} size={size as keyof typeof KAESO_PROVIDER_BADGE_VARIANTS.size} />);
    await loaded();
    const tile = screen.getByRole("img", { name: NAME });
    expect(symbols(tile)).toHaveLength(0);
    expect(tile).toHaveClass("text-fg-secondary", "bg-raised");
    expect(tile.querySelectorAll("svg")).toHaveLength(1);
  });

  it("is never drawn in a model's row or a picker, for a provider that runs it too", async () => {
    const user = userEvent.setup();
    const providers = [
      { id: DOCKER, name: NAME },
      { id: "build-02", name: "Build server" },
    ];
    const models = [{ value: "m-gemma", provider: "build-02", model: "ai/gemma4" }];
    render(
      <ProviderMarksProvider markOf={(id) => (id === "build-02" ? DOCKER : undefined)}>
        <ModelLabel provider="build-02" providerName="Build server" model="ai/gemma4" />
        <ProviderPicker providers={providers} aria-label="List" />
        <ProviderPicker providers={providers} appearance="grid" aria-label="Grid" />
        <ProviderPicker providers={providers} appearance="select" aria-label="Pill" value="build-02" />
        <ModelPicker
          multiple
          wholeProviders
          fullWidth
          appearance="default"
          label="Counts requests to"
          providers={providers}
          options={models}
          value={{ providers: [DOCKER], models: ["m-gemma"] }}
          onValueChange={() => undefined}
        />
        <ModelPicker options={models.map((m) => ({ value: m.model, provider: m.provider }))} providers={providers} value="ai/gemma4" />
      </ProviderMarksProvider>,
    );
    await loaded();
    expect(symbols(document)).toHaveLength(0);
    for (const button of screen.getAllByRole("button", { name: /Counts requests to|Build server|gemma4/ })) {
      await user.click(button);
      expect(await screen.findAllByRole("option")).not.toHaveLength(0);
      expect(symbols(document)).toHaveLength(0);
      await user.keyboard("{Escape}");
    }
  });
});
