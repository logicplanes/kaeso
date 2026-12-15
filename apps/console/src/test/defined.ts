/** The value a test is sure is there, failing the test where it isn't. */
export function defined<T>(value: T | null | undefined, what = "value"): T {
  if (value === null || value === undefined) throw new Error(`no ${what}`);
  return value;
}

/** The item at a place in a list, counting from the end for a negative one. */
export function at<T>(list: readonly T[], index: number): T {
  return defined(list.at(index), `item at ${index}`);
}
