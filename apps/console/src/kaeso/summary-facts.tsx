import { KeyValue, Skeleton, Text } from "@logicplanes/kaeso-ui";
import type { ReactNode } from "react";

export interface SummaryFact {
  label: string;
  value: ReactNode;
  detail?: ReactNode;
}

/** A few figures as quiet rows: what it counts, the figure, then its note. */
export function SummaryFacts({ "aria-label": label, items, loading }: { "aria-label": string; items: SummaryFact[]; loading?: boolean }) {
  return (
    <div role="group" aria-label={label} aria-busy={loading || undefined}>
      <KeyValue
        items={items.map((f) => ({
          label: f.label,
          wrap: true,
          value: loading ? (
            <Skeleton shape="line" className="w-96" />
          ) : (
            <span className="flex min-w-0 flex-wrap items-baseline gap-x-12">
              <Text weight="medium" tabular>
                {f.value}
              </Text>
              {f.detail && (
                <Text variant="small" tone="tertiary">
                  {f.detail}
                </Text>
              )}
            </span>
          ),
        }))}
      />
    </div>
  );
}
