const themeSelectors = {
  light: ':root, [data-theme="light"]',
  systemDark: ':root:not([data-theme="light"])',
  dark: '[data-theme="dark"]',
} as const;

export function tokensCss({ fixed, light, dark }: { fixed: readonly string[]; light: readonly string[]; dark: readonly string[] }): string {
  return `
${themeSelectors.light} {
${fixed.join("\n")}
${light.join("\n")}
}

/* Paper is light, whatever theme is chosen. */
@media screen {
  @media (prefers-color-scheme: dark) {
    ${themeSelectors.systemDark} {
${dark.map((l) => `    ${l}`).join("\n")}
    }
  }

  ${themeSelectors.dark} {
${dark.map((l) => `  ${l}`).join("\n")}
  }
}
`;
}
