// Where a word too long for its line may break: after a run of separators, and between camel-case parts.
const SOFT_BREAK = /(?<=\S[./_:,({[@=&?-]+)(?=[^\s./_:,(){}[\]@=&?-])|(?<=[a-z\d])(?=[A-Z][a-z])/;
const LONG = 12;

export function softBreaks(content: string): string[] {
  return content.length > LONG ? content.split(SOFT_BREAK) : [content];
}
