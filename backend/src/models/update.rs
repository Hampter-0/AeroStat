use chrono::{DateTime, Utc};
use serde::Serialize;

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct StatusUpdate {
    pub id: i64,
    pub status: String,
    pub message: String,
    pub created_at: DateTime<Utc>,
    /// Names of the services the incident or maintenance covered when this
    /// update was posted. Only filled in on the public detail pages.
    #[sqlx(default)]
    pub services: Vec<String>,
}

/// The newest update of an incident or maintenance, for the history lists.
#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct LatestUpdate {
    #[serde(skip)]
    pub parent_id: i64,
    pub status: String,
    pub message: String,
    pub created_at: DateTime<Utc>,
    #[serde(skip)]
    pub total: i64,
}

/// An entry in a history list with its newest update and how many came
/// before it.
#[derive(Debug, Serialize)]
pub struct WithLatest<T: Serialize> {
    #[serde(flatten)]
    pub item: T,
    pub latest_update: Option<LatestUpdate>,
    pub previous_updates: i64,
}

/// The newest update per parent. `table` is incident_updates or
/// maintenance_updates and `column` the matching parent id column.
pub async fn latest_updates(
    db: &sqlx::PgPool,
    table: &str,
    column: &str,
    ids: &[i64],
) -> std::collections::HashMap<i64, LatestUpdate> {
    let query = format!(
        r#"
        SELECT DISTINCT ON ({column}) {column} AS parent_id, status, message, created_at,
            COUNT(*) OVER (PARTITION BY {column}) AS total
        FROM {table}
        WHERE {column} = ANY($1)
        ORDER BY {column}, created_at DESC, id DESC
        "#
    );
    let rows: Vec<LatestUpdate> = sqlx::query_as(sqlx::AssertSqlSafe(query))
        .bind(ids)
        .fetch_all(db)
        .await
        .unwrap_or_default();
    rows.into_iter().map(|row| (row.parent_id, row)).collect()
}

/// Puts each item next to its newest update.
pub fn attach_latest<T: Serialize>(
    items: Vec<T>,
    id: impl Fn(&T) -> i64,
    mut latest: std::collections::HashMap<i64, LatestUpdate>,
) -> Vec<WithLatest<T>> {
    items
        .into_iter()
        .map(|item| {
            let update = latest.remove(&id(&item));
            let previous_updates = update.as_ref().map(|u| u.total - 1).unwrap_or(0);
            WithLatest {
                item,
                latest_update: update,
                previous_updates,
            }
        })
        .collect()
}
