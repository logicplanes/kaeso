import { createFileRoute } from "@tanstack/react-router";
import { DevicePage } from "~/features/public/device-page";

export const Route = createFileRoute("/device")({ component: DevicePage });
