use std::collections::BTreeSet;

pub const CORE: &str = "core";
pub const ALL: &str = "all";

#[derive(Debug)]
pub struct Toolset {
    pub name: &'static str,
    pub summary: &'static str,
}

pub const TOOLSETS: &[Toolset] = &[
    Toolset {
        name: CORE,
        summary: "Organizations and projects, usage, the request log and the requests running now, and a project's models, aliases and keys; always listed",
    },
    Toolset {
        name: "logs",
        summary: "How things are right now and what needs somebody, usage split into its largest groups, and the request log in depth: errors, client sessions, exports, tool calls, feedback, log settings and deletions",
    },
    Toolset {
        name: "models",
        summary: "A project's models and model lines, the prices it pays for them, the model catalogue, deprecations and lifecycle",
    },
    Toolset {
        name: "aliases",
        summary: "Alias routes: create, change, delete and trace them",
    },
    Toolset {
        name: "keys",
        summary: "API keys, service accounts, sources, key policies and platform keys",
    },
    Toolset {
        name: "limits",
        summary: "Limits and budgets of organizations and projects",
    },
    Toolset {
        name: "guardrails",
        summary: "Guardrails and the projects they check",
    },
    Toolset {
        name: "caching",
        summary: "The response cache and stored responses",
    },
    Toolset {
        name: "prompts",
        summary: "The prompt library: prompts, versions, labels and usage",
    },
    Toolset {
        name: "evals",
        summary: "Datasets and evals",
    },
    Toolset {
        name: "mcp",
        summary: "MCP servers, their tools, and a project's MCP portal and tool access",
    },
    Toolset {
        name: "members",
        summary: "Members, invites, groups, roles, rights and agents of organizations and projects",
    },
    Toolset {
        name: "providers",
        summary: "Provider keys and custom providers",
    },
    Toolset {
        name: "settings",
        summary: "Organization, project and account settings: security, webhooks, shared links, audit logs, avatars, archiving",
    },
    Toolset {
        name: "instance",
        summary: "The instance, for instance admins: users, organizations, settings, audit log and updates",
    },
];

// The tools most jobs start with: finding an org and project, reading usage and the request log,
// seeing what runs now, and seeing what a project offers. They stay small, since clients send every listed tool's
// schema with each model call.
pub const CORE_TOOLS: &[&str] = &[
    "get_me_memberships",
    "get_org_projects",
    "get_project",
    "get_org_usage",
    "get_org_usage_span",
    "get_org_usage_timeline",
    "get_project_usage",
    "get_project_usage_span",
    "get_project_usage_timeline",
    "get_project_logs",
    "get_project_log",
    "get_project_logs_running",
    "get_project_models",
    "get_project_aliases",
    "get_project_keys",
    super::stats::TOOL,
];

// A tool belongs to the first toolset with a route that starts its name after the method; the
// order puts narrow routes (`org_limits_models`) before the wide ones that would take them.
const ROUTES: &[(&str, &[&str])] = &[
    ("instance", &["instance"]),
    (
        "logs",
        &[
            "project_logs",
            "project_log",
            "org_logs",
            "org_overview",
            "project_overview",
            "org_usage_split",
            "project_usage_split",
        ],
    ),
    ("prompts", &["project_prompts", "project_prompt"]),
    (
        "evals",
        &[
            "project_datasets",
            "project_dataset",
            "project_evals",
            "project_eval",
        ],
    ),
    (
        "models",
        &[
            "project_models",
            "project_model",
            "project_lines",
            "project_line",
            "project_deprecations",
            "project_deprecation",
            "org_deprecations",
            "org_limits_models",
            "project_prices",
            "project_price",
        ],
    ),
    ("aliases", &["project_aliases", "project_alias"]),
    (
        "limits",
        &[
            "project_limits",
            "project_limit",
            "project_agent_protection",
            "project_sessions",
            "project_session",
            "project_search_cap",
            "org_limits",
            "org_limit",
        ],
    ),
    (
        "guardrails",
        &["project_guardrails", "org_guardrails", "org_guardrail"],
    ),
    (
        "caching",
        &[
            "project_response_cache",
            "org_response_cache",
            "project_stored_responses",
            "org_stored_responses",
        ],
    ),
    (
        "keys",
        &[
            "project_keys",
            "project_key",
            "project_member_key_provisions",
            "project_service_accounts",
            "org_service_accounts",
            "project_service_account",
            "project_sources",
            "project_source",
            "me_keys",
            "me_key",
            "org_platform_keys",
            "org_platform_key",
        ],
    ),
    (
        "mcp",
        &[
            "org_mcp_servers",
            "org_mcp_server",
            "project_mcp_servers",
            "project_tools",
            "project_tool",
            "project_tool_access",
            "project_portal_grants",
            "project_portal_grant",
        ],
    ),
    (
        "members",
        &[
            "org_members",
            "org_member",
            "org_invites",
            "org_invite",
            "org_groups",
            "org_group",
            "org_roles",
            "org_role",
            "org_rights",
            "org_right",
            "org_agents",
            "project_members",
            "project_member",
            "project_right",
            "project_my_rights",
        ],
    ),
    (
        "providers",
        &[
            "org_credentials",
            "org_credential",
            "org_custom_providers",
            "org_custom_provider",
            "org_providers",
        ],
    ),
    ("settings", &["org", "project", "me"]),
];

