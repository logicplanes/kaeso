import { screen, within } from "@testing-library/react";

/** The figure chosen among those over the chart: its name, its total and what stands beside them. */
export const chosenFigure = (): HTMLElement => within(screen.getByRole("tablist", { name: "Metric to chart" })).getByRole("tab", { selected: true });
