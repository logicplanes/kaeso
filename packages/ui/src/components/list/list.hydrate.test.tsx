import type { ReactElement } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { act, render, screen } from "@testing-library/react";
import { renderToString } from "react-dom/server";
import { hydrateRoot } from "react-dom/client";
import { List } from "./list.js";
import { lazyModulesSettled } from "../../utils/lazy-module.js";
import { PhoneMarkup } from "../../utils/phone-markup.js";
import { screenOf } from "../../../test/phone.js";

const height = window.innerHeight;
const windowHeight = (value: number) => Object.defineProperty(window, "innerHeight", { configurable: true, value });
afterEach(() => {
  windowHeight(height);
  vi.restoreAllMocks();
});

describe("a long List rendered on a server", () => {
  it("hydrates in a window of another height, after another list on the page loaded the virtualizer", async () => {
    const many = Array.from({ length: 300 }, (_, i) => ({ id: `key-${i}`, title: `key-${i}` }));
    const list = <List aria-label="Keys" items={many} />;
    windowHeight(2400);
    const container = document.createElement("div");
    container.innerHTML = renderToString(list);
    document.body.append(container);

    windowHeight(600);
    render(<List aria-label="Other keys" items={many} />);
    await act(() => lazyModulesSettled());
    const onRecoverableError = vi.fn();
    const root = await act(async () => hydrateRoot(container, list, { onRecoverableError }));
    expect(onRecoverableError).not.toHaveBeenCalled();
    expect(screen.getByRole("grid", { name: "Keys" })).toHaveAttribute("aria-rowcount", "300");
    act(() => root.unmount());
    container.remove();
  });
});

describe("a List rendered on a server for a phone", () => {
  const people = <List aria-label="Members" items={[{ id: "ada", title: "Ada Okafor", subtitle: "owner@example.com", meta: "Admin", date: "31 Oct 2024" }]} />;
  const drawn = (list: ReactElement) => {
    const box = document.createElement("div");
    box.innerHTML = renderToString(list);
    return box;
  };
  const row = (box: ParentNode) => box.querySelector("[role=row]")!.innerHTML.replace(/ tabindex="-?\d"/g, "");

  it("has the rows a phone draws, and keeps them when the page takes over", async () => {
    screenOf({ width: 390, height: 844, touch: true });
    const phone = render(people);
    const onPhone = row(phone.container);
    phone.unmount();
    expect(row(drawn(people))).not.toBe(onPhone);

    const container = drawn(<PhoneMarkup>{people}</PhoneMarkup>);
    expect(row(container)).toBe(onPhone);
    document.body.append(container);
    const onRecoverableError = vi.fn();
    const root = await act(async () => hydrateRoot(container, <PhoneMarkup>{people}</PhoneMarkup>, { onRecoverableError }));
    expect(onRecoverableError).not.toHaveBeenCalled();
    expect(row(container)).toBe(onPhone);
    act(() => root.unmount());
    container.remove();
  });

  it("goes by the window once there is one", () => {
    screenOf({ width: 1440, height: 900 });
    const plain = render(people);
    const wide = row(plain.container);
    plain.unmount();
    expect(row(render(<PhoneMarkup>{people}</PhoneMarkup>).container)).toBe(wide);
  });
});
