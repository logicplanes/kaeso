use std::sync::{Arc, LazyLock, Mutex};

use axum::http::{HeaderMap, StatusCode, header};
use axum::response::IntoResponse;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::{Signer, SigningKey};
use serde_json::Value;
use sha2::{Digest, Sha256};

const KEY_ID: &str = "kaeso-tests";

static KEY: LazyLock<SigningKey> = LazyLock::new(|| SigningKey::from_bytes(&[42; 32]));

pub static PUBLIC_KEYS: LazyLock<String> = LazyLock::new(|| {
    format!(
        "{KEY_ID}:{}",
        STANDARD.encode(KEY.verifying_key().to_bytes())
    )
});

static ML_DSA: LazyLock<aws_lc_rs::signature::PqdsaKeyPair> = LazyLock::new(|| {
    aws_lc_rs::signature::PqdsaKeyPair::from_seed(
        &aws_lc_rs::signature::ML_DSA_87_SIGNING,
        &[42; 32],
    )
    .unwrap()
});

// The ML-DSA-87 half of the test signer, in the key list form an operator adds.
pub static ML_DSA_KEY: LazyLock<String> = LazyLock::new(|| {
    use aws_lc_rs::signature::KeyPair as _;
    format!(
        "{KEY_ID}:ml-dsa-87:{}",
        STANDARD.encode(ML_DSA.public_key().as_ref())
    )
});

pub fn sign(body: &[u8]) -> String {
    format!(
        "keyid={KEY_ID}, ed25519={}",
        STANDARD.encode(KEY.sign(body).to_bytes())
    )
}

// KPMR's second header once it signs with ML-DSA-87 too; `kpmr-signature` stays as it was.
pub fn signatures(body: &[u8]) -> String {
    let mut sig = vec![0; 4627];
    let n = ML_DSA.sign(body, &mut sig).unwrap();
    format!(
        "ed25519={KEY_ID}:{}, ml-dsa-87={KEY_ID}:{}",
        STANDARD.encode(KEY.sign(body).to_bytes()),
        STANDARD.encode(&sig[..n])
    )
}

// The built-in snapshot with every model still served: a test that uses one must not start
// failing on the day its provider shuts it down, nor with the KPMR refresh that says so. A test
// about retiring sets its own status and days.
pub fn built_in() -> Value {
    let mut doc: Value = serde_json::from_str(kaeso_core::kpmr::EMBEDDED).unwrap();
    let providers = doc["providers"].as_object_mut().unwrap();
    for provider in providers.values_mut() {
        for model in provider["models"].as_object_mut().unwrap().values_mut() {
            if model["status"] == "retired" {
                model["status"] = Value::from("deprecated");
            }
            if model["lifecycle"].is_object() {
                model["lifecycle"]["shutdown_on"] = Value::Null;
            }
        }
    }
    doc
}

pub fn snapshot() -> Arc<kaeso_core::kpmr::Catalogue> {
    static SNAPSHOT: LazyLock<Arc<kaeso_core::kpmr::Catalogue>> = LazyLock::new(|| {
        let mut snapshot = kaeso_core::kpmr::embedded().unwrap();
        for provider in snapshot.providers.values_mut() {
            for model in provider.models.values_mut() {
                if model.status.as_deref() == Some("retired") {
                    model.status = Some("deprecated".to_owned());
                }
                if let Some(lifecycle) = &mut model.lifecycle {
                    lifecycle.shutdown_on = None;
                }
            }
        }
        Arc::new(snapshot)
    });
    Arc::clone(&SNAPSHOT)
}

pub fn model<'a>(doc: &'a mut Value, provider: &str, model: &str) -> &'a mut Value {
    &mut doc["providers"][provider]["models"][model]
}

pub struct Served {
    pub status: u16,
    pub body: String,
    pub signed: bool,
    pub ml_dsa: bool,
    pub not_modified: usize,
    pub retry_after: Option<&'static str>,
    pub gzip: bool,
    pub encodings_asked: Vec<String>,
}

impl Served {
    pub fn new(body: String) -> Arc<Mutex<Served>> {
        Arc::new(Mutex::new(Served {
            status: 200,
            body,
            signed: true,
            ml_dsa: false,
            not_modified: 0,
            retry_after: None,
            gzip: false,
            encodings_asked: Vec::new(),
        }))
    }
}

pub async fn serve(served: Arc<Mutex<Served>>) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let router = axum::Router::new().route(
        "/v1/catalogue",
        axum::routing::get(move |headers: HeaderMap| {
            let served = served.clone();
            async move {
                let mut s = served.lock().unwrap();
                let etag = format!("\"{}\"", STANDARD.encode(Sha256::digest(s.body.as_bytes())));
                let asked = headers
                    .get(header::IF_NONE_MATCH)
                    .and_then(|v| v.to_str().ok());
                if s.status == 200 && asked == Some(etag.as_str()) {
                    s.not_modified += 1;
                    return (StatusCode::NOT_MODIFIED, [(header::ETAG, etag)]).into_response();
                }
                if let Some(asked) = headers
                    .get(header::ACCEPT_ENCODING)
                    .and_then(|v| v.to_str().ok())
                {
                    s.encodings_asked.push(asked.to_owned());
                }
                let body = if s.gzip {
                    let mut gz =
                        flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
                    std::io::Write::write_all(&mut gz, s.body.as_bytes()).unwrap();
                    gz.finish().unwrap()
                } else {
                    s.body.clone().into_bytes()
                };
                let mut reply = (
                    StatusCode::from_u16(s.status).unwrap(),
                    [(header::ETAG, etag)],
                    body,
                )
                    .into_response();
                if s.gzip {
                    reply
                        .headers_mut()
                        .insert(header::CONTENT_ENCODING, "gzip".parse().unwrap());
                }
                if let Some(after) = s.retry_after {
                    reply
                        .headers_mut()
                        .insert(header::RETRY_AFTER, after.parse().unwrap());
                }
                if s.signed {
                    reply
                        .headers_mut()
                        .insert("kpmr-signature", sign(s.body.as_bytes()).parse().unwrap());
                }
                if s.signed && s.ml_dsa {
                    reply.headers_mut().insert(
                        "kpmr-signatures",
                        signatures(s.body.as_bytes()).parse().unwrap(),
                    );
                }
                reply
            }
        }),
    );
    tokio::spawn(async move { axum::serve(listener, router).await });
    format!("http://{addr}/v1/catalogue")
}
