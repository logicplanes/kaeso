import { TooltipProvider } from "@logicplanes/kaeso-ui";
import { DocsLocale } from "~/lib/locale";
import CopyLine from "./CopyLine";

const COMMAND = "npm install @logicplanes/kaeso-ui";

export default function InstallLine() {
  return (
    <DocsLocale>
      <TooltipProvider>
        <CopyLine command={COMMAND} shape="pill" />
      </TooltipProvider>
    </DocsLocale>
  );
}
