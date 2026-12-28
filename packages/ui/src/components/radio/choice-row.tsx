import type { ReactNode } from "react";
import { cn } from "../../utils/cn.js";
import { KAESO_SETTINGS_VARIANTS } from "../settings/settings.js";

export const PLATE = "rounded-group bg-raised shadow-xs";
/** The rows of one card. By name, as a table that reads another table's classes keeps both in every bundle. */
export const CARD_ROWS = `flex flex-col overflow-hidden ${PLATE}`;

/** Around the rows of a group; within a settings group they share its plate. */
export const choices = (cards: boolean, surface: boolean, plate: string) => (cards && surface ? "flex flex-col not-first:hairline-t" : plate);

/** Why a whole group is off, under its choices. */
export function choicesReason(id: string, cards: boolean, reason: ReactNode) {
  return (
    <p id={id} className={cn("text-small text-pretty text-fg-secondary", cards ? "px-20 py-10 hairline-t" : "basis-full py-6")}>
      {reason}
    </p>
  );
}

interface ChoiceRow {
  /** `row`: in a card, the mark at the end, as a settings row has its switch. `plate`: such a row as a card of its own. `line`: the mark leads its words. */
  kind: "line" | "row" | "plate";
  /** It stands for itself, not as one of several. */
  lone?: boolean | undefined;
  id: string;
  named: { labelId: string; descriptionId: string };
  label: ReactNode;
  description?: ReactNode | undefined;
  reason?: ReactNode | undefined;
  disabled?: boolean | undefined;
  readOnly?: boolean | undefined;
  force?: string | undefined;
  className?: string | undefined;
  mark: ReactNode;
}

/** One thing to choose: its mark and its words, all of it to press. */
export function choiceRow({ kind, lone, id, named, label, description, reason, disabled, readOnly, force, className, mark }: ChoiceRow) {
  const notes = !!description || !!reason;
  const card = kind !== "line";
  const words = (
    <span className={cn("flex min-w-0 flex-col wrap-anywhere", card && "flex-1")}>
      <span id={named.labelId} className={cn("text-body", (card || lone) && "font-medium", disabled ? "text-fg-tertiary" : "text-fg")}>
        {label}
      </span>
      {notes && (
        <span id={named.descriptionId} className="flex flex-col text-small text-pretty">
          {description && <span className={disabled ? "text-fg-tertiary" : "text-fg-secondary"}>{description}</span>}
          {reason && <span className="text-fg-secondary">{reason}</span>}
        </span>
      )}
    </span>
  );
  return (
    <label
      htmlFor={id}
      data-choice-row=""
      {...(disabled ? { "data-disabled": "" } : {})}
      {...(force ? { "data-force": force } : {})}
      className={cn(
        disabled ? "cursor-not-allowed select-none" : readOnly ? "cursor-default" : "cursor-pointer select-none",
        card
          ? [
              "flex items-center gap-16 px-20 transition-control",
              kind === "row" ? "not-first:hairline-t" : PLATE,
              KAESO_SETTINGS_VARIANTS.row[notes ? "default" : "single"].classes,
              !disabled && "focus-ring-card-row-within",
              !disabled && !readOnly && "hover:bg-raised-hover active:bg-raised-pressed",
            ]
          : ["inline-flex min-h-32 items-start gap-10 py-6 coarse:min-h-44", !notes && "coarse:py-12"],
        className,
      )}
    >
      {card ? (
        <>
          {words}
          {mark}
        </>
      ) : (
        <>
          <span className="flex h-20 items-center">{mark}</span>
          {words}
        </>
      )}
    </label>
  );
}
