import "@testing-library/jest-dom/vitest";
import { cleanup, configure } from "@testing-library/react";
import { setFormatTimeZone } from "@logicplanes/kaeso-ui/format";
import { afterEach, beforeEach, vi } from "vitest";
import { apply } from "~/i18n";
import { queryClient } from "~/query";
import { fetchStub, resetNetwork } from "./network";

configure({ asyncUtilTimeout: 3000 });

globalThis.fetch = fetchStub;

const defaults = queryClient.getDefaultOptions();
queryClient.setDefaultOptions({ ...defaults, queries: { ...defaults.queries, retryDelay: 0 } });

beforeEach(() => {
  resetNetwork();
  // The window here is 1024px wide, where the sidebar's panel starts hidden: these tests are a person who shows it.
  window.localStorage.setItem("kaeso:kaeso:sidebar:collapsed", "false");
});

// The pages somebody may open next would load in the middle of a test, or after its last one. next-pages.test.tsx has them.
vi.mock("~/shell/next-pages", () => ({ NextPages: () => null }));

afterEach(() => {
  cleanup();
  queryClient.clear();
  window.localStorage.clear();
  window.sessionStorage.clear();
  setFormatTimeZone(undefined);
  apply({ locale: "en", messages: {}, ui: {}, provider: undefined });
});
