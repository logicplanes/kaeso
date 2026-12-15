import { useRouterState, type AnyRouteMatch } from "@tanstack/react-router";

function param(matches: AnyRouteMatch[], name: "org" | "project"): string | undefined {
  const value: unknown = (matches.at(-1)?.params as Record<string, unknown> | undefined)?.[name];
  return typeof value === "string" ? value : undefined;
}

/**
 * The organization and project of the page in front. The window's frame reads them from the router rather than from a route's
 * match, so it works where a window draws its tabs' pages under one frame that belongs to none of them.
 */
export function useShellParams(): { org?: string | undefined; project?: string | undefined } {
  const org = useRouterState({ select: (s) => param(s.matches, "org") });
  const project = useRouterState({ select: (s) => param(s.matches, "project") });
  return { org, project };
}
