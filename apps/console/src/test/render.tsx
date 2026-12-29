import type { ReactNode } from "react";
import { expect, onTestFinished } from "vitest";
import { render, waitFor, type RenderResult } from "@testing-library/react";
import userEvent, { type UserEvent } from "@testing-library/user-event";
import { QueryClientProvider } from "@tanstack/react-query";
import { createMemoryHistory, createRootRoute, createRouter, RouterProvider, type AnyRouter } from "@tanstack/react-router";
import { LinkProvider, ThemeProvider, TooltipProvider } from "@logicplanes/kaeso-ui";
import { apply, load, translateRoutes, type Locale } from "~/i18n";
import { I18nProvider } from "~/i18n/provider";
import { queryClient } from "~/query";
import { createAppRouter } from "~/router";
import { RouterLink } from "~/shell/router-link";
import { AppToaster } from "~/shell/toaster";
import { toasterIsMounted } from "~/shell/toast";

export interface Rendered extends RenderResult {
  user: UserEvent;
}

export interface RenderedApp extends Rendered {
  router: ReturnType<typeof createAppRouter>;
}

/**
 * Ends a router with the test that made it. Unmounting doesn't: a page that waits for an answer would still be handed to React when it
 * comes, after the file's last test without a window, and a late answer could open another page.
 */
export function endsWithItsTest(router: AnyRouter): void {
  onTestFinished(() => {
    router.history.destroy();
    router.load = () => Promise.resolve();
    router.commitLocation = () => Promise.resolve();
    const running = router._tx;
    delete router._tx;
    running?.[0].abort();
  });
}

/** The menus and the notices wait for the page to be still or for a hand on it; a test begins with one. */
async function shellIsThere(): Promise<void> {
  window.dispatchEvent(new Event("pointermove"));
  await waitFor(() => expect(toasterIsMounted()).toBe(true));
}

async function providers(children: ReactNode, locale: Locale): Promise<ReactNode> {
  const initial = await load(locale);
  apply(initial);
  return (
    <QueryClientProvider client={queryClient}>
      <I18nProvider initial={initial}>
        <ThemeProvider>
          <TooltipProvider>
            <LinkProvider component={RouterLink}>{children}</LinkProvider>
          </TooltipProvider>
          <AppToaster />
        </ThemeProvider>
      </I18nProvider>
    </QueryClientProvider>
  );
}

export async function renderApp(path: string, { locale = "en" }: { locale?: Locale } = {}): Promise<RenderedApp> {
  window.history.replaceState(null, "", path);
  const router = createAppRouter();
  translateRoutes(router);
  endsWithItsTest(router);
  const view = render(await providers(<RouterProvider router={router} />, locale));
  await waitFor(() => expect(router.state.resolvedLocation && router.state.status === "idle").toBe(true));
  await shellIsThere();
  return { ...view, user: userEvent.setup(), router };
}

export async function renderUi(ui: ReactNode, { path = "/", locale = "en" }: { path?: string; locale?: Locale } = {}): Promise<Rendered> {
  const testRouter = createRouter({
    routeTree: createRootRoute({ component: () => ui }),
    history: createMemoryHistory({ initialEntries: [path] }),
    context: { queryClient },
  });
  endsWithItsTest(testRouter);
  await testRouter.load();
  const view = render(await providers(<RouterProvider router={testRouter} />, locale));
  await shellIsThere();
  return { ...view, user: userEvent.setup() };
}
