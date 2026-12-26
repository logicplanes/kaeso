import { useState, type ComponentProps } from "react";
import { Select, type StepDialog } from "@logicplanes/kaeso-ui";
import type { KeyRotate } from "~/api/generated/types";
import { t } from "~/i18n";
import { tRich } from "~/i18n/rich";
import { Named } from "./named";
import { useEdited } from "./unsaved";
import { ExpiryPicker, defaultExpiry, expiryRequest, type Expiry } from "./expiry-picker";

type DialogStep = ComponentProps<typeof StepDialog>["steps"][number];

export type Grace = "0" | "1" | "24" | "168";

export interface RotationChoices {
  grace: Grace;
  setGrace: (g: Grace) => void;
  expiry: Expiry;
  setExpiry: (e: Expiry) => void;
  date: Date | null;
  setDate: (d: Date | null) => void;
  ready: boolean;
  unsaved: ReturnType<typeof useEdited>;
  body: KeyRotate;
}

export function useRotationChoices(maxDays: number | null | undefined): RotationChoices {
  const [grace, setGrace] = useState<Grace>("24");
  const [picked, setExpiry] = useState<Expiry | null>(null);
  const [date, setDate] = useState<Date | null>(null);
  const expiry = picked ?? defaultExpiry(maxDays);
  return {
    grace,
    setGrace,
    expiry,
    setExpiry,
    date,
    setDate,
    ready: expiry !== "date" || date !== null,
    unsaved: useEdited([grace, picked, date]),
    body: { grace_hours: Number(grace), ...expiryRequest(expiry, date) },
  };
}

/** One form: when the old key stops, and when the new one does. */
export function rotationSteps(c: RotationChoices, name: string, maxDays: number | null | undefined, scope: "org" | "project"): DialogStep[] {
  return [
    {
      id: "rotate",
      description: tRich("kaeso.rotateKey.hint", "{name} gets a new secret; both work until the old one stops.", { name: <Named>{name}</Named> }),
      blockedReason: c.ready ? undefined : t("kaeso.createKey.pickDay", "Pick the day it expires"),
      content: (
        <div className="flex flex-col gap-16">
          <Select
            label={t("kaeso.rotateKey.oldStops", "The old key stops")}
            fullWidth
            value={c.grace}
            onValueChange={(v) => c.setGrace(v as Grace)}
            options={[
              { value: "0", label: t("kaeso.rotateKey.now", "Immediately") },
              { value: "1", label: t("kaeso.rotateKey.afterHour", "After 1 hour") },
              { value: "24", label: t("kaeso.rotateKey.afterDay", "After 24 hours") },
              { value: "168", label: t("kaeso.rotateKey.afterWeek", "After 7 days") },
            ]}
            description={c.grace === "0" ? t("kaeso.rotateKey.nowHint", "Apps still using the old key fail at once.") : undefined}
          />
          <ExpiryPicker
            label={t("kaeso.rotateKey.newExpires", "The new key expires")}
            value={c.expiry}
            onChange={c.setExpiry}
            date={c.date}
            onDateChange={c.setDate}
            maxDays={maxDays}
            scope={scope}
          />
        </div>
      ),
    },
  ];
}

export function rotatedHint(grace: Grace): string {
  if (grace === "0") return t("kaeso.rotateKey.rotatedNow", "Copy the new key now: it's shown once, and the old key has stopped working.");
  if (grace === "1") return t("kaeso.rotateKey.rotatedHour", "Copy the new key now: it's shown once, and the old key stops in 1 hour.");
  if (grace === "24") return t("kaeso.rotateKey.rotatedDay", "Copy the new key now: it's shown once, and the old key stops in 24 hours.");
  return t("kaeso.rotateKey.rotatedWeek", "Copy the new key now: it's shown once, and the old key stops in 7 days.");
}
