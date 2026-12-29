import { useEffect } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { useRouter } from "@tanstack/react-router";
import { isApiError } from "~/api/errors";
import { sessionQuery } from "./session-queries";
import { forgetUserData } from "./user-data";

type Router = ReturnType<typeof useRouter>;

export const sessionEnded = (error: unknown): boolean => isApiError(error) && error.type === "authentication";

export async function signInAgain(router: Router): Promise<void> {
  forgetUserData();
  if (router.latestLocation.pathname === "/sign-in") return;
  await router.navigate({ to: "/sign-in", search: { next: router.state.location.href } });
}

export function SignInWhenSessionEnds(): null {
  const queryClient = useQueryClient();
  const router = useRouter();
  useEffect(() => {
    let leaving = false;
    const leave = () => {
      if (leaving) return;
      leaving = true;
      void signInAgain(router).finally(() => (leaving = false));
    };
    const cache = queryClient.getQueryCache();
    // This is here only once the first page is, which may have been refused by then. A refusal from before the session last
    // held is over: the person has signed in since, in another tab perhaps, and would be led to the sign-in and back for ever.
    const held = queryClient.getQueryState(sessionQuery.queryKey)?.dataUpdatedAt ?? 0;
    if (cache.getAll().some(({ state }) => sessionEnded(state.error) && state.errorUpdatedAt > held)) leave();
    return cache.subscribe((event) => {
      if (event.type === "updated" && event.action.type === "error" && sessionEnded(event.action.error)) leave();
    });
  }, [queryClient, router]);
  return null;
}
