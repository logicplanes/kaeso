import { Text } from "@logicplanes/kaeso-ui";
import { brief } from "./brief";
import { t } from "~/i18n";

export function ReleaseBrief({ notes, quiet = false, leadOnly = false }: { notes: string; quiet?: boolean; leadOnly?: boolean }) {
  const { lead, points: all } = brief(notes);
  // Where a command has to be run first, one paragraph says what it is for; notes without one still say something.
  const points = leadOnly && lead ? [] : all;
  if (!lead && !points.length) return <Text tone="secondary">{t("instance.updates.noNotes", "This release has no notes.")}</Text>;
  const titled = points.filter((p) => p.title);
  return (
    <div className={`flex flex-col ${quiet ? "gap-16" : "gap-20"}`}>
      {lead && (
        <Text as="p" variant={quiet ? "body" : "body-lg"} weight="regular" tone={quiet ? "secondary" : "default"} className="text-pretty">
          {lead}
        </Text>
      )}
      {titled.length > 0 ? (
        <dl className="flex flex-col">
          {titled.map((p) => (
            <div key={p.title} className="grid gap-x-24 hairline-t sm:grid-cols-[232px_minmax(0,1fr)]">
              <Text as="dt" weight="medium" className="mt-10 wrap-anywhere sm:mb-10">
                {p.title}
              </Text>
              <Text as="dd" tone="secondary" className="mt-2 mb-10 min-w-0 text-pretty sm:mt-10">
                {p.text}
              </Text>
            </div>
          ))}
        </dl>
      ) : (
        points.length > 0 && (
          <ul className="flex flex-col gap-8">
            {points.map((p) => (
              <Text as="li" key={p.text} tone="secondary" className="text-pretty">
                {p.text}
              </Text>
            ))}
          </ul>
        )
      )}
    </div>
  );
}
