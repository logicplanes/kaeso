import { QueryCache, QueryClient, type Query } from "@tanstack/react-query";
import { isApiError } from "./api/errors";
import { fresh } from "./api/fresh";
import { toastedWhenLoading } from "./api/load-error";
import { toastApiError } from "./api/toast-error";
import { t } from "./i18n";

// Asking again can change these answers; a refusal (a missing right, the read-only demo, a bad request) stays the same, so it gets no Try again.
const ANSWER_CAN_CHANGE = new Set(["conflict", "rate_limited", "unavailable", "internal", "network"]);

// Who asks for the same data shares the query, and its `meta` is that of whoever asked last. A failure is quiet only when nobody
// who asks wants to hear of it; a part of a page that waits to ask, such as a table not shown yet, isn't asking.
const quiet = (query: Query<unknown, unknown>) => query.observers.every(({ options }) => options.enabled === false || options.meta?.["quiet"]);

export const queryClient = new QueryClient({
  queryCache: new QueryCache({
    onError: (error, query) => {
      if (!isApiError(error) || !toastedWhenLoading(error) || quiet(query)) return;
      toastApiError(error, {
        id: `load:${error.type}:${error.message}`,
        ...(ANSWER_CAN_CHANGE.has(error.type) ? { action: { label: t("common.tryAgain", "Try again"), onClick: () => void query.fetch() } } : {}),
      });
    },
  }),
  defaultOptions: {
    queries: {
      staleTime: fresh.settled,
      gcTime: 10 * 60_000,
      refetchOnWindowFocus: true,
      retry: (count, error) => (isApiError(error) && error.status >= 400 && error.status < 500 ? false : count < 2),
    },
    // A mutation's result or variables can be a key secret, recovery codes or a password, and nothing reads one after its dialog closes.
    mutations: { retry: false, gcTime: 0 },
  },
});
