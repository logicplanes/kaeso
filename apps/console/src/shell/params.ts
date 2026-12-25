import { placeOf } from "./areas";
import { useShown } from "./shown-place";
import { useRouterState, type AnyRouteMatch } from "@tanstack/react-router";

function param(matches: AnyRouteMatch[], name: "org" | "project"): string | undefined {
  const value: unknown = (matches.at(-1)?.params as Record<string, unknown> | undefined)?.[name];
  return typeof value === "string" ? value : undefined;
}

export function useShellParams(): { org?: string | undefined; project?: string | undefined } {
  const org = useRouterState({ select: (s) => param(s.matches, "org") });
  const project = useRouterState({ select: (s) => param(s.matches, "project") });
  const { pathname, between } = useShown();
  // The matches are still the last place's then.
  return between ? placeOf(pathname) : { org, project };
}
