import { Text } from "@logicplanes/kaeso-ui";

export function Id({ children }: { children: string }) {
  return (
    <Text mono variant="small">
      {children}
    </Text>
  );
}

/** What an id or a line of an app stands for, with the line itself behind it; alone where it has no other name. */
export function NamedId({ name, id }: { name: string; id: string }) {
  if (name === id) return <Id>{id}</Id>;
  return (
    <>
      <span className="me-8">{name}</span>
      <Text mono variant="small" tone="secondary" className="inline-block">
        {id}
      </Text>
    </>
  );
}
