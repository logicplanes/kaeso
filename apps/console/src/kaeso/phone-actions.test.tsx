import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { icons } from "@logicplanes/kaeso-ui";
import { expect, it } from "vitest";
import { PhoneActions } from "./phone-actions";

const share = { label: "Share", icon: icons.alias, disabled: true, reason: "Links are off", onClick: undefined };

it("shows nothing without an action, and one alone as its own button, which says why it is disabled", async () => {
  const { rerender, container } = render(<PhoneActions items={[]} />);
  expect(container).toBeEmptyDOMElement();
  rerender(<PhoneActions items={[share]} />);
  const button = screen.getByRole("button", { name: "Share" });
  expect(button).toHaveAttribute("aria-disabled", "true");
  await userEvent.hover(button);
  expect(await screen.findByRole("tooltip")).toHaveTextContent("Links are off");
});

it("keeps several behind one button, each with its reason under its name", async () => {
  render(<PhoneActions items={[share, { label: "Export", icon: icons.download, onClick: () => {} }]} />);
  await userEvent.click(screen.getByRole("button", { name: "More actions" }));
  expect(await screen.findByRole("menuitem", { name: /^Share/ })).toHaveTextContent("Links are off");
  expect(screen.getByRole("menuitem", { name: "Export" })).not.toHaveAttribute("aria-disabled", "true");
});
