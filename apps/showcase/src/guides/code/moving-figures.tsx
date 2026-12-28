import { Dashboard, DashboardCell, Readout } from "@logicplanes/kaeso-ui";

export function Usage() {
  return (
    <Dashboard aria-label="Usage in the period">
      <DashboardCell title="Requests">
        <Readout value="12,480" change={{ value: 0.12 }} detail="vs. the previous 7 days" />
      </DashboardCell>
      <DashboardCell title="Errors">
        <Readout value="38" change={{ value: 0.3, better: "down" }} detail="0.3% of requests" />
      </DashboardCell>
    </Dashboard>
  );
}
