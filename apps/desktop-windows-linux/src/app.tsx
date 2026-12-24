import { useEffect, useMemo, useState } from "react";
import { ThemeProvider, Toaster, TooltipProvider } from "@logicplanes/kaeso-ui";
import { LocaleProvider, type UiMessages } from "@logicplanes/kaeso-ui/i18n";
import { Connecting, ProblemScreen } from "./problem";
import { Selector } from "./selector";
import { localeOf, translator } from "./text";
import type { Shell, Snapshot } from "./types";

export function App({ shell, first, messages }: { shell: Shell; first: Snapshot; messages?: UiMessages | undefined }) {
  const [snapshot, setSnapshot] = useState(first);
  const locale = localeOf(first.locale);
  const t = useMemo(() => translator(locale), [locale]);

  useEffect(() => shell.onChange(() => void shell.snapshot().then(setSnapshot)), [shell]);

  const { front } = snapshot;
  const instance = "instance" in front ? snapshot.instances.find((known) => known.id === front.instance) : undefined;

  return (
    <LocaleProvider locale={locale} messages={messages}>
      <ThemeProvider>
        <TooltipProvider>
          {front.kind === "connecting" && instance ? (
            <Connecting t={t} shell={shell} instance={instance} />
          ) : front.kind === "problem" && instance ? (
            <ProblemScreen key={`${instance.id}:${front.problem.kind}`} t={t} shell={shell} instance={instance} problem={front.problem} />
          ) : (
            <Selector t={t} shell={shell} snapshot={snapshot} />
          )}
          <Toaster />
        </TooltipProvider>
      </ThemeProvider>
    </LocaleProvider>
  );
}
