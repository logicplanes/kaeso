import { forwardRef, useState, type CSSProperties, type ReactNode } from "react";
import { cn } from "../../utils/cn.js";
import { useHydrating } from "../../hooks/use-hydrating.js";
import { useUiText } from "../../i18n/context.js";
import { Tooltip } from "../tooltip/tooltip.js";
import { AGENT_TILE, AgentBadge, AgentGlyph } from "./agent.js";
import { modelName } from "./model-name.js";
import { agentModel } from "./models.js";
import { swatchInk } from "./swatches.js";

export const KAESO_AVATAR_VARIANTS = {
  size: {
    20: { classes: "size-20 text-micro", description: "20px" },
    24: { classes: "size-24 text-micro", description: "24px: rows and the org switcher (default)" },
    28: { classes: "size-28 text-caption", description: "28px" },
    32: { classes: "size-32 text-caption", description: "32px" },
    40: { classes: "size-40 text-body", description: "40px: menus, profiles" },
  },
  kind: {
    person: { classes: "rounded-pill", description: "People are round" },
    org: { classes: "rounded-org", description: "Organizations and projects: a cut square, radius 6 (4 at 24px and under)" },
    agent: { classes: "bg-fill-3", description: "An agent acting for a person: one bot face on a square, the same for every agent" },
  },
} as const;
export const KAESO_AVATAR_DEFAULT_VARIANTS = { size: 24, kind: "person" } as const;

export function initials(name: string, max: 1 | 2 = 2): string {
  const parts = name.trim().split(/\s+/).filter(Boolean);
  if (parts.length === 0) return "?";
  const first = parts[0]?.[0] ?? "";
  return (max === 1 || parts.length < 2 ? first : first + (parts[parts.length - 1]?.[0] ?? "")).toUpperCase();
}

// A swatch's tile takes the letter colour that keeps 4.5:1 on it; any other colour keeps the ink's.
const tile = (color: string): CSSProperties => {
  const ink = swatchInk(color);
  return ink ? { backgroundColor: color, color: ink } : { backgroundColor: color };
};
// A colour tile carries one letter, a step larger than two would be, so it reads as the tile's mark.
const GLYPH = { 20: "text-caption", 24: "text-caption", 28: "text-body", 32: "text-body", 40: "text-title-sm" } as const;
// Initials move toward the part of the face a cut leaves whole, so the cut never takes a letter.
const BADGE_NUDGE = { 20: "me-2 mb-2", 24: "me-4 mb-4", 28: "me-4 mb-4", 32: "me-4 mb-4", 40: "me-6 mb-6" } as const;
const GROUP_NUDGE = { 20: "me-6", 24: "me-6", 28: "me-6", 32: "me-8", 40: "me-10" } as const;

export interface AvatarProps {
  name: string;
  src?: string | undefined;
  color?: string | undefined;
  size?: keyof typeof KAESO_AVATAR_VARIANTS.size | undefined;
  kind?: keyof typeof KAESO_AVATAR_VARIANTS.kind | undefined;
  agent?: { name: string; model: string } | undefined;
  decorative?: boolean | undefined;
  className?: string | undefined;
}

const Root = forwardRef<HTMLSpanElement, AvatarProps>(function Avatar(props, ref) {
  const { name, size = 24, kind = "person", agent, decorative, className } = props;
  const t = useUiText();
  if (kind === "agent") {
    return (
      <span
        ref={ref}
        {...(decorative ? { "aria-hidden": true } : { role: "img", "aria-label": name })}
        className={cn(
          "inline-flex shrink-0 items-center justify-center bg-fill-3 text-fg select-none forced-colors:outline forced-colors:-outline-offset-1",
          AGENT_TILE[size].classes,
          className,
        )}
      >
        <AgentGlyph size={size} />
      </span>
    );
  }
  if (agent) {
    const label =
      agentModel(agent.model) === "unknown"
        ? t("agentAttribution.withoutModel", "{name} via {agent}", { name, agent: agent.name })
        : t("agentAttribution.label", "{name} via {agent} ({model})", { name, agent: agent.name, model: modelName(agent.model, t) });
    return (
      <Tooltip content={label}>
        <AgentBadge ref={ref} size={size} label={label} className={className}>
          <Face {...props} agent={undefined} className={undefined} decorative nudge={BADGE_NUDGE[size]} />
        </AgentBadge>
      </Tooltip>
    );
  }
  return <Face ref={ref} {...props} />;
});
Root.displayName = "Avatar";

