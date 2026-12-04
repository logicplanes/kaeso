import { describe, expect, it, vi } from "vitest";
import { screen, waitFor } from "@testing-library/react";
import { signedIn, user as person, whoAmI } from "~/test/fixtures";
import { renderApp } from "~/test/render";

const gate = vi.hoisted(() => {
  let open!: () => void;
  const promise = new Promise<void>((resolve) => (open = resolve));
  return { promise, open };
});

vi.mock("virtual:kaeso-catalog/de", async (importOriginal) => {
  const real = await importOriginal<typeof import("virtual:kaeso-catalog/de")>();
  const about = real.routes["/_app/settings/about"];
  if (!about) throw new Error("the about page has texts of its own");
  return { ...real, routes: { ...real.routes, "/_app/settings/about": () => gate.promise.then(about) } };
});

describe("a page in German", () => {
  it("is drawn once its route's texts are in, never in English first", async () => {
    signedIn({ session: whoAmI({ user: person({ is_instance_admin: false }), locale: "de" }) });
    const { router } = await renderApp("/settings/account/profile", { locale: "de" });
    expect(await screen.findByText("Ihr Name, Ihr Bild und Ihre E-Mail-Adresse, wie Ihre Kollegen sie sehen.")).toBeInTheDocument();

    const going = router.navigate({ to: "/settings/about" });
    await waitFor(() => expect(router.state.status).toBe("pending"));
    expect(screen.queryByText("The open-source AI gateway you run yourself")).not.toBeInTheDocument();
    expect(screen.getByText("Ihr Name, Ihr Bild und Ihre E-Mail-Adresse, wie Ihre Kollegen sie sehen.")).toBeInTheDocument();

    gate.open();
    await going;
    expect(await screen.findByText("Das Open-Source-AI-Gateway, das Sie selbst betreiben")).toBeInTheDocument();
    expect(screen.queryByText("The open-source AI gateway you run yourself")).not.toBeInTheDocument();
  });
});
