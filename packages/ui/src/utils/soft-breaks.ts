// Where a word too long for its line may break: after a run of separators, and between camel-case parts. It looks ahead first, so
// a long run is read back once and not at each of its characters.
const SOFT_BREAK = /(?=[^\s./_:,(){}[\]@=&?-])(?<=\S[./_:,({[@=&?-]+)|(?<=[a-z\d])(?=[A-Z][a-z])/;
const LONG = 12;

export function softBreaks(content: string): string[] {
  return content.length > LONG ? content.split(SOFT_BREAK) : [content];
}
