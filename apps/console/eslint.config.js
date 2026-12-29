import js from "@eslint/js";
import tseslint from "typescript-eslint";
import reactHooks from "eslint-plugin-react-hooks";
import jsxA11y from "eslint-plugin-jsx-a11y";
import globals from "globals";
import kaeso from "./eslint/kaeso.js";

export default tseslint.config(
  { ignores: ["dist", "coverage", "node_modules", "src/api/generated", "src/routeTree.gen.ts", "test-results", "playwright-report", ".shots"] },
  js.configs.recommended,
  ...tseslint.configs.strict,
  { rules: { "@typescript-eslint/no-unused-vars": ["error", { argsIgnorePattern: "^_", varsIgnorePattern: "^_" }] } },
  {
    files: ["src/**/*.{ts,tsx}"],
    languageOptions: { globals: globals.browser },
    plugins: { "react-hooks": reactHooks, "jsx-a11y": jsxA11y, kaeso },
    rules: {
      ...reactHooks.configs.recommended.rules,
      ...jsxA11y.flatConfigs.recommended.rules,
      "jsx-a11y/no-autofocus": ["error", { ignoreNonDOM: true }],
      "kaeso/layout-only": "error",
      "kaeso/no-color": "error",
      "kaeso/no-literal-text": "error",
      "no-console": ["error", { allow: ["error"] }],
      "no-restricted-syntax": [
        "error",
        {
          selector: 'JSXOpeningElement[name.name="Switch"] JSXAttribute[name.name="onCheckedChange"] CallExpression[callee.property.name=/^mutate/]',
          message: "Use SavedSwitch (~/kaeso/saved-switch): a switch that saves shows on or off only once the server has answered.",
        },
      ],
    },
  },
  {
    // The boards of Analytics and the Overview are the console's own charts: laid out to the pixel, with a look and styles of their own.
    files: ["src/kaeso/{tiles,today}/*.{ts,tsx}"],
    // Its layout counts through lists it has just made.
    rules: { "kaeso/layout-only": "off", "@typescript-eslint/no-non-null-assertion": "off" },
  },
  {
    files: ["src/**/*.test.{ts,tsx}", "src/test/**"],
    rules: { "kaeso/no-literal-text": "off" },
  },
  {
    files: ["scripts/**/*.mjs", "stack/**/*.mjs", "e2e/**/*.ts", "first-load/**/*.ts", "eslint/**/*.js", "*.config.{js,ts}"],
    languageOptions: { globals: globals.node },
  },
  {
    files: ["scripts/demo-page.mjs", "scripts/shots-page.mjs", "first-load/browser.js", "src/boot.js"],
    languageOptions: { globals: globals.browser },
  },
  {
    files: ["e2e/**/*.spec.ts"],
    rules: {
      "no-restricted-imports": [
        "error",
        {
          paths: [
            {
              name: "@playwright/test",
              importNames: ["test", "expect"],
              message: "Import test and expect from ./support: its test fails on the browser's errors.",
            },
          ],
        },
      ],
    },
  },
);
