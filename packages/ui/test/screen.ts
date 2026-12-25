export interface Screen {
  width: number;
  height?: number | undefined;
  /** A finger instead of a mouse. */
  touch?: boolean | undefined;
}

/** Answers a media query as a browser does on this screen; what isn't about its size or its pointer doesn't match. */
export function matchesOn({ width, height = 900, touch = false }: Screen, query: string): boolean {
  return query.split(",").some((part) =>
    part.split(" and ").every((condition) => {
      const [, name, value = ""] = /^\(([\w-]+): (.+)\)$/.exec(condition.trim()) ?? [];
      const size = Number.parseFloat(value);
      if (name === "max-width") return width <= size;
      if (name === "min-width") return width >= size;
      if (name === "max-height") return height <= size;
      if (name === "min-height") return height >= size;
      if (name === "pointer") return value === (touch ? "coarse" : "fine");
      return false;
    }),
  );
}
