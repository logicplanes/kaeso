import { Input, Text } from "@logicplanes/kaeso-ui";
import { tRich } from "~/i18n/rich";

/** The field that asks for a name or a word before something goes for good, with what to type in the typewriter face. */
export function TypeToConfirm({ word, value, onChange }: { word: string; value: string; onChange: (typed: string) => void }) {
  return (
    <Input
      label={tRich("kaeso.typeToConfirm", "Type {word} to confirm", {
        word: (
          <Text mono weight="medium" className="wrap-anywhere">
            {word}
          </Text>
        ),
      })}
      value={value}
      onChange={(e) => onChange(e.target.value)}
      autoComplete="off"
      spellCheck={false}
    />
  );
}
