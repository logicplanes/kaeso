import userEvent from "@testing-library/user-event";

/** Tabs on to the next chart's plot, past the legend and the button over it. */
export async function toPlot() {
  for (let i = 0; i < 12; i++) {
    await userEvent.tab();
    if (document.activeElement?.matches("figure [role=group]")) return;
  }
  throw new Error("No plot in the tab order");
}
