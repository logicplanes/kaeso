import { render, screen } from "@testing-library/react";
import { expect, it } from "vitest";
import { Select } from "./select.js";

const EFFORTS = [
  { value: "", label: "The model's default" },
  { value: "high", label: "High" },
];

it("shows an option without a value as the answer it is, and the placeholder only where no option has it", () => {
  const { rerender } = render(<Select aria-label="Effort" options={EFFORTS} value="" />);
  const field = screen.getByRole("combobox", { name: "Effort" });
  expect(field).toHaveTextContent("The model's default");
  expect(screen.getByText("The model's default").parentElement?.className).not.toContain("placeholder:text-fg-tertiary");
  rerender(<Select aria-label="Effort" options={EFFORTS.slice(1)} value="" />);
  expect(field).toHaveTextContent("Not set");
  expect(screen.getByText("Not set").parentElement?.className).toContain("placeholder:text-fg-tertiary");
  rerender(<Select aria-label="Effort" options={EFFORTS} value={null} />);
  expect(field).toHaveTextContent("Not set");
});
