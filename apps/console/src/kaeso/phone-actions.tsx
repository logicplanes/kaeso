import { Button, Menu, icons, type IconData } from "@logicplanes/kaeso-ui";
import { t } from "~/i18n";
import type { useReach } from "~/shell/on-press";

export interface PhoneAction {
  label: string;
  icon: IconData;
  disabled?: boolean;
  /** Why it is disabled, said under its name: a finger has no pointer to ask with. */
  reason?: string;
  /** None while its code is on the way, when it is disabled too. */
  onClick: (() => void) | undefined;
}

/**
 * What a page can do besides its one visible action: in the bar of a small window it waits behind one button, and a single one
 * stands there itself. `reach` comes from `useReach`, for what the actions open; a `Reach` around them would take the room a
 * last button gives back.
 */
export function PhoneActions({ items, reach }: { items: readonly PhoneAction[]; reach?: ReturnType<typeof useReach> }) {
  const [only] = items;
  if (!only) return null;
  if (items.length === 1)
    return (
      <Button
        size="sm"
        variant="ghost"
        icon={only.icon}
        aria-label={only.label}
        {...reach}
        disabled={only.disabled ?? false}
        {...(only.disabled && only.reason ? { disabledReason: only.reason } : {})}
        {...(only.onClick ? { onClick: only.onClick } : {})}
      />
    );
  return (
    <Menu>
      <Menu.Trigger>
        <Button size="sm" variant="ghost" icon={icons.more} aria-label={t("kaeso.moreActions", "More actions")} {...reach} />
      </Menu.Trigger>
      <Menu.Content align="end">
        {items.map(({ label, icon, disabled = false, reason, onClick }) => (
          <Menu.Item key={label} icon={icon} disabled={disabled} {...(disabled && reason ? { description: reason } : {})} {...(onClick ? { onClick } : {})}>
            {label}
          </Menu.Item>
        ))}
      </Menu.Content>
    </Menu>
  );
}
