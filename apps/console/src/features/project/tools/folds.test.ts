import { act, renderHook } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import { FOLDS_KEY, useFolds } from "./folds";

beforeEach(() => window.localStorage.removeItem(FOLDS_KEY));

const folds = (project: string, atFirst?: string[]) =>
  renderHook(({ project, atFirst }: { project: string; atFirst: string[] | undefined }) => useFolds(project, atFirst), { initialProps: { project, atFirst } });

describe("which servers are folded", () => {
  it("is what the page folds at first, once that is known, and never again", () => {
    const { result, rerender } = folds("proj_a");
    expect([...result.current[0]]).toEqual([]);
    rerender({ project: "proj_a", atFirst: ["x", "y"] });
    expect([...result.current[0]]).toEqual(["x", "y"]);
    rerender({ project: "proj_a", atFirst: ["x", "y", "z"] });
    expect([...result.current[0]]).toEqual(["x", "y"]);
  });

  it("is remembered for each project, only for the servers it still has", () => {
    const { result, rerender } = folds("proj_a", ["x"]);
    act(() => result.current[1](new Set(["y"]), ["x", "y", "z"]));
    expect([...result.current[0]]).toEqual(["y"]);
    // A second press keeps what the first one said about the others.
    act(() => result.current[1](new Set(["y", "z"]), ["x", "y", "z"]));
    expect([...result.current[0]]).toEqual(["y", "z"]);
    rerender({ project: "proj_b", atFirst: ["x"] });
    expect([...result.current[0]]).toEqual(["x"]);
    rerender({ project: "proj_a", atFirst: ["x"] });
    expect([...result.current[0]]).toEqual(["y", "z"]);
    act(() => result.current[1](new Set(["y"]), ["y"]));
    expect(JSON.parse(window.localStorage.getItem(FOLDS_KEY) ?? "")).toEqual({ proj_a: { y: true } });
  });
});
