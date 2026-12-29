import { Input, Text } from "@logicplanes/kaeso-ui";
import { tRich } from "~/i18n/rich";
import { Named } from "./named";

/** The field that asks for a name or a word before something goes for good, as `confirmText` does in a question of its own. */
export function TypeToConfirm({ word, value, onChange }: { word: string; value: string; onChange: (typed: string) => void }) {
  return (
    <Input
      label={<Text weight="regular">{tRich("kaeso.typeToConfirm", "Type {word} to confirm", { word: <Named>{word}</Named> })}</Text>}
      value={value}
      onChange={(e) => onChange(e.target.value)}
      autoComplete="off"
      autoCapitalize="none"
      autoCorrect="off"
      spellCheck={false}
    />
  );
}
