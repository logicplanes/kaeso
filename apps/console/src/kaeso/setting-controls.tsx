import { useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { Button, CopyButton, Field, SettingsGroup, SettingsRow, Text } from "@logicplanes/kaeso-ui";
import { isApiError } from "~/api/errors";
import { common } from "~/i18n/common";
import { CodeText } from "./code-text";

/** What a field holds until it is saved: what someone typed, and until then the setting itself, also when it changes elsewhere. */
export function useDraft(saved: string) {
  const [draft, setDraft] = useState<string | null>(null);
  if (draft === saved) setDraft(null);
  return { value: draft ?? saved, changed: draft !== null && draft !== saved, edit: setDraft, reset: () => setDraft(null) };
}

// The two that ask for another sign-in open its dialog instead.
const SIGN_IN = ["recent_sign_in_required", "other_sign_in_required"];

/** Why the server refused what is saved, for the row it was saved in. */
export const refusal = (error: unknown): string | undefined => (isApiError(error) && !SIGN_IN.includes(error.type) ? error.message : undefined);

/** The field of a settings row that is saved by itself. Save stands beside it only while there is a change, in free room, so the field and its buttons never move. */
export function SavedField({
  changed,
  reason,
  error,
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
  /** Why the server refused the change, while the field still holds it. */
  error?: string | undefined;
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
  // Save leaves with the change, also under the question it may ask first, so the keyboard goes back to the field before it
  // does. A touch keyboard stays closed.
  const save = () => {
    if (!window.matchMedia("(pointer: coarse)").matches) box.current?.querySelector("input")?.focus({ preventScroll: true });
    onSave();
  };
  const onKeyDown = (e: KeyboardEvent) => {
    if (!(e.target instanceof HTMLInputElement) || e.nativeEvent.isComposing || !changed || saving) return;
    if (e.key === "Enter" && !reason) onSave();
    else if (e.key === "Escape") onReset();
  };
  return (
    <Field error={error ? <CodeText text={error} /> : undefined}>
      <div ref={box} role="presentation" className="flex w-full min-w-0 items-center gap-8 sm:flex-row-reverse" onKeyDown={onKeyDown}>
        <div className={`min-w-0 flex-1 sm:flex-none ${number ? "sm:w-160" : "sm:w-240"}`}>{children}</div>
        {shown && (
          <Button
            size="sm"
            {...(saveLabel ? { "aria-label": saveLabel } : {})}
            disabled={!!reason}
            {...(reason ? { disabledReason: reason } : {})}
            loading={saving}
            onClick={save}
          >
            {common.save()}
          </Button>
        )}
      </div>
    </Field>
  );
}

/** What a setting does, and under it why this person can't change it. */
export function HintAndReason({ hint, reason }: { hint: ReactNode; reason: string | undefined }) {
  return (
    <>
      {hint}
      {reason && <span className="block">{reason}</span>}
    </>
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
