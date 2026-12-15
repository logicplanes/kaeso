import { icons } from "@logicplanes/kaeso-ui";
import { describe, expect, it } from "vitest";
import { pageIcon, pageLabel } from "./page-icon";

const ORG = "00000000-0000-4000-8000-000000000001";
const PROJECT = "00000000-0000-4000-8000-000000000002";

describe("pageIcon", () => {
  it("finds the icon the navigation shows beside the page", () => {
    expect(pageIcon(`/orgs/${ORG}`)).toBe(icons.overview);
    expect(pageIcon(`/orgs/${ORG}/members`)).toBe(icons.members);
    expect(pageIcon(`/orgs/${ORG}/projects`)).toBe(icons.project);
    expect(pageIcon(`/orgs/${ORG}/projects/${PROJECT}`)).toBe(icons.overview);
    expect(pageIcon(`/orgs/${ORG}/projects/${PROJECT}/logs/req_1`)).toBe(icons.requestLog);
    expect(pageIcon(`/orgs/${ORG}/projects/${PROJECT}/playground`)).toBe(icons.code);
    expect(pageIcon("/settings/account/appearance")).toBe(icons.themeSystem);
    expect(pageIcon("/settings/instance/updates")).toBe(icons.update);
    expect(pageIcon(`/settings/orgs/${ORG}/webhooks`)).toBe(icons.api);
    expect(pageIcon("/settings/about")).toBe(icons.info);
  });

  it("finds none for a page outside the navigation", () => {
    expect(pageIcon("/sign-in")).toBeUndefined();
    expect(pageIcon(`/orgs/${ORG}/nowhere`)).toBeUndefined();
    expect(pageIcon("/")).toBeUndefined();
  });
});

describe("pageIcon on a settings area's first page", () => {
  it("finds the icon of the page the area opens at", () => {
    expect(pageIcon("/settings/account")).toBe(icons.member);
    expect(pageIcon("/settings/instance")).toBeDefined();
    expect(pageIcon(`/settings/orgs/${ORG}`)).toBeDefined();
    expect(pageIcon("/settings/elsewhere")).toBeUndefined();
  });
});

describe("pageLabel", () => {
  it("names the page as the navigation does, and nothing outside it", () => {
    expect(pageLabel(`/orgs/${ORG}/projects/${PROJECT}/limits`)).toBe("Limits");
    expect(pageLabel("/settings/account/appearance")).toBe("Appearance");
    expect(pageLabel("/sign-in")).toBeUndefined();
  });
});
