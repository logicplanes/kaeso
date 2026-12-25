import { screen } from "@testing-library/react";
import { expect, it } from "vitest";
import { renderUi } from "~/test/render";
import ViewAsBanner from "./view-as-banner";

it("says nothing while nobody is viewed as", async () => {
  await renderUi(
    <>
      <p>page</p>
      <ViewAsBanner />
    </>,
  );
  expect(screen.getByText("page")).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Stop viewing" })).not.toBeInTheDocument();
});
