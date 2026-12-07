import { createFileRoute } from "@tanstack/react-router";
import { DevicePage } from "~/features/public/device-page";

type DeviceSearch = { user_code?: string };

export const Route = createFileRoute("/device")({
  validateSearch: (search: Record<string, unknown>): DeviceSearch => (typeof search.user_code === "string" ? { user_code: search.user_code.slice(0, 20) } : {}),
  component: DeviceRoute,
});

function DeviceRoute() {
  const { user_code } = Route.useSearch();
  return <DevicePage code={user_code ?? ""} />;
}
