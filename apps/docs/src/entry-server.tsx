import { prerender } from "react-dom/static";
import { createMemoryHistory } from "@tanstack/react-router";
import { DocsApp } from "./app";
import { createDocsRouter } from "./router";

export interface RenderedPage {
  html: string;
  found: boolean;
}

export async function renderPage(path: string): Promise<RenderedPage> {
  const router = createDocsRouter(createMemoryHistory({ initialEntries: [path] }));
  await router.load();
  const failed = router.state.matches.find((m) => m.status === "error");
  if (failed) throw new Error(`${path} didn't render: ${String(failed.error)}`);
  const found = !router.state.matches.some((m) => m.status === "notFound");
  const errors: unknown[] = [];
  const { prelude } = await prerender(<DocsApp router={router} />, {
    // React would send a large part of the page after the rest, finished by an inline script, which the policy refuses.
    progressiveChunkSize: Number.POSITIVE_INFINITY,
    onError: (error) => void errors.push(error),
  });
  const html = await new Response(prelude).text();
  if (errors.length) throw new Error(`${path} didn't render: ${errors.map((e) => (e instanceof Error && e.stack) || String(e)).join("; ")}`);
  return { html, found };
}
