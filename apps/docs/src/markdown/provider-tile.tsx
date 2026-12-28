import { ProviderBadge } from "@logicplanes/kaeso-ui";

export default function ProviderTile({ provider }: { provider: string }) {
  return <ProviderBadge provider={provider} decorative />;
}
