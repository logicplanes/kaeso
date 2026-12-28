import { Avatar, icons, type AvatarProps } from "@logicplanes/kaeso-ui";
import type { PartyLabel } from "./party";

const ICONS: Partial<Record<string, AvatarProps["icon"]>> = { api_key: icons.key, org_platform_key: icons.key, system: icons.instance };

/** The mark of whoever owns or did something: a person's picture, or the icon of what acts by itself, so that a service account never looks like a person. */
export function PartyAvatar({
  kind,
  label,
  size = 20,
  agent,
  decorative = true,
}: { kind: string; label: Pick<PartyLabel, "name" | "avatarUrl"> } & Pick<AvatarProps, "size" | "agent" | "decorative">) {
  const person = kind === "user" || kind === "agent";
  return (
    <Avatar name={label.name} {...(person ? { src: label.avatarUrl, agent } : { kind: "service", icon: ICONS[kind] })} size={size} decorative={decorative} />
  );
}
