import { SourceBadge } from "@logicplanes/kaeso-ui";
import { clientLabel } from "~/format/clients";

/** A client app as its tile and its name, one line that cuts the name where room ends. */
export function ClientName({ id, name = clientLabel(id) }: { id: string; name?: string | undefined }) {
  // No tile where no client is named: one would stand for nobody.
  if (!id || (id === "other" && name === clientLabel(id))) return <span className="min-w-0 truncate">{name}</span>;
  return <SourceBadge kind={id} name={name} size="sm" withName />;
}
