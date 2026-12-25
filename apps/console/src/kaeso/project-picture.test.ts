import { createElement, type ReactNode } from "react";
import { describe, expect, it, vi } from "vitest";
import { render, renderHook, waitFor } from "@testing-library/react";
import { QueryClientProvider } from "@tanstack/react-query";
import { SWATCHES } from "@logicplanes/kaeso-ui";
import { queryClient } from "~/query";
import { ORG, project as listed } from "~/test/fixtures";
import { on, page } from "~/test/network";
import { ProjectPicture, projectColors, useProjectColors } from "./project-picture";

vi.mock("./picture-swatch", () => ({ pictureSwatches: (url: string) => Promise.resolve(url.endsWith("/teal") ? [2, 5] : null) }));

const project = (id: string, created_at: string, avatar_url: string | null = null) => ({ id, created_at, avatar_url });
const a = project("proj_z", "2026-01-01T00:00:00Z");
const b = project("proj_y", "2026-02-01T00:00:00Z");
const c = project("proj_x", "2026-03-01T00:00:00Z");

describe("ProjectPicture", () => {
  it("stands empty in its place until its project is known", () => {
    const { container } = render(createElement(QueryClientProvider, { client: queryClient }, createElement(ProjectPicture, { org: ORG, project: undefined })));
    expect(container.firstElementChild).toHaveTextContent("?");
  });
});

describe("useProjectColors", () => {
  it("gives the colours out once for a list of projects, however many pictures ask", async () => {
    on("GET", "orgs/:org/projects", page([listed({ id: "proj_1" }), listed({ id: "proj_2" })]));
    const wrapper = ({ children }: { children: ReactNode }) => createElement(QueryClientProvider, { client: queryClient }, children);
    const { result } = renderHook(() => [useProjectColors(ORG), useProjectColors(ORG)] as const, { wrapper });
    await waitFor(() => expect(result.current[0].size).toBe(2));
    expect(result.current[0]).toBe(result.current[1]);
  });
});

describe("projectColors", () => {
  it("gives projects the swatches in the order they were created, whatever order the list arrives in", () => {
    const colors = projectColors([c, a, b]);
    expect([...colors]).toEqual([
      ["proj_z", SWATCHES[0]],
      ["proj_y", SWATCHES[1]],
      ["proj_x", SWATCHES[2]],
    ]);
    expect(projectColors([b, c, a])).toEqual(colors);
  });

  it("keeps every colour when a project is created, and a lone project's when a second arrives", () => {
    expect(projectColors([a]).get("proj_z")).toBe(SWATCHES[0]);
    const before = projectColors([a, b]);
    const after = projectColors([a, b, project("proj_a", "2026-04-01T00:00:00Z")]);
    expect(after.get("proj_z")).toBe(before.get("proj_z"));
    expect(after.get("proj_y")).toBe(before.get("proj_y"));
    expect(after.get("proj_a")).toBe(SWATCHES[2]);
  });

  it("starts the swatches over after the tenth project", () => {
    const many = Array.from({ length: 12 }, (_, i) => project(`proj_${i}`, `2026-01-${String(i + 1).padStart(2, "0")}T00:00:00Z`));
    const colors = projectColors(many);
    expect(colors.get("proj_10")).toBe(SWATCHES[0]);
    expect(colors.get("proj_11")).toBe(SWATCHES[1]);
  });

  it("gives a project with a picture the free swatch nearest the picture's colour, and its place's swatch until the picture is measured", () => {
    const pictured = project("proj_y", "2026-02-01T00:00:00Z", "/avatars/y");
    expect(projectColors([a, pictured, c]).get("proj_y")).toBe(SWATCHES[1]);
    const teal = projectColors([a, pictured, c], (url) => (url === "/avatars/y" ? [2, 5, 9, 0] : undefined));
    expect(teal.get("proj_z")).toBe(SWATCHES[0]);
    expect(teal.get("proj_y")).toBe(SWATCHES[2]);
    expect(teal.get("proj_x")).toBe(SWATCHES[3]);
    const blue = projectColors([a, pictured], () => [0, 8, 6]);
    expect(blue.get("proj_z")).toBe(SWATCHES[0]);
    expect(blue.get("proj_y")).toBe(SWATCHES[8]);
  });

  it("never gives a new project an older pictured project's colour", () => {
    const orange = project("proj_o", "2026-01-01T00:00:00Z", "/avatars/o");
    const nearOf = () => [1, 3];
    const alone = projectColors([orange], nearOf);
    expect(alone.get("proj_o")).toBe(SWATCHES[1]);
    const later = projectColors([orange, project("proj_n", "2026-02-01T00:00:00Z")], nearOf);
    expect(later.get("proj_o")).toBe(SWATCHES[1]);
    expect(later.get("proj_n")).toBe(SWATCHES[2]);
  });

  it("gives two pictures of one colour the two nearest swatches, and the nearest again once both are taken", () => {
    const twins = [project("proj_p", "2026-01-01T00:00:00Z", "/avatars/p"), project("proj_q", "2026-02-01T00:00:00Z", "/avatars/q")];
    const colors = projectColors(twins, () => [3, 4]);
    expect(colors.get("proj_p")).toBe(SWATCHES[3]);
    expect(colors.get("proj_q")).toBe(SWATCHES[4]);
    expect(projectColors([...twins, project("proj_r", "2026-03-01T00:00:00Z", "/avatars/r")], () => [3, 4]).get("proj_r")).toBe(SWATCHES[3]);
  });

  it("keeps a picture whose colour can't be matched on its place's swatch", () => {
    expect(projectColors([a, project("proj_y", "2026-02-01T00:00:00Z", "/avatars/y")], () => []).get("proj_y")).toBe(SWATCHES[1]);
  });

  it("is empty while the projects load", () => {
    expect(projectColors(undefined).size).toBe(0);
  });
});

describe("useProjectColors", () => {
  it("gives a pictured project the swatch nearest its picture once it is measured, archived projects counted", async () => {
    on(
      "GET",
      "orgs/:org/projects",
      page([
        listed({ id: "proj_a", name: "Agents", created_at: "2026-01-01T00:00:00Z", archived_at: "2026-03-01T00:00:00Z" }),
        listed({ id: "proj_b", name: "Billing", created_at: "2026-02-01T00:00:00Z", avatar_url: "/avatars/teal" }),
        listed({ id: "proj_c", name: "Checkout", created_at: "2026-03-01T00:00:00Z", avatar_url: "/avatars/gone" }),
      ]),
    );
    const wrapper = ({ children }: { children: ReactNode }) => createElement(QueryClientProvider, { client: queryClient }, children);
    const { result } = renderHook(() => useProjectColors(ORG), { wrapper });
    await waitFor(() => expect(result.current.get("proj_a")).toBe(SWATCHES[0]));
    await waitFor(() => expect(result.current.get("proj_b")).toBe(SWATCHES[2]));
    expect(result.current.get("proj_c")).toBe(SWATCHES[3]);
  });
});
