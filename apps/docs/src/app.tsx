import { StrictMode } from "react";
import { RouterProvider } from "@tanstack/react-router";
import { LinkProvider, ThemeProvider } from "@logicplanes/kaeso-ui";
import type { DocsRouter } from "./router";
import { RouterLink } from "./shell/router-link";
import { AppToaster } from "./shell/toaster";

export function DocsApp({ router }: { router: DocsRouter }) {
  return (
    <StrictMode>
      <ThemeProvider>
        <LinkProvider component={RouterLink}>
          <RouterProvider router={router} />
        </LinkProvider>
        <AppToaster />
      </ThemeProvider>
    </StrictMode>
  );
}
