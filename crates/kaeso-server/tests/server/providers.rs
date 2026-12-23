#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use axum::http::{Method, StatusCode};
use common::App;
use kaeso_core::provider::PROVIDERS;
use kaeso_testkit::services::TestServices;
use serde_json::{Value, json};

#[tokio::test]
async fn every_member_reads_each_provider_with_its_name_key_page_and_formats() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let org = owner.org_id.clone();
    let (member, _) = common::join(
        &app,
        &owner,
        json!({ "email": "lin@example.com", "role": "member" }),
        "Lin",
    )
    .await;

    let r = app
        .get(&format!("/orgs/{org}/providers"), &member)
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(r.body["has_more"], false);
    let console: Value = serde_json::from_str(include_str!(
        "../../../../apps/console/src/test/fixtures/providers.json"
    ))
    .unwrap();
    assert_eq!(
        r.body, console,
        "the console's tests read the list the gateway serves"
    );
    let listed = r.body["data"].as_array().unwrap();
    assert_eq!(
        listed.iter().map(|p| p["id"].clone()).collect::<Vec<_>>(),
        PROVIDERS.iter().map(|p| json!(p.id)).collect::<Vec<_>>()
    );
    let groq = listed.iter().find(|p| p["id"] == "groq").unwrap();
    assert_eq!(
        groq,
        &json!({
            "id": "groq",
            "name": "Groq",
            "custom": false,
            "takes_key": true,
            "hides_built_in": null,
            "key_page": { "url": "https://console.groq.com/keys", "label": "API Keys" },
            "key_prefix": "gsk_",
            "dialects": ["openai_chat"],
            "count_tokens": null,
            "embeddings": null,
            "rerank": null,
            "account": null,
            "service_account": null,
            "account_scope": null,
            "regions": null,
            "key_endpoint": null,
            "aws": null,
            "entra_id": null,
            "model_routes": [],
            "server": null,
        })
    );
    let mistral = listed.iter().find(|p| p["id"] == "mistral").unwrap();
    assert_eq!(mistral["key_prefix"], Value::Null);
    assert_eq!(mistral["embeddings"], "openai_embeddings");
    let cohere = listed.iter().find(|p| p["id"] == "cohere").unwrap();
    assert_eq!(cohere["rerank"], "cohere_rerank");
    let jina = listed.iter().find(|p| p["id"] == "jina").unwrap();
    assert_eq!(
        (
            &jina["name"],
            &jina["dialects"],
            &jina["embeddings"],
            &jina["rerank"],
            &jina["key_prefix"]
        ),
        (
            &json!("Jina AI"),
            &json!(["openai_embeddings"]),
            &json!("openai_embeddings"),
            &json!("jina_rerank"),
            &json!("jina_")
        )
    );
    assert_eq!(
        jina["key_page"],
        json!({ "url": "https://jina.ai/api-dashboard/key-manager", "label": "API key manager" })
    );
    let voyage = listed.iter().find(|p| p["id"] == "voyage").unwrap();
    assert_eq!(voyage["name"], "Voyage AI");
    assert_eq!(
        (
            &voyage["dialects"],
            &voyage["embeddings"],
            &voyage["rerank"],
            &voyage["count_tokens"],
            &voyage["key_prefix"]
        ),
        (
            &json!(["openai_embeddings"]),
            &json!("openai_embeddings"),
            &json!("voyage_rerank"),
            &Value::Null,
            &Value::Null
        )
    );
    assert_eq!(
        voyage["key_page"],
        json!({
            "url": "https://www.mongodb.com/docs/voyageai/management/api-keys/",
            "label": "Model API keys"
        })
    );
    let openai = listed.iter().find(|p| p["id"] == "openai").unwrap();
    assert_eq!(
        openai["dialects"],
        json!(["openai_responses", "openai_chat", "openai_embeddings"])
    );
    assert_eq!(openai["count_tokens"], "openai_responses");
    let vercel = listed.iter().find(|p| p["id"] == "vercel").unwrap();
    assert_eq!(
        vercel["dialects"],
        json!([
            "openai_chat",
            "openai_responses",
            "anthropic_messages",
            "openai_embeddings"
        ])
    );
    assert_eq!(vercel["count_tokens"], Value::Null);
    assert_eq!(vercel["key_prefix"], "vck_");
    let cohere = listed.iter().find(|p| p["id"] == "cohere").unwrap();
    assert_eq!(cohere["name"], "Cohere");
    assert_eq!(
        cohere["dialects"],
        json!(["openai_chat", "openai_embeddings"])
    );
    assert_eq!(cohere["count_tokens"], Value::Null);
    assert_eq!(cohere["key_prefix"], Value::Null);
    let alibaba = listed.iter().find(|p| p["id"] == "alibaba").unwrap();
    assert_eq!(alibaba["name"], "QwenCloud");
    assert_eq!(
        alibaba["dialects"],
        json!(["openai_chat", "anthropic_messages", "openai_embeddings"])
    );
    assert_eq!(alibaba["embeddings"], "openai_embeddings");
    assert_eq!(alibaba["key_prefix"], "sk-");
    let cerebras = listed.iter().find(|p| p["id"] == "cerebras").unwrap();
    assert_eq!(cerebras["name"], "Cerebras");
    assert_eq!(cerebras["dialects"], json!(["openai_chat"]));
    assert_eq!(cerebras["count_tokens"], Value::Null);
    assert_eq!(cerebras["embeddings"], Value::Null);
    assert_eq!(cerebras["key_prefix"], "csk-");
    let zai = listed.iter().find(|p| p["id"] == "zai").unwrap();
    assert_eq!(zai["name"], "Z.ai");
    assert_eq!(zai["dialects"], json!(["anthropic_messages"]));
    assert_eq!(zai["count_tokens"], Value::Null);
    assert_eq!(zai["embeddings"], Value::Null);
    assert_eq!(zai["key_prefix"], Value::Null);
    assert_eq!(
        zai["key_page"],
        json!({ "url": "https://z.ai/manage-apikey/apikey-list", "label": "API Keys" })
    );
    let minimax = listed.iter().find(|p| p["id"] == "minimax").unwrap();
    assert_eq!(minimax["name"], "MiniMax");
    assert_eq!(minimax["dialects"], json!(["anthropic_messages"]));
    assert_eq!(minimax["count_tokens"], Value::Null);
    assert_eq!(minimax["embeddings"], Value::Null);
    assert_eq!(minimax["key_prefix"], "sk-api-");
    let google = listed.iter().find(|p| p["id"] == "google").unwrap();
    assert_eq!(google["name"], "Google AI Studio");
    assert_eq!(google["dialects"], json!(["gemini", "gemini_embeddings"]));
    assert_eq!(google["count_tokens"], "gemini");
    assert_eq!(google["embeddings"], "gemini_embeddings");
    assert_eq!(google["key_prefix"], Value::Null);
    assert_eq!(
        google["key_page"],
        json!({ "url": "https://aistudio.google.com/apikey", "label": "API keys" })
    );
    let fireworks = listed.iter().find(|p| p["id"] == "fireworks-ai").unwrap();
    assert_eq!(fireworks["name"], "Fireworks AI");
    assert_eq!(
        fireworks["dialects"],
        json!(["openai_chat", "anthropic_messages", "openai_embeddings"])
    );
    assert_eq!(fireworks["count_tokens"], Value::Null);
    assert_eq!(fireworks["embeddings"], "openai_embeddings");
    assert_eq!(fireworks["key_prefix"], "fw_");
    let nebius = listed.iter().find(|p| p["id"] == "nebius").unwrap();
    assert_eq!(nebius["name"], "Nebius Token Factory");
    assert_eq!(
        nebius["dialects"],
        json!(["openai_chat", "openai_embeddings"])
    );
    assert_eq!(nebius["embeddings"], "openai_embeddings");
    assert_eq!(nebius["key_prefix"], Value::Null);
    let sambanova = listed.iter().find(|p| p["id"] == "sambanova").unwrap();
    assert_eq!(sambanova["name"], "SambaNova");
    assert_eq!(
        sambanova["dialects"],
        json!(["openai_chat", "anthropic_messages"])
    );
    assert_eq!(sambanova["count_tokens"], "anthropic_messages");
    assert_eq!(sambanova["embeddings"], Value::Null);
    let scaleway = listed.iter().find(|p| p["id"] == "scaleway").unwrap();
    assert_eq!(scaleway["name"], "Scaleway");
    assert_eq!(
        scaleway["dialects"],
        json!(["openai_chat", "openai_embeddings"])
    );
    assert_eq!(
        scaleway["key_page"],
        json!({ "url": "https://console.scaleway.com/iam/api-keys", "label": "IAM → API keys" })
    );
    let hugging_face = listed.iter().find(|p| p["id"] == "huggingface").unwrap();
    assert_eq!(hugging_face["name"], "Hugging Face");
    assert_eq!(
        hugging_face["dialects"],
        json!(["openai_chat", "anthropic_messages"])
    );
    assert_eq!(hugging_face["count_tokens"], Value::Null);
    assert_eq!(hugging_face["embeddings"], Value::Null);
    assert_eq!(hugging_face["key_prefix"], "hf_");
    assert_eq!(
        hugging_face["key_page"],
        json!({ "url": "https://huggingface.co/settings/tokens", "label": "Settings → Access Tokens" })
    );
    let nvidia = listed.iter().find(|p| p["id"] == "nvidia").unwrap();
    assert_eq!(nvidia["name"], "NVIDIA");
    assert_eq!(
        nvidia["dialects"],
        json!(["openai_chat", "openai_embeddings"])
    );
    assert_eq!(nvidia["count_tokens"], Value::Null);
    assert_eq!(nvidia["embeddings"], "openai_embeddings");
    assert_eq!(nvidia["key_prefix"], "nvapi-");
    assert_eq!(
        nvidia["key_page"],
        json!({ "url": "https://build.nvidia.com/settings/api-keys", "label": "API Keys" })
    );
    let baseten = listed.iter().find(|p| p["id"] == "baseten").unwrap();
    assert_eq!(baseten["name"], "Baseten");
    assert_eq!(baseten["dialects"], json!(["openai_chat"]));
    assert_eq!(baseten["count_tokens"], Value::Null);
    assert_eq!(baseten["embeddings"], Value::Null);
    assert_eq!(baseten["key_prefix"], Value::Null);
    assert_eq!(
        baseten["key_page"],
        json!({ "url": "https://app.baseten.co/settings/api_keys", "label": "Organization settings → API keys" })
    );
    let siliconflow = listed.iter().find(|p| p["id"] == "siliconflow").unwrap();
    assert_eq!(siliconflow["name"], "SiliconFlow");
    assert_eq!(
        siliconflow["dialects"],
        json!(["openai_chat", "openai_embeddings"])
    );
    assert_eq!(siliconflow["count_tokens"], Value::Null);
    assert_eq!(siliconflow["embeddings"], "openai_embeddings");
    assert_eq!(siliconflow["key_prefix"], "sk-");
    assert_eq!(
        siliconflow["key_page"],
        json!({ "url": "https://cloud.siliconflow.com/account/ak", "label": "API Keys" })
    );
    let cloudflare = listed
        .iter()
        .find(|p| p["id"] == "cloudflare-ai-gateway")
        .unwrap();
    assert_eq!(cloudflare["name"], "Cloudflare AI Gateway");
    assert_eq!(
        cloudflare["dialects"],
        json!([
            "openai_chat",
            "openai_responses",
            "anthropic_messages",
            "openai_embeddings"
        ])
    );
    assert_eq!(
        (
            &cloudflare["count_tokens"],
            &cloudflare["embeddings"],
            &cloudflare["key_prefix"]
        ),
        (&Value::Null, &json!("openai_embeddings"), &Value::Null)
    );
    assert_eq!(
        cloudflare["account_scope"],
        json!({
            "account_page": { "url": "https://developers.cloudflare.com/fundamentals/account/find-account-and-zone-ids/", "label": "Find account and zone IDs" },
            "gateway_header": "cf-aig-gateway-id"
        })
    );
    assert_eq!(cloudflare["service_account"], Value::Null);
    let standardcompute = listed
        .iter()
        .find(|p| p["id"] == "standardcompute")
        .unwrap();
    assert_eq!(standardcompute["name"], "Standard Compute");
    assert_eq!(standardcompute["dialects"], json!(["openai_chat"]));
    assert_eq!(
        (
            &standardcompute["count_tokens"],
            &standardcompute["embeddings"],
            &standardcompute["key_prefix"]
        ),
        (&Value::Null, &Value::Null, &Value::Null)
    );
    assert_eq!(
        standardcompute["key_page"],
        json!({ "url": "https://standardcompute.com/dashboard/api-keys", "label": "API Keys" })
    );
    let perplexity = listed.iter().find(|p| p["id"] == "perplexity").unwrap();
    assert_eq!(perplexity["name"], "Perplexity");
    assert_eq!(perplexity["dialects"], json!(["openai_chat"]));
    assert_eq!(
        (
            &perplexity["count_tokens"],
            &perplexity["embeddings"],
            &perplexity["key_prefix"]
        ),
        (&Value::Null, &Value::Null, &json!("pplx-"))
    );
    assert_eq!(
        perplexity["key_page"],
        json!({ "url": "https://console.perplexity.ai/project/keys", "label": "API Keys" })
    );
    let typesafe = listed.iter().find(|p| p["id"] == "typesafe").unwrap();
    assert_eq!(typesafe["name"], "TypeSafe");
    assert_eq!(typesafe["dialects"], json!(["system_one"]));
    assert_eq!(
        (
            &typesafe["count_tokens"],
            &typesafe["embeddings"],
            &typesafe["key_prefix"]
        ),
        (&Value::Null, &Value::Null, &Value::Null)
    );
    assert_eq!(
        typesafe["key_page"],
        json!({ "url": "https://console.typesafe.ai/keys", "label": "API keys" })
    );
    let azure = listed.iter().find(|p| p["id"] == "azure").unwrap();
    assert_eq!(azure["name"], "Azure");
    assert_eq!(
        azure["dialects"],
        json!(["openai_chat", "openai_responses", "openai_embeddings"])
    );
    assert_eq!(
        (
            &azure["count_tokens"],
            &azure["embeddings"],
            &azure["key_prefix"]
        ),
        (&Value::Null, &json!("openai_embeddings"), &Value::Null)
    );
    assert_eq!(
        azure["key_endpoint"],
        json!({
            "page": {
                "url": "https://learn.microsoft.com/en-us/azure/ai-services/authentication",
                "label": "Find the key and endpoint"
            },
            "hosts": [".openai.azure.com", ".services.ai.azure.com", ".cognitiveservices.azure.com"],
            "example": "https://example.openai.azure.com"
        })
    );
    let deepinfra = listed.iter().find(|p| p["id"] == "deepinfra").unwrap();
    assert_eq!(deepinfra["name"], "DeepInfra");
    assert_eq!(
        deepinfra["dialects"],
        json!(["openai_chat", "anthropic_messages", "openai_embeddings"])
    );
    assert_eq!(
        (
            &deepinfra["count_tokens"],
            &deepinfra["embeddings"],
            &deepinfra["key_prefix"]
        ),
        (&Value::Null, &json!("openai_embeddings"), &Value::Null)
    );
    assert_eq!(
        deepinfra["key_page"],
        json!({ "url": "https://deepinfra.com/dash/keys", "label": "API keys" })
    );
    let upstage = listed.iter().find(|p| p["id"] == "upstage").unwrap();
    assert_eq!(upstage["name"], "Upstage");
    assert_eq!(
        upstage["dialects"],
        json!(["openai_chat", "openai_embeddings"])
    );
    assert_eq!(
        (
            &upstage["count_tokens"],
            &upstage["embeddings"],
            &upstage["key_prefix"]
        ),
        (&Value::Null, &json!("openai_embeddings"), &Value::Null)
    );
    assert_eq!(
        upstage["key_page"],
        json!({ "url": "https://console.upstage.ai/api-keys", "label": "API keys" })
    );
    let ionos = listed.iter().find(|p| p["id"] == "ionos").unwrap();
    assert_eq!(ionos["name"], "IONOS AI Model Hub");
    assert_eq!(
        ionos["dialects"],
        json!(["openai_chat", "openai_embeddings"])
    );
    assert_eq!(
        (
            &ionos["count_tokens"],
            &ionos["embeddings"],
            &ionos["key_prefix"]
        ),
        (&Value::Null, &json!("openai_embeddings"), &Value::Null)
    );
    assert_eq!(
        ionos["key_page"],
        json!({ "url": "https://dcd.ionos.com", "label": "Management → Token Manager" })
    );
    let bedrock = listed.iter().find(|p| p["id"] == "amazon-bedrock").unwrap();
    assert_eq!(bedrock["name"], "Amazon Bedrock");
    assert_eq!(
        bedrock["dialects"],
        json!(["openai_chat", "anthropic_messages", "bedrock_converse"])
    );
    assert_eq!(
        (
            &bedrock["count_tokens"],
            &bedrock["embeddings"],
            &bedrock["key_prefix"]
        ),
        (&Value::Null, &Value::Null, &Value::Null)
    );
    assert_eq!(
        bedrock["key_page"],
        json!({ "url": "https://console.aws.amazon.com/bedrock/", "label": "API keys" })
    );
    assert_eq!(bedrock["regions"]["regions"][0], "us-east-1");
    let fal = listed.iter().find(|p| p["id"] == "fal").unwrap();
    assert_eq!(fal["name"], "fal");
    assert_eq!(fal["dialects"], json!(["fal"]));
    assert_eq!(
        (&fal["count_tokens"], &fal["embeddings"], &fal["key_prefix"]),
        (&Value::Null, &Value::Null, &Value::Null)
    );
    assert_eq!(
        fal["key_page"],
        json!({ "url": "https://fal.ai/dashboard/keys", "label": "API keys" })
    );
    let deepgram = listed.iter().find(|p| p["id"] == "deepgram").unwrap();
    assert_eq!(deepgram["name"], "Deepgram");
    assert_eq!(deepgram["dialects"], json!(["deepgram"]));
    assert_eq!(
        (
            &deepgram["count_tokens"],
            &deepgram["embeddings"],
            &deepgram["key_prefix"]
        ),
        (&Value::Null, &Value::Null, &Value::Null)
    );
    assert_eq!(
        deepgram["key_page"],
        json!({ "url": "https://console.deepgram.com", "label": "API Keys" })
    );

    let novita = listed.iter().find(|p| p["id"] == "novita-ai").unwrap();
    assert_eq!(novita["name"], "Novita AI");
    assert_eq!(
        novita["dialects"],
        json!(["openai_chat", "openai_embeddings"])
    );
    assert_eq!(
        (
            &novita["count_tokens"],
            &novita["embeddings"],
            &novita["key_prefix"]
        ),
        (&Value::Null, &json!("openai_embeddings"), &json!("sk_"))
    );
    assert_eq!(
        novita["key_page"],
        json!({ "url": "https://novita.ai/settings/key-management", "label": "Key Management" })
    );
    let volcengine = listed.iter().find(|p| p["id"] == "volcengine").unwrap();
    assert_eq!(volcengine["name"], "Volcengine Ark");
    assert_eq!(volcengine["dialects"], json!(["openai_chat"]));
    assert_eq!(
        (
            &volcengine["count_tokens"],
            &volcengine["embeddings"],
            &volcengine["key_prefix"]
        ),
        (&Value::Null, &Value::Null, &Value::Null)
    );
    assert_eq!(
        volcengine["key_page"],
        json!({ "url": "https://ark.volcengine.com/region:cn-beijing/apiKey", "label": "API Key 管理" })
    );
    let replicate = listed.iter().find(|p| p["id"] == "replicate").unwrap();
    assert_eq!(replicate["name"], "Replicate");
    assert_eq!(replicate["dialects"], json!(["replicate"]));
    assert_eq!(
        (
            &replicate["count_tokens"],
            &replicate["embeddings"],
            &replicate["key_prefix"]
        ),
        (&Value::Null, &Value::Null, &json!("r8_"))
    );
    assert_eq!(
        replicate["key_page"],
        json!({ "url": "https://replicate.com/account/api-tokens", "label": "API tokens" })
    );
    let cartesia = listed.iter().find(|p| p["id"] == "cartesia").unwrap();
    assert_eq!(cartesia["name"], "Cartesia");
    assert_eq!(cartesia["dialects"], json!(["cartesia"]));
    assert_eq!(
        (&cartesia["embeddings"], &cartesia["key_prefix"]),
        (&Value::Null, &json!("sk_car_"))
    );
    assert_eq!(
        cartesia["key_page"],
        json!({ "url": "https://play.cartesia.ai/keys", "label": "API Keys" })
    );
    let qianfan = listed.iter().find(|p| p["id"] == "qianfan").unwrap();
    assert_eq!(qianfan["name"], "Baidu Qianfan");
    assert_eq!(
        qianfan["dialects"],
        json!(["openai_chat", "anthropic_messages", "openai_embeddings"])
    );
    assert_eq!(
        (&qianfan["embeddings"], &qianfan["key_prefix"]),
        (&json!("openai_embeddings"), &Value::Null)
    );
    assert_eq!(
        qianfan["key_page"],
        json!({ "url": "https://console.bce.baidu.com/iam/#/iam/apikey/list", "label": "API Key" })
    );
    let assemblyai = listed.iter().find(|p| p["id"] == "assemblyai").unwrap();
    assert_eq!(assemblyai["name"], "AssemblyAI");
    assert_eq!(assemblyai["dialects"], json!(["assemblyai"]));
    assert_eq!(
        (&assemblyai["embeddings"], &assemblyai["key_prefix"]),
        (&Value::Null, &Value::Null)
    );
    let digitalocean = listed.iter().find(|p| p["id"] == "digitalocean").unwrap();
    assert_eq!(digitalocean["name"], "DigitalOcean");
    assert_eq!(
        digitalocean["dialects"],
        json!([
            "openai_chat",
            "openai_responses",
            "anthropic_messages",
            "openai_embeddings"
        ])
    );
    assert_eq!(
        (&digitalocean["embeddings"], &digitalocean["key_prefix"]),
        (&json!("openai_embeddings"), &json!("doo_v1_"))
    );
    assert_eq!(
        digitalocean["key_page"],
        json!({
            "url": "https://cloud.digitalocean.com/model-studio/manage-keys",
            "label": "Inference → Model Access Keys"
        })
    );
    let hetzner = listed.iter().find(|p| p["id"] == "hetzner").unwrap();
    assert_eq!(hetzner["name"], "Hetzner");
    assert_eq!(
        hetzner["dialects"],
        json!([
            "openai_chat",
            "openai_responses",
            "anthropic_messages",
            "openai_embeddings"
        ])
    );
    assert_eq!(
        (&hetzner["embeddings"], &hetzner["key_prefix"]),
        (&json!("openai_embeddings"), &json!("hit_"))
    );
    assert_eq!(
        hetzner["key_page"],
        json!({
            "url": "https://console.hetzner.com/create/inference-token",
            "label": "Project → Inference → Create Inference Token"
        })
    );
    let ovhcloud = listed.iter().find(|p| p["id"] == "ovhcloud").unwrap();
    assert_eq!(ovhcloud["name"], "OVHcloud AI Endpoints");
    assert_eq!(
        ovhcloud["dialects"],
        json!(["openai_chat", "openai_embeddings"])
    );
    assert_eq!(
        (
            &ovhcloud["count_tokens"],
            &ovhcloud["embeddings"],
            &ovhcloud["key_prefix"]
        ),
        (&Value::Null, &json!("openai_embeddings"), &Value::Null)
    );
    assert_eq!(
        ovhcloud["key_page"],
        json!({
            "url": "https://www.ovh.com/manager/#/public-cloud/",
            "label": "Public Cloud → AI Endpoints → API keys"
        })
    );
    let stepfun = listed.iter().find(|p| p["id"] == "stepfun-ai").unwrap();
    assert_eq!(stepfun["name"], "StepFun");
    assert_eq!(stepfun["dialects"], json!(["openai_chat"]));
    assert_eq!(
        (
            &stepfun["count_tokens"],
            &stepfun["embeddings"],
            &stepfun["key_prefix"]
        ),
        (&Value::Null, &Value::Null, &Value::Null)
    );
    assert_eq!(
        stepfun["key_page"],
        json!({ "url": "https://platform.stepfun.ai/interface-key", "label": "Interface Keys" })
    );
    let tokenhub = listed
        .iter()
        .find(|p| p["id"] == "tencent-tokenhub")
        .unwrap();
    assert_eq!(tokenhub["name"], "Tencent TokenHub");
    assert_eq!(
        tokenhub["dialects"],
        json!(["openai_chat", "anthropic_messages", "openai_embeddings"])
    );
    assert_eq!(
        (
            &tokenhub["count_tokens"],
            &tokenhub["embeddings"],
            &tokenhub["key_prefix"]
        ),
        (&Value::Null, &json!("openai_embeddings"), &Value::Null)
    );
    assert_eq!(
        tokenhub["key_page"],
        json!({
            "url": "https://console.cloud.tencent.com/tokenhub/apikey",
            "label": "API Key management"
        })
    );

    let venice = listed.iter().find(|p| p["id"] == "venice").unwrap();
    assert_eq!(venice["name"], "Venice");
    assert_eq!(
        venice["dialects"],
        json!(["openai_chat", "openai_embeddings"])
    );
    assert_eq!(
        (
            &venice["count_tokens"],
            &venice["embeddings"],
            &venice["key_prefix"]
        ),
        (&Value::Null, &json!("openai_embeddings"), &Value::Null)
    );
    assert_eq!(
        venice["key_page"],
        json!({ "url": "https://venice.ai/settings/api", "label": "API settings" })
    );
    let anonymous = app
        .call(Method::GET, &format!("/orgs/{org}/providers"), None, None)
        .await;
    assert_eq!(anonymous.status, StatusCode::UNAUTHORIZED);
}
