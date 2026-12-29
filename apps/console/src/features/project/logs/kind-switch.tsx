import { useEffect, useRef } from "react";
import { Segmented } from "@logicplanes/kaeso-ui";
import { t } from "~/i18n";

// Each kind is a page of its own, so switching draws the switch anew; whoever had the focus on it gets it back
// there. Only for a moment: a switch drawn later, on another visit, leaves the focus alone.
let refocusKindSwitchUntil = 0;

export function KindSwitch({ value, onChange }: { value: "models" | "tools"; onChange: (kind: "tools" | undefined) => void }) {
  const own = useRef<HTMLDivElement | null>(null);
  useEffect(() => {
    if (performance.now() > refocusKindSwitchUntil) return;
    // After the radio group has registered its options, or its arrow keys start from the wrong one.
    const frame = requestAnimationFrame(() => {
      refocusKindSwitchUntil = 0;
      own.current?.querySelector<HTMLElement>("[role=radio][aria-checked=true]")?.focus();
    });
    return () => cancelAnimationFrame(frame);
  }, []);
  return (
    <div ref={own} className="shrink-0">
      <Segmented
        size="sm"
        aria-label={t("logs.kind", "What to show")}
        value={value}
        onValueChange={(v) => {
          if (own.current?.contains(document.activeElement)) refocusKindSwitchUntil = performance.now() + 1000;
          onChange(v === "tools" ? "tools" : undefined);
        }}
        options={[
          { value: "models", label: t("logs.kind.models", "Models") },
          { value: "tools", label: t("logs.kind.tools", "Tools") },
        ]}
      />
    </div>
  );
}
