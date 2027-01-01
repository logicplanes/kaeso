import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

/** What Taso says about its components, by entry. */
export const taso = new Map(
  JSON.parse(readFileSync(fileURLToPath(import.meta.resolve("@logicplanes/taso/ai/component-registry.json")), "utf8")).components.map((e) => [e.entry, e]),
);

const variants = new Map([...taso.values()].flatMap((e) => Object.entries(e.variants)));

/** The variants of a component, those it passes on with what Taso's registry says of them: what Taso ships has no descriptions in it. */
export function withDescriptions(component, exported) {
  if (!exported.variants) return exported;
  const theirs = variants.get(component)?.axes ?? {};
  const described = Object.entries(exported.variants).map(([axis, keys]) => [
    axis,
    Object.fromEntries(Object.entries(keys).map(([key, description]) => [key, description ?? theirs[axis]?.[key]])),
  ]);
  return { ...exported, variants: Object.fromEntries(described) };
}

/** An entry of Kaeso's with the components Taso has under the same name; where both describe one, Kaeso's version stands. */
export function withTaso(entry) {
  const below = taso.get(entry.entry);
  if (!below) return entry;
  const own = new Set(entry.components.map((c) => c.name));
  const theirs = below.components.filter((c) => !own.has(c.name)).map((c) => ({ ...c, file: `@logicplanes/taso/${c.file}` }));
  return {
    ...entry,
    components: [...entry.components, ...theirs].sort((a, b) => a.name.localeCompare(b.name)),
    variants: { ...below.variants, ...entry.variants },
  };
}