fn starts_route(bare: &str, route: &str) -> bool {
    bare.strip_prefix(route)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('_'))
}

pub fn of(tool: &str) -> &'static str {
    if CORE_TOOLS.contains(&tool) {
        return CORE;
    }
    let bare = tool.split_once('_').map_or(tool, |(_, rest)| rest);
    ROUTES
        .iter()
        .find(|(_, routes)| routes.iter().any(|r| starts_route(bare, r)))
        .map_or("settings", |(name, _)| name)
}

pub fn named(name: &str) -> Option<&'static str> {
    TOOLSETS.iter().map(|t| t.name).find(|n| *n == name)
}

// The toolsets a connection lists: always `core`, plus those its URL names and those the agent
// turned on; `all` lists every tool.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Chosen {
    pub all: bool,
    pub sets: BTreeSet<&'static str>,
}

impl Chosen {
    // A name Kaeso doesn't know is left out, so a URL written for a newer or older gateway still
    // connects.
    pub fn parse<'a>(names: impl IntoIterator<Item = &'a str>) -> Chosen {
        let mut out = Chosen::default();
        for name in names {
            let name = name.trim();
            if name.eq_ignore_ascii_case(ALL) {
                out.all = true;
            } else if let Some(n) = named(&name.to_ascii_lowercase()) {
                out.sets.insert(n);
            }
        }
        out
    }

    pub fn from_query(query: Option<&str>) -> Chosen {
        let mut out = Chosen::default();
        for (k, v) in url::form_urlencoded::parse(query.unwrap_or_default().as_bytes()) {
            if k == "toolsets" {
                out.add(&Chosen::parse(v.split(',')));
            }
        }
        out
    }

    pub fn add(&mut self, other: &Chosen) {
        self.all |= other.all;
        self.sets.extend(other.sets.iter().copied());
    }

    pub fn lists(&self, tool: &str) -> bool {
        let set = of(tool);
        self.all || set == CORE || self.sets.contains(set)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::tools::catalogue;

    #[test]
    fn every_tool_has_one_toolset_and_every_toolset_has_tools() {
        let mut seen = BTreeSet::new();
        for t in catalogue().all() {
            let set = of(&t.name);
            assert!(named(set).is_some(), "{} in {set}", t.name);
            seen.insert(set);
        }
        let names: BTreeSet<&str> = TOOLSETS.iter().map(|t| t.name).collect();
        assert_eq!(seen, names, "a toolset without tools");
        for name in CORE_TOOLS {
            assert!(
                *name == crate::mcp::stats::TOOL || catalogue().get(name).is_some(),
                "{name}"
            );
        }
    }

    #[test]
    fn tools_land_in_the_toolset_of_their_route() {
        for (tool, set) in [
            ("get_project_logs", "core"),
            ("get_project_logs_running", "core"),
            ("get_project_logs_errors", "logs"),
            ("get_project_logs_sessions", "logs"),
            ("get_org_logs_settings", "logs"),
            ("get_org_overview", "logs"),
            ("get_project_usage_split", "logs"),
            ("get_org_limits_models", "models"),
            ("patch_org_limit", "limits"),
            ("post_project_aliases_trace", "aliases"),
            ("put_project_key_allowed_networks", "keys"),
            ("post_project_member_key_provisions", "keys"),
            ("post_project_key_provision_revoke", "keys"),
            ("get_me_key_provisions", "keys"),
            ("post_org_platform_key_archive", "keys"),
            ("get_project_my_rights", "members"),
            ("get_org_right_grantors", "members"),
            ("post_org_custom_provider_detection", "providers"),
            ("get_project_usage_cost", "settings"),
            ("patch_project_search_cap", "limits"),
            ("delete_org", "settings"),
            ("get_me", "settings"),
            ("post_instance_kpmr_sync", "instance"),
            ("get_project_prompt_version", "prompts"),
            ("post_project_dataset_items_from_logs", "evals"),
        ] {
            assert_eq!(of(tool), set, "{tool}");
        }
    }

    #[test]
    fn a_connection_names_its_toolsets_in_the_url() {
        let c = Chosen::from_query(Some("toolsets=logs,%20Prompts,nope&x=1&toolsets=keys"));
        assert!(!c.all);
        assert_eq!(
            c.sets.iter().copied().collect::<Vec<_>>(),
            ["keys", "logs", "prompts"]
        );
        assert!(c.lists("get_project_logs_errors"));
        assert!(c.lists("get_project_usage"));
        assert!(!c.lists("get_org_limits"));
        assert!(Chosen::from_query(Some("toolsets=all")).lists("get_instance_users"));
        assert_eq!(Chosen::from_query(None), Chosen::default());
        assert!(Chosen::default().lists("show_usage_stats"));
    }
}
