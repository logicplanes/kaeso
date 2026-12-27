import { useRef, useState } from "react";
import { Button, cn, icons, useCopy } from "@logicplanes/kaeso-ui";
import { docsText, useDocsLang } from "~/lib/locale";

/** A command to copy. Where the browser refuses, it says so and selects the command. */
export default function CopyLine({ command, shape }: { command: string; shape: "pill" | "block" }) {
  const { lang } = useDocsLang();
  const { copied, copy } = useCopy();
  const [refused, setRefused] = useState(false);
  const text = useRef<HTMLSpanElement>(null);
  const take = async () => {
    const taken = await copy(command);
    setRefused(!taken);
    if (!taken && text.current) getSelection()?.selectAllChildren(text.current);
  };
  const label = docsText(lang, copied ? "Copied" : "Copy code");
  const pill = shape === "pill";
  return (
    <span className={cn("flex min-w-0 max-w-full flex-col gap-4", !pill && "w-full")}>
      <span
        className={cn(
          "flex max-w-full items-center bg-fill-1 ps-16",
          pill ? "h-36 gap-4 self-start rounded-pill pe-2" : "w-full gap-8 rounded-group py-8 pe-8",
        )}
      >
        <span ref={text} translate="no" className={cn("min-w-0 text-small text-fg mono", pill ? "truncate" : "flex-1 leading-20 wrap-anywhere")}>
          {command}
        </span>
        <Button size="sm" variant="ghost" icon={copied ? icons.check : icons.copy} aria-label={label} onClick={() => void take()} />
      </span>
      <span role="status" className={cn("text-small text-danger-text text-pretty", !refused && "sr-only")}>
        {refused ? docsText(lang, "The browser refused to copy. The text is selected: copy it from there.") : copied ? label : ""}
      </span>
    </span>
  );
}
