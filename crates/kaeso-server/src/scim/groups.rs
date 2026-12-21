//! `/Groups`: the identity provider's groups, which become the organization's groups. A group a
//! sign-in's claim already named, by the same `externalId` or, when the provider sends none, by
//! the same `displayName`, is taken over rather than made twice; from then on SCIM alone sets its
//! members. A change of members applies what the group gives in the same transaction.

use std::collections::HashMap;

use axum::http::StatusCode;
use axum::response::Response;
use kaeso_core::id::{GroupId, OrgId, UserId};
use kaeso_store::pg::groups::{self as store, Group, Taken};
use serde_json::{Value, json};
use uuid::Uuid;

use super::{
    Asked, GROUP_SCHEMA, ScimError, ScimResult, Scope, body_json, filter, operations, page,
    rfc3339, scim_json,
};
use crate::platform::audit::{Action, system_event};
use crate::services::groups::{LISTED_IN_AUDIT, MAX_NAME, regrant};
use crate::state::AppState;

fn view(scope: &Scope, g: &Group, members: &[Uuid]) -> Value {
    let id = g.id.to_string();
    json!({
        "schemas": [GROUP_SCHEMA],
        "id": id,
        "externalId": g.external_id,
        "displayName": g.display_name,
        "members": members.iter().map(|m| json!({ "value": UserId::from_uuid(*m).to_string() })).collect::<Vec<_>>(),
        "meta": {
            "resourceType": "Group",
            "created": rfc3339(g.created_at),
            "lastModified": rfc3339(g.updated_at),
            "location": scope.location("Groups", &id),
        }
    })
}

fn unknown(id: &str) -> ScimError {
    ScimError::not_found(format!("No group found with id '{id}'."))
}

async fn find(db: &mut sqlx::PgConnection, scope: &Scope, id: &str) -> ScimResult<Group> {
    let parsed: Uuid = id.parse().map_err(|_| unknown(id))?;
    store::lock(db, scope.org, parsed)
        .await?
        .filter(|g| g.source == store::SCIM)
        .ok_or_else(|| unknown(id))
}

/// The users a `members` value names, by their Kaeso ids; other values are left out.
fn members_of(value: &Value) -> Vec<Uuid> {
    let one = |m: &Value| {
        m.get("value")
            .and_then(Value::as_str)
            .and_then(|v| v.parse::<UserId>().ok())
            .map(|u| u.uuid())
    };
    match value {
        Value::Array(list) => list.iter().filter_map(one).collect(),
        Value::Object(_) => one(value).into_iter().collect(),
        _ => Vec::new(),
    }
}

fn add(members: &mut Vec<Uuid>, more: Vec<Uuid>) {
    for m in more {
        if !members.contains(&m) {
            members.push(m);
        }
    }
}

fn display_name(v: &Value) -> ScimResult<String> {
    v.as_str()
        .map(str::trim)
        .filter(|n| !n.is_empty() && n.chars().count() <= MAX_NAME)
        .map(str::to_owned)
        .ok_or_else(|| {
            ScimError::bad(
                "invalidValue",
                "`displayName` must be a name of 1 to 256 characters.",
            )
        })
}

fn external_id(v: &Value) -> ScimResult<Option<String>> {
    match v {
        Value::Null => Ok(None),
        Value::String(s) if s.trim().is_empty() => Ok(None),
        Value::String(s) if s.trim().chars().count() <= MAX_NAME => Ok(Some(s.trim().to_owned())),
        _ => Err(ScimError::bad(
            "invalidValue",
            "`externalId` must be a string of up to 256 characters.",
        )),
    }
}

fn conflict(t: Taken) -> ScimError {
    ScimError::conflict(
        Some("uniqueness"),
        match t {
            Taken::Name => "Another group has this displayName.",
            Taken::ExternalId => "Another group has this externalId.",
        },
    )
}

fn listed(users: &[Uuid]) -> Value {
    json!({
        "users": users.iter().take(LISTED_IN_AUDIT).map(|u| UserId::from_uuid(*u).to_string()).collect::<Vec<_>>(),
        "count": users.len(),
        "via": "scim",
    })
}

