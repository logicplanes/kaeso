import { lazy, type ComponentProps } from "react";
import { AuthLayout } from "@logicplanes/kaeso-ui";
import { Late } from "~/shell/late";

const PublicLegalLinks = lazy(() => import("./legal-links").then((m) => ({ default: m.PublicLegalLinks })));

export function PublicPage({ legal = true, ...props }: ComponentProps<typeof AuthLayout> & { legal?: boolean }) {
  return (
    <main className="relative">
      <AuthLayout {...props} />
      {legal && (
        <div className="absolute inset-x-16 bottom-24">
          <Late quiet>
            <PublicLegalLinks />
          </Late>
        </div>
      )}
    </main>
  );
}
