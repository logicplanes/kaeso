pub mod access;
pub mod more;
pub mod observe;
pub mod routing;
pub mod system;
pub mod values;
pub mod words;

use super::spec::Group;

// What `org` and `project` gain beside the `list` each already has.
pub fn org() -> Group {
    access::org()
}

pub fn project() -> Group {
    access::project()
}

pub fn groups() -> Vec<Group> {
    vec![
        access::member(),
        access::invite(),
        access::group(),
        access::role(),
        access::key(),
        access::service_account(),
        access::platform_key(),
        routing::provider(),
        routing::provider_key(),
        routing::model(),
        routing::alias(),
        routing::limit(),
        routing::agent_protection(),
        routing::session(),
        routing::price(),
        observe::usage(),
        observe::request(),
        observe::audit(),
        more::guardrail(),
        more::mcp_server(),
        more::prompt(),
        more::dataset(),
        more::eval(),
        more::source(),
        more::webhook(),
        more::shared_link(),
        more::security(),
        more::scim(),
        system::system(),
    ]
}
