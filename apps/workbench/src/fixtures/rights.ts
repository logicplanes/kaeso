import type { RightsGroup, RoleOption } from "@logicplanes/kaeso-ui";

export const PROJECT_GROUPS: RightsGroup[] = [
  {
    label: "Project",
    description: "The project's name, settings and picture.",
    rights: [
      { code: "project.view", label: "View project", description: "See the project and its settings", granted: true },
      {
        code: "project.update",
        label: "Edit project",
        description: "Rename it and change its settings and picture",
        granted: false,
        requires: ["project.view"],
      },
      {
        code: "project.archive",
        label: "Archive project",
        description: "Archive the project and every key in it",
        granted: false,
        sensitive: true,
        requires: ["project.update"],
      },
    ],
  },
  {
    label: "Keys",
    description: "API keys of members and service accounts.",
    rights: [
      { code: "keys.own.create", label: "Create own keys", description: "Create user keys for themselves", granted: true },
      { code: "keys.all.view", label: "View every key", description: "See every key in the project, never its secret", granted: true },
      { code: "keys.all.manage", label: "Manage every key", description: "Disable or archive anyone's keys", granted: false, requires: ["keys.all.view"] },
      {
        code: "keys.platform_access.grant",
        label: "Give platform access",
        description: "Let a new key call the Platform API",
        granted: false,
        sensitive: true,
        requires: ["keys.all.manage"],
      },
    ],
  },
  {
    label: "Models",
    description: "Models, aliases and routing.",
    rights: [
      { code: "models.view", label: "View models", description: "See configured models, aliases and routing", granted: true },
      { code: "models.manage", label: "Manage models", description: "Change models, aliases and routing", granted: false, requires: ["models.view"] },
      {
        code: "playground.use",
        label: "Use the Playground",
        description: "Call the project's models from the console",
        granted: true,
        requires: ["models.view"],
      },
    ],
  },
  {
    label: "Logs",
    description: "Request logs and their content.",
    rights: [
      { code: "logs.metadata.view", label: "View logs", description: "Model, tokens, cost, latency and status of each request", granted: true },
      {
        code: "logs.content.view",
        label: "View request content",
        description: "Prompts and outputs of each request",
        granted: false,
        sensitive: true,
        requires: ["logs.metadata.view"],
      },
      { code: "logs.export", label: "Export logs", description: "Download logs as a file", granted: false, sensitive: true, requires: ["logs.metadata.view"] },
    ],
  },
  {
    label: "Members",
    description: "Who is in the project and what they can do.",
    rights: [
      { code: "project.members.view", label: "View members", description: "See project members and their roles", granted: true },
      {
        code: "project.members.add",
        label: "Add members",
        description: "Add organization members to the project",
        granted: false,
        requires: ["project.members.view"],
      },
      {
        code: "project.members.roles.update",
        label: "Change roles",
        description: "Give members another project role",
        granted: false,
        requires: ["project.members.view"],
      },
      {
        code: "project.members.remove",
        label: "Remove members",
        description: "Take members out of the project",
        granted: false,
        requires: ["project.members.view"],
      },
    ],
  },
];

export const ORG_ROLES: RoleOption[] = [
  {
    value: "owner",
    label: "Owner",
    description: "Holds every right, now and in future releases; only owners manage owners.",
    hint: "46 rights",
    disabled: true,
    disabledReason: "Only owners can make someone an owner",
  },
  {
    value: "admin",
    label: "Admin",
    description: "Manages the organization and every project, except deleting it, transferring ownership and changing billing.",
    hint: "43 rights",
  },
  { value: "billing", label: "Billing", description: "Manages billing and sees usage and costs across all projects.", hint: "11 rights" },
  {
    value: "developer",
    label: "Developer",
    description: "Creates projects and sees usage, costs, provider keys and MCP servers; works in the projects they are added to.",
    hint: "12 rights",
  },
  { value: "member", label: "Member", description: "Sees the organization and its members; works in the projects they are added to.", hint: "3 rights" },
  { value: "finance", label: "Finance", description: "Reads costs and budgets to check invoices.", custom: true, hint: "6 rights" },
];

export const PROJECT_ROLES: RoleOption[] = [
  { value: "admin", label: "Admin", description: "Manages the project: members, keys, service accounts, models, tools, limits, logs and settings." },
  {
    value: "developer",
    label: "Developer",
    description: "Calls models and tools, chooses the project's tools, and reads the project, including prompts and outputs.",
  },
  {
    value: "viewer",
    label: "Viewer",
    description: "Reads the project's settings, models, tools, limits, keys, usage and log metadata, and uses its tools.",
  },
];

export function withGrants(groups: RightsGroup[], granted: Record<string, string[]>): RightsGroup[] {
  return groups.map((g) => ({
    ...g,
    rights: g.rights.map((r) => {
      const sources = Object.entries(granted)
        .filter(([, codes]) => codes.includes(r.code))
        .map(([label]) => ({ label, detail: label.includes("·") ? "Project role" : "Organization role" }));
      return { ...r, granted: sources.length > 0, sources };
    }),
  }));
}
