//! Values of the instance that help texts name, once for every language. The tests hold each to
//! the instance's own list, so the help never names one it doesn't know.

pub const ORG_ACTION: &str = "key.create";
pub const INSTANCE_ACTION: &str = "instance.settings_update";
pub const ERROR_KIND: &str = "rate_limited";
pub const REQUEST_SOURCES: [&str; 2] = ["api", "playground"];
pub const RIGHT: &str = "project.view";
pub const ORG_ROLE: &str = "developer";
pub const ORG_ROLE_LEFT_OUT: &str = "member";
pub const ORG_ROLE_NEVER_GIVEN: &str = "owner";
pub const PROJECT_ROLES: [&str; 3] = ["admin", "developer", "viewer"];

// The Platform API has no list of them to ask for; its document names them with the field.
pub const WEBHOOK_EVENTS: &str = "budget_alerts, limit_reached, agent_sessions, spikes, key_expiry, model_deprecated, model_shutdown_soon, model_lines, content_logging, mcp_servers, org_security, org_members, provider_keys, model_changes";

#[cfg(test)]
mod tests {
    use kaeso_core::rights::{OrgPreset, OrgRight, ProjectPreset, ProjectRight};
    use serde_json::Value;

    use super::*;

    fn read(path: &str) -> String {
        std::fs::read_to_string(format!("{}/../../{path}", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    // The gateway keeps its actions in one list, which the console's test reads the same way.
    #[test]
    fn the_actions_are_ones_the_audit_log_has() {
        let source = read("crates/kaeso-server/src/platform/audit.rs");
        let (_, list) = source.split_once("pub const ACTIONS = [").unwrap();
        let (list, _) = list.split_once("];").unwrap();
        let actions: Vec<&str> = list.split('"').skip(1).step_by(2).collect();
        assert!(actions.len() > 100, "{}", actions.len());
        for action in [ORG_ACTION, INSTANCE_ACTION] {
            assert!(actions.contains(&action), "{action}");
        }
        assert!(INSTANCE_ACTION.starts_with("instance."));
    }

    #[test]
    fn the_error_kind_is_one_the_gateway_logs() {
        let source = read("crates/kaeso-kpp/src/error.rs");
        assert!(
            source.contains(&format!("=> \"{ERROR_KIND}\"")),
            "{ERROR_KIND}"
        );
    }

    #[test]
    fn the_request_sources_are_ones_the_log_filters_by() {
        let document: Value = serde_json::from_str(&read("openapi.json")).unwrap();
        let described = document["paths"]["/platform/v1/orgs/{org}/projects/{project}/logs"]["get"]
            ["parameters"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == "source")
            .and_then(|p| p["description"].as_str())
            .unwrap();
        for source in REQUEST_SOURCES {
            assert!(described.contains(&format!("`{source}`")), "{source}");
        }
    }

    #[test]
    fn the_rights_and_roles_are_the_gateways() {
        assert!(
            ProjectRight::ALL.iter().any(|r| r.as_str() == RIGHT)
                || OrgRight::ALL.iter().any(|r| r.as_str() == RIGHT)
        );
        for role in [ORG_ROLE, ORG_ROLE_LEFT_OUT, ORG_ROLE_NEVER_GIVEN] {
            assert!(role.parse::<OrgPreset>().is_ok(), "{role}");
        }
        let project: Vec<&str> = ProjectPreset::ALL.iter().map(|r| r.as_str()).collect();
        assert_eq!(project, PROJECT_ROLES);
    }

    // A value typed into a text instead of taken from here would be held to nothing.
    #[test]
    fn no_help_text_names_a_value_of_its_own() {
        fn visit(command: &clap::Command, path: &str, into: &mut Vec<String>) {
            let here = format!("{path} {}", command.get_name());
            for arg in command.get_arguments() {
                let Some(help) = arg.get_help().map(ToString::to_string) else {
                    continue;
                };
                for after in help.split("such as ").skip(1) {
                    let word = after.split([' ', ',', ';', ')']).next().unwrap_or_default();
                    // `key.create`, `rate_limited`: how the instance spells its values.
                    let value = word.contains(['.', '_'])
                        && word
                            .chars()
                            .all(|c| c.is_ascii_lowercase() || matches!(c, '.' | '_'));
                    let ours = [ORG_ACTION, INSTANCE_ACTION, ERROR_KIND, RIGHT].contains(&word);
                    let address = ["kaeso.example.com", "example.com"].contains(&word);
                    if value && !ours && !address {
                        into.push(format!("{here} --{}: {word}", arg.get_id()));
                    }
                }
            }
            for inner in command.get_subcommands() {
                visit(inner, &here, into);
            }
        }
        let mut found = Vec::new();
        visit(&crate::cli::build(), "", &mut found);
        assert!(found.is_empty(), "{}", found.join("\n"));
    }
}
