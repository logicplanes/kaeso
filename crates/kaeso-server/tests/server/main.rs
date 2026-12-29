mod account_hardening;
mod account_security;
mod accounts;
mod agent_protection;
mod agents;
mod alias_routes;
mod alias_spellings;
mod api_url;
mod app_handoff;
mod audio;
mod auth;
mod authorization;
mod availability;
mod avatars;
mod batches;
mod best_routes;
mod caches;
mod catalogue;
mod charged_costs;
mod classify_routes;
mod client_sessions;
mod common;
mod compression;
mod concurrent_changes;
mod configuration_reference;
mod continuity;
mod cors;
mod credentials;
mod custom_providers;
mod dashscope;
mod datasets;
mod decisions;
mod deepseek;
mod demo;
mod drills;
mod early_ends;
mod edge;
mod error_copy;
mod evals;
mod exchange_rates;
mod feedback;
mod gateway_overhead;
mod gemini_apps;
mod groups;
mod guardrail_endpoints;
mod guardrails;
mod images;
mod ingest;
mod install_in_trouble;
mod instance_users;
mod ip_allowlists;
mod jobs;
mod kaeso_feedback;
mod key_failures;
mod key_pools;
mod key_refusals;
mod key_rotation;
mod key_safeguards;
mod keys;
mod limit_scopes;
mod limit_windows;
mod limits;
mod lists_by_id;
mod log_parts;
mod logged_secrets;
mod logs;
mod logs_off;
mod mail_language;
mod managed_accounts;
mod masking;
mod mcp_connections;
mod mcp_person_connections;
mod mcp_portal;
mod mcp_servers_api;
mod mcp_tools;
mod member_keys;
mod message_batches;
mod metrics_emitted;
mod model_api;
mod model_lifecycle;
mod model_lines;
mod model_tokens;
mod native_dialects;
mod newer_release;
mod notification_dispatch;
mod notification_settings;
mod oidc;
mod openai_realtime;
mod operations;
mod org_deletion;
mod org_limits;
mod org_security;
mod otel;
mod overview;
mod overview_needs;
mod platform_coverage;
mod platform_keys;
mod playground;
mod playground_media;
mod portal_signin;
mod project_people;
mod project_prices;
mod prompts;
mod provider_alibaba;
mod provider_amazon_bedrock;
mod provider_assemblyai;
mod provider_azure;
mod provider_baseten;
mod provider_cartesia;
mod provider_cerebras;
mod provider_chatgpt;
mod provider_cloudflare_ai_gateway;
mod provider_cohere;
mod provider_deepgram;
mod provider_deepinfra;
mod provider_digitalocean;
mod provider_errors;
mod provider_fal;
mod provider_fireworks_ai;
mod provider_gemini_agent_platform;
mod provider_google;
mod provider_grok;
mod provider_groq;
mod provider_hetzner;
mod provider_huggingface;
mod provider_ionos;
mod provider_jina;
mod provider_minimax;
mod provider_mistral;
mod provider_moonshotai;
mod provider_nebius;
mod provider_novita_ai;
mod provider_nvidia;
mod provider_ollama_cloud;
mod provider_openrouter;
mod provider_orcarouter;
mod provider_ovhcloud;
mod provider_perplexity;
mod provider_qianfan;
mod provider_replicate;
mod provider_sambanova;
mod provider_scaleway;
mod provider_siliconflow;
mod provider_standardcompute;
mod provider_stepfun_ai;
mod provider_tencent_tokenhub;
mod provider_typesafe;
mod provider_upstage;
mod provider_venice;
mod provider_vercel;
mod provider_volcengine;
mod provider_voyage;
mod provider_xai;
mod provider_zai;
mod providers;
mod reads;
mod realtime;
mod reasoning;
mod request_encoding;
mod request_size;
mod rerank;
mod response_cache;
mod retries;
mod robots;
mod roles;
mod route_access;
mod route_credentials;
mod route_rights;
mod running_requests;
mod saml;
mod scim;
mod secure_headers;
mod session_limits;
mod session_routes;
mod session_stop;
mod settings_to_check;
mod setup_email;
mod shared_links;
mod sources;
mod spikes;
mod sso_groups;
mod stability;
mod stopping;
mod stored_responses;
mod streams;
mod tenancy;
mod thinking_binding;
mod thinking_signatures;
mod time_zone;
mod togetherai;
mod tool_arguments;
mod tool_call_logs;
mod unit_conditions;
mod updates;
mod usage;
mod usage_cost;
mod usage_estimates;
mod usage_report;
mod usage_split;
mod video_costs;
mod videos;
mod webhooks;
mod whats_new;
mod whole_lists;
mod without_mail;

#[test]
fn every_test_file_is_a_module_of_this_binary() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/server");
    let main = std::fs::read_to_string(folder.join("main.rs")).unwrap();
    let declared: Vec<&str> = main
        .lines()
        .filter_map(|line| line.strip_prefix("mod ")?.strip_suffix(';'))
        .collect();
    let mut left_out = Vec::new();
    for entry in std::fs::read_dir(&folder).unwrap() {
        let path = entry.unwrap().path();
        let is_module = if path.is_dir() {
            path.join("mod.rs").is_file()
        } else {
            path.extension().is_some_and(|e| e == "rs") && !path.ends_with("main.rs")
        };
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        if is_module && !declared.contains(&name.as_str()) {
            left_out.push(name);
        }
    }
    left_out.sort();
    assert!(
        declared.len() > 100,
        "only {} modules found in main.rs",
        declared.len()
    );
    assert!(
        left_out.is_empty(),
        "these files in tests/server are not compiled, so their tests never run; \
         add `mod <name>;` to tests/server/main.rs: {left_out:?}"
    );
}
