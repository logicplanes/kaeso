import { expect, it, vi } from "vitest";
import { act, render, screen } from "@testing-library/react";
import { ClientButton } from "./client-button.js";
import { ProviderBadge } from "./identity.js";
import { OWN_ICONS } from "./own-drawings.js";
import { SourceBadge } from "./source-badge.js";
import { lazyModulesSettled } from "../../utils/lazy-module.js";

vi.mock("./brand-keys.js", () => ({
  BRAND_ROOMS: { "provider square": { width: 82, height: 66 } },
  BRAND_KEYS: { provider: " square ", maker: " meta qianfan ", client: " claude ", source: " codex " },
}));
vi.mock("./brands.js", () => {
  throw new Error("Failed to fetch dynamically imported module: http://example.com/brands.js");
});

it("has the room an owner asks for from the first frame, so nothing below it moves", () => {
  render(<ProviderBadge provider="square" name="Square" size="page" />);
  const tile = screen.getByRole("img", { name: "Square" });
  expect(tile).toBeEmptyDOMElement();
  expect(tile).toHaveStyle({ width: "82px", height: "66px" });
});

it("keeps the maker's name beside Kaeso's own icon for it", async () => {
  render(<ProviderBadge provider="square" name="Square" model="baidu/ernie-5" />);
  await act(() => lazyModulesSettled());
  expect(screen.getByRole("img", { name: "Baidu model on Square" }).querySelector("path")).toHaveAttribute("d", OWN_ICONS.qianfan!.d);
});

it("keeps a mark's place while it loads, and shows Kaeso's icons and every name when it can't", async () => {
  render(
    <>
      <ProviderBadge provider="square" name="Square" />
      <ProviderBadge provider="amazon-bedrock" name="Amazon Bedrock" model="us.meta.llama4-maverick-17b-instruct-v1:0" />
      <SourceBadge kind="codex" />
      <ClientButton client="claude" aria-label="Add to Claude" name="Claude" />
    </>,
  );
  expect(screen.getByRole("img", { name: "Meta model on Amazon Bedrock" })).toBeEmptyDOMElement();
  const place = screen.getByRole("button", { name: "Add to Claude" }).querySelector("[aria-hidden]");
  expect(place).toHaveClass("size-20");
  expect(place).toBeEmptyDOMElement();
  await act(() => lazyModulesSettled());
  expect(screen.getByRole("img", { name: "Square" }).querySelectorAll("svg")).toHaveLength(1);
  expect(screen.getByRole("img", { name: "Amazon Bedrock" }).querySelector("path")).toHaveAttribute("d", OWN_ICONS["amazon-bedrock"]!.d);
  expect(screen.getByRole("img", { name: "Codex" }).querySelectorAll("svg")).toHaveLength(1);
  expect(screen.getByRole("button", { name: "Add to Claude" }).querySelector("[aria-hidden]")).toBeNull();
});