/// Writes the group with exactly `members`, of the people the organization knows, and records
/// what changed in its audit log.
async fn save(
    state: &AppState,
    scope: &Scope,
    mut tx: sqlx::Transaction<'_, sqlx::Postgres>,
    g: &Group,
    before: Option<&Group>,
    members: &[Uuid],
    status: StatusCode,
) -> ScimResult<Response> {
    let written = match before {
        None => store::insert(&mut *tx, g).await?,
        Some(_) => store::update(&mut *tx, g).await?,
    };
    written.map_err(conflict)?;
    let members = store::known(&mut *tx, scope.org, members).await?;
    let (joined, left) =
        store::set_members(&mut tx, scope.org, g.id, &members, g.updated_at).await?;
    let org = Some(OrgId::from_uuid(scope.org));
    let target = ("group", GroupId::from_uuid(g.id).to_string());
    let shown = |g: &Group| json!({ "name": g.display_name, "external_id": g.external_id, "source": g.source });
    let changed = before.is_none_or(|b| {
        b.display_name != g.display_name || b.external_id != g.external_id || b.source != g.source
    });
    if changed {
        let mut after = shown(g);
        if let Some(o) = after.as_object_mut() {
            o.insert("via".into(), "scim".into());
        }
        let action = if before.is_none() {
            Action::GroupCreate
        } else {
            Action::GroupUpdate
        };
        system_event(
            &mut tx,
            org,
            action,
            Some(target.clone()),
            before.map(shown),
            Some(after),
            g.updated_at,
        )
        .await?;
    }
    for (action, users) in [
        (Action::GroupMemberAdd, &joined),
        (Action::GroupMemberRemove, &left),
    ] {
        if !users.is_empty() {
            system_event(
                &mut tx,
                org,
                action,
                Some(target.clone()),
                None,
                Some(listed(users)),
                g.updated_at,
            )
            .await?;
        }
    }
    let changed: Vec<Uuid> = joined.iter().chain(&left).copied().collect();
    let regranted = regrant(&mut tx, scope.org, &changed, g.updated_at).await?;
    tx.commit().await?;
    regranted.forget(state).await;
    Ok(scim_json(status, &view(scope, g, &members)))
}

pub(super) async fn list(state: &AppState, scope: &Scope, asked: &Asked) -> ScimResult<Response> {
    let wanted = filter(asked.query.as_deref(), &["displayName", "externalId"])?;
    let groups: Vec<Group> = store::of_scim(&state.pg, scope.org)
        .await?
        .into_iter()
        .filter(|g| match &wanted {
            Some(("displayName", v)) => g.display_name.eq_ignore_ascii_case(v),
            Some((_, v)) => g.external_id.as_deref() == Some(v.as_str()),
            None => true,
        })
        .collect();
    let ids: Vec<Uuid> = groups.iter().map(|g| g.id).collect();
    let mut members: HashMap<Uuid, Vec<Uuid>> = HashMap::new();
    for (group, user) in store::members_of_groups(&state.pg, scope.org, &ids).await? {
        members.entry(group).or_default().push(user);
    }
    let all = groups
        .iter()
        .map(|g| view(scope, g, members.get(&g.id).map_or(&[][..], Vec::as_slice)))
        .collect();
    Ok(page(asked.query.as_deref(), all))
}

pub(super) async fn get(state: &AppState, scope: &Scope, id: &str) -> ScimResult<Response> {
    let mut db = state.pg.acquire().await?;
    let g = find(&mut db, scope, id).await?;
    let members = store::member_ids(&mut *db, scope.org, g.id).await?;
    Ok(scim_json(StatusCode::OK, &view(scope, &g, &members)))
}

pub(super) async fn create(state: &AppState, scope: &Scope, asked: &Asked) -> ScimResult<Response> {
    let body = body_json(asked)?;
    let now = state.clock.now();
    let name = display_name(body.get("displayName").unwrap_or(&Value::Null))?;
    let external = external_id(body.get("externalId").unwrap_or(&Value::Null))?;
    let members = members_of(body.get("members").unwrap_or(&Value::Null));
    let mut tx = state.pg.begin().await?;
    store::lock_org(&mut *tx, scope.org).await?;
    match store::sso_match(&mut *tx, scope.org, external.as_deref(), &name).await? {
        Some(before) => {
            let g = Group {
                display_name: name,
                external_id: external,
                source: store::SCIM.to_owned(),
                synced_at: Some(now),
                updated_at: now,
                ..before.clone()
            };
            save(
                state,
                scope,
                tx,
                &g,
                Some(&before),
                &members,
                StatusCode::CREATED,
            )
            .await
        }
        None => {
            let g = Group {
                id: Uuid::now_v7(),
                org_id: scope.org,
                display_name: name,
                external_id: external,
                source: store::SCIM.to_owned(),
                synced_at: Some(now),
                created_at: now,
                updated_at: now,
            };
            save(state, scope, tx, &g, None, &members, StatusCode::CREATED).await
        }
    }
}

