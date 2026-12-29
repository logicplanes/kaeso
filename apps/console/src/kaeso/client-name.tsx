import { SourceBadge } from "@logicplanes/kaeso-ui";
import { clientKind, clientLabel } from "~/format/clients";

/** A client app as its tile and its name, one line that cuts the name where room ends. */
export function ClientName({ id, name = clientLabel(id) }: { id: string; name?: string | undefined }) {
  return <SourceBadge kind={clientKind(id)} name={name} size="sm" withName />;
}