const Face = forwardRef<HTMLSpanElement, AvatarProps & { nudge?: string | undefined }>(function Face(
  { name, src, color, size = 24, kind = "person", decorative, className, nudge },
  ref,
) {
  const [failedSrc, setFailedSrc] = useState<string | undefined>(undefined);
  const hydrating = useHydrating();
  const pictured = !!src && src !== failedSrc;
  return (
    <span
      ref={ref}
      {...(color && !pictured ? { style: tile(color) } : {})}
      {...(decorative ? { "aria-hidden": true } : { role: "img", "aria-label": name })}
      className={cn(
        "relative inline-flex shrink-0 items-center justify-center overflow-hidden mark-fill font-semibold text-fg select-none forced-colors:outline forced-colors:-outline-offset-1",
        KAESO_AVATAR_VARIANTS.size[size].classes,
        KAESO_AVATAR_VARIANTS.kind[kind].classes,
        size <= 24 && kind === "org" && "rounded-avatar",
        color && !pictured && cn("text-on-ink", GLYPH[size]),
        className,
      )}
    >
      {pictured ? (
        <>
          <img
            ref={(img) => {
              // A server-rendered picture that failed before hydration fired its error event before React listened for it.
              if (hydrating && img?.complete && img.naturalWidth === 0) setFailedSrc(src);
            }}
            src={src}
            alt=""
            className="size-full object-cover image-outline"
            onError={() => setFailedSrc(src)}
          />
        </>
      ) : color ? (
        initials(name, 1)
      ) : nudge ? (
        <span className={nudge}>{initials(name, size === 20 ? 1 : 2)}</span>
      ) : (
        initials(name, size === 20 ? 1 : 2)
      )}
    </span>
  );
});
Face.displayName = "Avatar";

export interface AvatarGroupProps {
  people: { name: string; src?: string | undefined }[];
  size?: keyof typeof KAESO_AVATAR_VARIANTS.size | undefined;
  max?: number | undefined;
  className?: string | undefined;
  children?: ReactNode | undefined;
}

const GROUP_OVERLAP = { 20: 4, 24: 4, 28: 4, 32: 6, 40: 8 } as const;
const OVERLAP_CLASS = { 4: "-ms-4", 6: "-ms-6", 8: "-ms-8" } as const;
const GAP = 2;

function cutFor(size: number, overlap: number): CSSProperties {
  return {
    "--k-cut-x-ltr": `${1.5 * size - overlap}px`,
    "--k-cut-x-rtl": `${overlap - 0.5 * size}px`,
    "--k-cut-r": `${size / 2 + GAP}px`,
  } as CSSProperties;
}

export const Group = forwardRef<HTMLDivElement, AvatarGroupProps>(function AvatarGroup({ people, size = 24, max = 4, className, children }, ref) {
  const t = useUiText();
  const shown = people.slice(0, max);
  const rest = people.length - shown.length;
  const overlap = GROUP_OVERLAP[size];
  const items = shown.length + (rest > 0 ? 1 : 0);
  const slot = (i: number, child: ReactNode, key: string) => (
    <span
      key={key}
      className={cn("flex shrink-0 rounded-pill", i > 0 && OVERLAP_CLASS[overlap], i < items - 1 && "cutout")}
      style={i < items - 1 ? cutFor(size, overlap) : undefined}
    >
      {child}
    </span>
  );
  return (
    <div
      ref={ref}
      role="group"
      aria-label={people.map((p) => p.name).join(t("avatarGroup.listSeparator", ", "))}
      className={cn("flex items-center", className)}
    >
      {shown.map((p, i) =>
        slot(
          i,
          <Face name={p.name} {...(p.src ? { src: p.src } : {})} size={size} decorative {...(i < items - 1 ? { nudge: GROUP_NUDGE[size] } : {})} />,
          p.name + i,
        ),
      )}
      {rest > 0 &&
        slot(
          shown.length,
          <Tooltip
            content={people
              .slice(max)
              .map((p) => p.name)
              .join(t("avatarGroup.listSeparator", ", "))}
            shape="multiline"
          >
            <span
              className={cn(
                "inline-flex shrink-0 items-center justify-center rounded-pill mark-fill font-medium text-fg-secondary tabular forced-colors:outline forced-colors:-outline-offset-1",
                KAESO_AVATAR_VARIANTS.size[size].classes,
              )}
            >
              +{rest}
            </span>
          </Tooltip>,
          "rest",
        )}
      {children && <span className="ms-8 inline-flex items-center">{children}</span>}
    </div>
  );
});
Group.displayName = "Avatar.Group";

export const Avatar = Object.assign(Root, { Group });
