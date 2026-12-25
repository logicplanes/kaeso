import { Button, CellInset, Text } from "@logicplanes/kaeso-ui";

/** What an empty cell lacks and the step that fills it, in words: faint rows would read as still loading. */
export function CellEmpty({ text, action }: { text: string; action?: { label: string; href: string } | false | undefined }) {
  return (
    <CellInset>
      <div className="mt-4 flex flex-col items-start gap-12">
        <Text variant="small" tone="secondary">
          {text}
        </Text>
        {action && (
          <Button size="sm" href={action.href}>
            {action.label}
          </Button>
        )}
      </div>
    </CellInset>
  );
}
