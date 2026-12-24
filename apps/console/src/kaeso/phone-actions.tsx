import { Button, Menu, icons, type IconData } from "@logicplanes/kaeso-ui";
import { t } from "~/i18n";

export interface PhoneAction {
  label: string;
  icon: IconData;
  disabled?: boolean;
  /** Why it is disabled, said under its name: a finger has no pointer to ask with. */
  reason?: string;
  onClick: () => void;
}

/** What a page can do besides its one visible action: beside a phone's title it all waits behind one button. */
export function PhoneActions({ items }: { items: readonly PhoneAction[] }) {
  if (!items.length) return null;
  return (
    <Menu>
      <Menu.Trigger>
        <Button size="sm" variant="ghost" icon={icons.more} aria-label={t("kaeso.moreActions", "More actions")} className="-mr-8" />
      </Menu.Trigger>
      <Menu.Content align="end">
        {items.map(({ label, icon, disabled = false, reason, onClick }) => (
          <Menu.Item key={label} icon={icon} disabled={disabled} {...(disabled && reason ? { description: reason } : {})} onClick={onClick}>
            {label}
          </Menu.Item>
        ))}
      </Menu.Content>
    </Menu>
  );
}
