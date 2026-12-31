use axum::Json;
use axum::extract::State;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use kaeso_store::pg::{announcements as store, users};
use kaeso_update::announcement::{Language, is_sha256};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::profile::UserLocale;
use crate::platform::access::Ctx;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::params::{Path, Query};
use crate::services::announcements as service;
use crate::state::AppState;

#[derive(Debug, Serialize, ToSchema)]
#[schema(description = "The one button of an announcement beside Close.")]
pub struct AnnouncementButton {
    #[doc = "What stands on it."]
    #[schema(example = "Tell us what you need")]
    pub label: String,
    #[doc = "Where it leads, an `https` address."]
    #[schema(example = "https://kaeso.app/survey")]
    pub url: String,
}

#[derive(Debug, Serialize, ToSchema)]
#[schema(description = "Something Kaeso's maintainers announce, in one language.")]
pub struct AnnouncementView {
    #[doc = "Its id."]
    #[schema(example = "3f1c2b7e-5a44-4c1d-9a6e-0b8f2d7c9e10")]
    pub id: Uuid,
    #[doc = "The title."]
    #[schema(example = "A good start into 2027")]
    pub title: String,
    #[doc = "The text, in Markdown without HTML; every link is `https`. A picture stands between empty lines as `![description](picture:<sha256>)` and is read at `me/announcements/pictures/{hash}`."]
    pub text: String,
    #[doc = "The SHA-256 of the large picture above the title; `null` when it has none."]
    pub picture: Option<String>,
    #[doc = "What that picture shows, for people who can't see it."]
    pub picture_description: Option<String>,
    #[doc = "Its button; `null` when it has none."]
    pub button: Option<AnnouncementButton>,
}

#[derive(Debug, Serialize, ToSchema)]
#[schema(description = "What Kaeso's maintainers announce and the signed-in user hasn't seen.")]
pub struct AnnouncementsView {
    #[doc = "Newest first. Each is shown until it is marked as seen or its last day has passed; an account younger than an announcement never gets it."]
    pub announcements: Vec<AnnouncementView>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AnnouncementsQuery {
    #[doc = "The language to answer in; the user's own when it is left out, and English when that is `auto`."]
    pub locale: Option<UserLocale>,
}

#[utoipa::path(
    get,
    path = "/me/announcements",
    summary = "What Kaeso's maintainers announce that the signed-in user hasn't seen.",
    description = "Announcements come from the server the release list comes from, are signed by a key of their own that the gateway checks, and are kept by the gateway, pictures included. Nobody is told who saw one.",
    tag = "me",
    params(AnnouncementsQuery),
    responses((status = 200, body = AnnouncementsView))
)]
pub async fn list(
    State(state): State<AppState>,
    ctx: Ctx,
    Query(query): Query<AnnouncementsQuery>,
) -> ApiResult<Json<AnnouncementsView>> {
    let user = ctx.user_id()?.uuid();
    let locale = match query.locale {
        Some(locale) => locale,
        None => UserLocale::from_stored(users::get_locale(&state.pg, user).await?.as_deref()),
    };
    let language = match locale {
        UserLocale::De => Language::German,
        UserLocale::ZhCn => Language::Chinese,
        UserLocale::En | UserLocale::Auto => Language::English,
    };
    let announcements = service::unseen(&state, user, language)
        .await?
        .into_iter()
        .map(|a| AnnouncementView {
            id: a.id,
            title: a.words.title,
            text: a.words.text,
            picture: a.picture,
            picture_description: a.words.picture,
            button: a.words.button.map(|b| AnnouncementButton {
                label: b.label,
                url: b.url,
            }),
        })
        .collect();
    Ok(Json(AnnouncementsView { announcements }))
}

#[utoipa::path(
    post,
    path = "/me/announcements/{id}/seen",
    summary = "Records that the signed-in user saw an announcement, on all their devices.",
    tag = "me",
    params(("id" = Uuid, Path, description = "The announcement.")),
    responses((status = 204, description = "Seen; also when there is no such announcement any more."))
)]
pub async fn seen(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    store::see(&state.pg, ctx.user_id()?.uuid(), id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    get,
    path = "/me/announcements/pictures/{hash}",
    summary = "A picture of an announcement, by its hash.",
    tag = "me",
    params(("hash" = String, Path, description = "The picture's SHA-256, from the announcement.")),
    responses((status = 200, description = "The image", content_type = "image/webp"))
)]
pub async fn picture(
    State(state): State<AppState>,
    Path(hash): Path<String>,
) -> ApiResult<Response> {
    if !is_sha256(&hash) || !service::shown(&state).await? {
        return Err(ApiError::not_found("picture"));
    }
    let picture = store::picture(&state.pg, &hash, state.clock.now())
        .await?
        .ok_or_else(|| ApiError::not_found("picture"))?;
    let content_type = HeaderValue::from_str(&picture.content_type).map_err(ApiError::internal)?;
    Ok((
        [
            (header::CONTENT_TYPE, content_type),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static("private, max-age=86400"),
            ),
            (
                header::X_CONTENT_TYPE_OPTIONS,
                HeaderValue::from_static("nosniff"),
            ),
        ],
        picture.data,
    )
        .into_response())
}