pub(super) async fn replace(
    state: &AppState,
    scope: &Scope,
    id: &str,
    asked: &Asked,
) -> ScimResult<Response> {
    let body = body_json(asked)?;
    let mut tx = state.pg.begin().await?;
    store::lock_org(&mut *tx, scope.org).await?;
    let before = find(&mut tx, scope, id).await?;
    let now = state.clock.now();
    let g = Group {
        display_name: display_name(body.get("displayName").unwrap_or(&Value::Null))?,
        external_id: match body.get("externalId") {
            Some(v) => external_id(v)?.or_else(|| before.external_id.clone()),
            None => before.external_id.clone(),
        },
        synced_at: Some(now),
        updated_at: now,
        ..before.clone()
    };
    let members = members_of(body.get("members").unwrap_or(&Value::Null));
    save(
        state,
        scope,
        tx,
        &g,
        Some(&before),
        &members,
        StatusCode::OK,
    )
    .await
}

/// `members[value eq "usr_…"]`, as Okta and Entra ID name one member to remove.
fn member_in_path(path: &str) -> Option<Uuid> {
    let inner = path.strip_prefix("members[")?.strip_suffix(']')?;
    let (_, value) = inner.split_once(" eq ")?;
    value
        .trim()
        .trim_matches('"')
        .parse::<UserId>()
        .ok()
        .map(|u| u.uuid())
}

pub(super) async fn patch(
    state: &AppState,
    scope: &Scope,
    id: &str,
    asked: &Asked,
) -> ScimResult<Response> {
    let ops = operations(asked)?;
    let mut tx = state.pg.begin().await?;
    store::lock_org(&mut *tx, scope.org).await?;
    let before = find(&mut tx, scope, id).await?;
    let mut g = before.clone();
    let mut members = store::member_ids(&mut *tx, scope.org, g.id).await?;
    for (op, path, value) in ops {
        let lower = path.as_deref().map(str::to_ascii_lowercase);
        match (op.as_str(), lower.as_deref()) {
            ("add", Some("members")) => add(&mut members, members_of(&value)),
            ("replace", Some("members")) => members = members_of(&value),
            ("remove", Some("members")) if value.is_null() => members.clear(),
            ("remove", Some("members")) => {
                let gone = members_of(&value);
                members.retain(|m| !gone.contains(m));
            }
            ("remove", Some(p)) if p.starts_with("members[") => {
                if let Some(gone) = path.as_deref().and_then(member_in_path) {
                    members.retain(|m| *m != gone);
                }
            }
            (_, Some("displayname")) => g.display_name = display_name(&value)?,
            (_, Some("externalid")) => g.external_id = external_id(&value)?,
            ("add" | "replace", None) => {
                if let Some(name) = value.get("displayName") {
                    g.display_name = display_name(name)?;
                }
                if let Some(external) = value.get("externalId") {
                    g.external_id = external_id(external)?;
                }
                if let Some(more) = value.get("members") {
                    if op == "add" {
                        add(&mut members, members_of(more));
                    } else {
                        members = members_of(more);
                    }
                }
            }
            _ => {}
        }
    }
    let now = state.clock.now();
    g.synced_at = Some(now);
    g.updated_at = now;
    save(
        state,
        scope,
        tx,
        &g,
        Some(&before),
        &members,
        StatusCode::OK,
    )
    .await
}

pub(super) async fn delete(state: &AppState, scope: &Scope, id: &str) -> ScimResult<Response> {
    let mut tx = state.pg.begin().await?;
    store::lock_org(&mut *tx, scope.org).await?;
    let g = find(&mut tx, scope, id).await?;
    let members = store::member_ids(&mut *tx, scope.org, g.id).await?;
    let limits = crate::services::groups::limits_of(&mut tx, scope.org, g.id).await?;
    store::delete(&mut *tx, scope.org, g.id).await?;
    let regranted = regrant(&mut tx, scope.org, &members, state.clock.now()).await?;
    let mut before = listed(&members);
    if let Some(o) = before.as_object_mut() {
        o.insert("name".into(), g.display_name.clone().into());
        o.insert("external_id".into(), g.external_id.clone().into());
        // Its limits go with it.
        if !limits.is_empty() {
            o.insert("limits".into(), limits.clone().into());
        }
    }
    system_event(
        &mut tx,
        Some(OrgId::from_uuid(scope.org)),
        Action::GroupDelete,
        Some(("group", GroupId::from_uuid(g.id).to_string())),
        Some(before),
        None,
        state.clock.now(),
    )
    .await?;
    tx.commit().await?;
    regranted.forget(state).await;
    if !limits.is_empty() {
        crate::services::limits::forget_org(state, scope.org).await;
    }
    let mut resp = Response::new(axum::body::Body::empty());
    *resp.status_mut() = StatusCode::NO_CONTENT;
    Ok(resp)
}
