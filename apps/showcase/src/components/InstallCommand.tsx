import { useState } from "react";
import { Segmented, TooltipProvider } from "@logicplanes/kaeso-ui";
import { DocsLocale, docsText, useDocsLang } from "~/lib/locale";
import CopyLine from "./CopyLine";

const MANAGERS = { npm: "npm install", pnpm: "pnpm add", yarn: "yarn add", bun: "bun add" } as const;
type Manager = keyof typeof MANAGERS;

/** One line to copy, for the package manager one uses. */
export default function InstallCommand(props: { packages: string }) {
  return (
    <DocsLocale>
      <TooltipProvider>
        <Command {...props} />
      </TooltipProvider>
    </DocsLocale>
  );
}

function Command({ packages }: { packages: string }) {
  const { lang } = useDocsLang();
  const [manager, setManager] = useState<Manager>("npm");
  return (
    <div className="mt-12 flex flex-col items-start gap-8">
      <Segmented
        size="sm"
        aria-label={docsText(lang, "Package manager")}
        value={manager}
        onValueChange={(next) => setManager(next as Manager)}
        options={Object.keys(MANAGERS).map((value) => ({ value, label: value }))}
      />
      <CopyLine key={manager} command={`${MANAGERS[manager]} ${packages}`} shape="block" />
    </div>
  );
}
