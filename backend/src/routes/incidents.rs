use axum::{extract::Path, extract::Query, extract::State, Json};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::auth::CurrentUser;
use crate::error::ApiError;
use crate::models::{attach_latest, latest_updates, Incident, StatusUpdate, WithLatest};
use crate::state::AppState;
use crate::status_pages::Scope;

#[derive(Serialize)]
pub struct IncidentDetail {
    #[serde(flatten)]
    incident: Incident,
    updates: Vec<StatusUpdate>,
}

const DEFAULT_LIMIT: i64 = 50;
const MAX_LIMIT: i64 = 500;

/// Optional range for the history pages: incidents created at or after
/// `from` and before `to`, newest first.
#[derive(Deserialize)]
pub struct ListQuery {
    from: Option<DateTime<Utc>>,
    to: Option<DateTime<Utc>>,
    limit: Option<i64>,
}

pub async fn list(
    State(state): State<AppState>,
    scope: Scope,
    Query(query): Query<ListQuery>,
) -> Result<Json<Vec<WithLatest<Incident>>>, ApiError> {
    Ok(Json(load_list(&state, &scope, query).await?))
}

/// Every incident, also those on other status pages, for the panel.
pub async fn list_all(
    State(state): State<AppState>,
    user: CurrentUser,
    Query(query): Query<ListQuery>,
) -> Result<Json<Vec<WithLatest<Incident>>>, ApiError> {
    user.require("incidents.view")?;
    Ok(Json(load_list(&state, &Scope::Everything, query).await?))
}

async fn load_list(
    state: &AppState,
    scope: &Scope,
    query: ListQuery,
) -> Result<Vec<WithLatest<Incident>>, ApiError> {
    let limit = query.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
    let mut rows: Vec<Incident> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"
        SELECT * FROM incidents
        WHERE ($1::timestamptz IS NULL OR created_at >= $1)
          AND ($2::timestamptz IS NULL OR created_at < $2)
          AND {}
        ORDER BY created_at DESC
        LIMIT $3
        "#,
        scope.event_sql("incidents")
    )))
    .bind(query.from)
    .bind(query.to)
    .bind(limit)
    .fetch_all(&state.db)
    .await?;
    for row in &mut rows {
        if let Some(services) = &row.affected_services {
            row.affected_services = Some(scope.keep(&state.db, services).await?);
        }
    }

    let ids: Vec<i64> = rows.iter().map(|row| row.id).collect();
    let latest = latest_updates(&state.db, "incident_updates", "incident_id", &ids).await;
    Ok(attach_latest(rows, |row| row.id, latest))
}

pub async fn get(
    State(state): State<AppState>,
    scope: Scope,
    Path(id): Path<i64>,
) -> Result<Json<IncidentDetail>, ApiError> {
    Ok(Json(load_one(&state, &scope, id).await?))
}

/// One incident with all its services, for the panel.
pub async fn get_any(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
) -> Result<Json<IncidentDetail>, ApiError> {
    user.require("incidents.view")?;
    Ok(Json(load_one(&state, &Scope::Everything, id).await?))
}

async fn load_one(state: &AppState, scope: &Scope, id: i64) -> Result<IncidentDetail, ApiError> {
    let mut incident: Incident = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT * FROM incidents WHERE id = $1 AND {}",
        scope.event_sql("incidents")
    )))
    .bind(id)
    .fetch_optional(&state.db)
    .await?
    .ok_or(ApiError::NotFound)?;
    if let Some(services) = &incident.affected_services {
        incident.affected_services = Some(scope.keep(&state.db, services).await?);
    }

    let updates: Vec<StatusUpdate> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        r#"
        SELECT u.id, u.status, u.message, u.created_at,
            COALESCE((
                SELECT array_agg(s.name ORDER BY g.sort_order NULLS LAST, s.sort_order)
                FROM services s
                LEFT JOIN groups g ON g.id = s.group_id
                WHERE s.id = ANY(u.affected_services) AND {}
            ), '{{}}') AS services
        FROM incident_updates u
        WHERE u.incident_id = $1
        ORDER BY u.created_at DESC
        "#,
        scope.service_sql()
    )))
    .bind(id)
    .fetch_all(&state.db)
    .await?;

    Ok(IncidentDetail { incident, updates })
}
