import { useState } from "react";
import { readStoredJson, writeStored } from "~/storage";

export const FOLDS_KEY = "kaeso:tool-folds";
const PROJECTS = 20;

type Folds = Record<string, boolean>;

// By project, then server: what the person folded or opened, never what the page did by itself.
function stored(): Record<string, Folds> {
  const value = readStoredJson(FOLDS_KEY);
  return value && typeof value === "object" && !Array.isArray(value) ? (value as Record<string, Folds>) : {};
}

function read(project: string): Folds {
  const own = stored()[project];
  if (!own || typeof own !== "object") return {};
  return Object.fromEntries(Object.entries(own).filter(([, folded]) => typeof folded === "boolean"));
}

function write(project: string, folds: Folds): void {
  const { [project]: _, ...others } = stored();
  writeStored(FOLDS_KEY, JSON.stringify(Object.fromEntries([[project, folds], ...Object.entries(others)].slice(0, PROJECTS))));
}

/**
 * Which servers are folded: the ones `atFirst` names, until the person folds or opens one themselves, which this browser remembers.
 * `atFirst` counts once it is known and never again, so a list that grows or a server that is signed in folds nothing under the reader.
 */
export function useFolds(
  project: string,
  atFirst: readonly string[] | undefined,
): [ReadonlySet<string>, (folded: ReadonlySet<string>, servers: readonly string[]) => void] {
  const [state, setState] = useState(() => ({ project, own: read(project), first: atFirst }));
  let now = state;
  if (now.project !== project) now = { project, own: read(project), first: atFirst };
  else if (!now.first && atFirst) now = { ...now, first: atFirst };
  if (now !== state) setState(now);
  const folded = new Set(now.first?.filter((id) => now.own[id] !== false));
  for (const [id, own] of Object.entries(now.own)) if (own) folded.add(id);
  const change = (next: ReadonlySet<string>, servers: readonly string[]) => {
    // Only servers the project still has, so the note never grows.
    const own = Object.fromEntries(
      servers.flatMap((id) => (next.has(id) !== folded.has(id) ? [[id, next.has(id)]] : id in now.own ? [[id, now.own[id]]] : [])),
    );
    write(project, own as Folds);
    setState({ ...now, own: own as Folds });
  };
  return [folded, change];
}
