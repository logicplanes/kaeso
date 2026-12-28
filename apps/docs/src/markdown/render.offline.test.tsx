import { expect, it, vi } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import { Markdown } from "./render";

const asked = vi.hoisted(() => vi.fn());
vi.mock("./provider-tile", () => {
  asked();
  throw new Error("offline");
});

it("keeps the page, with the tile's room empty, when a provider's picture can't be loaded", async () => {
  const { container } = render(
    <Markdown
      blocks={[
        {
          t: "table",
          align: ["start", "start"],
          head: [[{ t: "text", v: "Provider" }], [{ t: "text", v: "Key" }]],
          rows: [[[{ t: "link", href: "https://kpmr.kaeso.app/providers/groq", kind: "external", c: [{ t: "text", v: "Groq" }] }], [{ t: "text", v: "Yes" }]]],
        },
      ]}
    />,
  );
  await waitFor(() => expect(asked).toHaveBeenCalled());
  await waitFor(() => expect(screen.getByRole("link", { name: /Groq/ })).toBeInTheDocument());
  expect(container.querySelector("td .w-20, th .w-20")).toBeEmptyDOMElement();
  expect(container.querySelector(".size-20, img")).toBeNull();
});
