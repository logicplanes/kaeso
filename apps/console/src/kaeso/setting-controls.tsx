import { useLayoutEffect, useRef, type KeyboardEvent, type ReactNode } from "react";
import { Button, CopyButton, SettingsGroup, SettingsRow, Text } from "@logicplanes/kaeso-ui";
import { common } from "~/i18n/common";

/** The field of a settings row that is saved by itself. Save stands beside it only while there is a change, in room the field gives up. */
export function SavedField({
  changed,
  reason,
  saving,
  saveLabel,
  onSave,
  onReset,
  number = false,
  children,
}: {
  changed: boolean;
  /** Why the change can't be saved yet. */
  reason?: string | undefined;
  saving: boolean;
  /** Names what is saved, on a page with several fields. */
  saveLabel?: string | undefined;
  onSave: () => void;
  onReset: () => void;
  /** A number needs less room than a name. */
  number?: boolean;
  children: ReactNode;
}) {
  const box = useRef<HTMLDivElement>(null);
  const shown = changed || saving;
  const wasShown = useRef(shown);
  useLayoutEffect(() => {
    // Save leaves with the change, so a keyboard that pressed it goes on from its field; a touch keyboard stays closed.
    if (wasShown.current && !shown && document.activeElement === document.body && !window.matchMedia("(pointer: coarse)").matches)
      box.current?.querySelector("input")?.focus({ preventScroll: true });
    wasShown.current = shown;
  }, [shown]);
  const onKeyDown = (e: KeyboardEvent) => {
    if (!(e.target instanceof HTMLInputElement) || e.nativeEvent.isComposing || !changed || saving) return;
    if (e.key === "Enter" && !reason) onSave();
    else if (e.key === "Escape") onReset();
  };
  return (
    <div ref={box} className={`flex w-full min-w-0 items-center gap-8 ${number ? "sm:w-200" : "sm:w-240"}`} onKeyDown={onKeyDown}>
      <div className="min-w-0 flex-1">{children}</div>
      {shown && (
        <Button
          size="sm"
          {...(saveLabel ? { "aria-label": saveLabel } : {})}
          disabled={!!reason}
          {...(reason ? { disabledReason: reason } : {})}
          loading={saving}
          onClick={onSave}
        >
          {common.save()}
        </Button>
      )}
    </div>
  );
}

/** An id or another value people copy, whole, with a button that copies it. */
export function CopyValue({ value, label }: { value: string; label: string }) {
  return (
    <div className="flex min-w-0 items-center gap-4">
      <Text mono variant="caption" weight="regular" tone="secondary" className="min-w-0 wrap-anywhere">
        {value}
      </Text>
      <CopyButton value={value} label={label} size="xs" variant="quiet" className="-mr-4" />
    </div>
  );
}

/** A row for an address people copy into another system: the whole address under its title, so it can be checked there character by character. */
export function CopyRow({ title, hint, value, label, children }: { title: ReactNode; hint?: ReactNode; value: string; label: string; children?: ReactNode }) {
  return (
    <SettingsRow
      title={title}
      description={
        <>
          {hint && <span className="block">{hint}</span>}
          <Text mono variant="caption" weight="regular" tone="secondary" className="wrap-anywhere">
            {value}
          </Text>
        </>
      }
      control={
        <div className="flex items-center gap-8">
          {children}
          <CopyButton value={value} label={label} size="xs" variant="quiet" className="-mr-4" />
        </div>
      }
    />
  );
}

/** Nothing here yet: one muted line where the rows would be, with what adds the first. */
export function EmptyRow({ children, action }: { children: ReactNode; action?: ReactNode }) {
  return (
    <SettingsGroup>
      <SettingsRow
        title={
          <Text tone="secondary" weight="regular">
            {children}
          </Text>
        }
        control={action}
      />
    </SettingsGroup>
  );
}
