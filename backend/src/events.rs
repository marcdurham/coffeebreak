//! The app-wide event log (`event_log` table) behind the admin "Activity
//! log" page: who did what, when, and from where.
//!
//! Every write endpoint records an [`Event`] through [`log`]. Logging is
//! best-effort — a failed insert is reported to the ops logs but never
//! fails the user's request. The table has no foreign keys and copies
//! names in at write time, so it can later move to its own database by
//! swapping the pool used here.

use std::future::{ready, Ready};

use actix_web::dev::Payload;
use actix_web::{FromRequest, HttpRequest};
use chrono::{DateTime, Utc};
use serde_json::json;
use shared::events::{event_log_limit, EventLogEntry, EventLogPage, EventLogQuery, EventType};
use sqlx::{PgPool, QueryBuilder, Row};
use uuid::Uuid;

use crate::error::ApiError;
use crate::util::time_ago;

/// Longest user agent kept; anything longer is truncated.
const MAX_USER_AGENT_LEN: usize = 300;

/// Where a request came from, for the log. Never fails to extract.
#[derive(Debug, Clone, Default)]
pub struct ClientInfo {
    /// The client's IP: the first `X-Forwarded-For` / `Forwarded` hop when
    /// behind the nginx proxy, else the peer address.
    pub ip: String,
    pub user_agent: String,
}

impl ClientInfo {
    pub fn from_request(req: &HttpRequest) -> Self {
        let ip = req
            .connection_info()
            .realip_remote_addr()
            .unwrap_or_default()
            .to_owned();
        let mut user_agent = req
            .headers()
            .get(actix_web::http::header::USER_AGENT)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .to_owned();
        if user_agent.len() > MAX_USER_AGENT_LEN {
            let mut cut = MAX_USER_AGENT_LEN;
            while !user_agent.is_char_boundary(cut) {
                cut -= 1;
            }
            user_agent.truncate(cut);
        }
        ClientInfo { ip, user_agent }
    }
}

impl FromRequest for ClientInfo {
    type Error = actix_web::Error;
    type Future = Ready<Result<Self, Self::Error>>;

    fn from_request(req: &HttpRequest, _: &mut Payload) -> Self::Future {
        ready(Ok(ClientInfo::from_request(req)))
    }
}

/// One event to record. Build with [`Event::new`] and the chained setters.
#[derive(Debug, Clone)]
pub struct Event {
    pub event_type: EventType,
    pub summary: String,
    pub actor_id: Option<Uuid>,
    pub actor_name: String,
    pub subject_type: &'static str,
    pub subject_id: String,
    pub subject_name: String,
    pub details: serde_json::Value,
}

impl Event {
    pub fn new(event_type: EventType, summary: impl Into<String>) -> Self {
        Event {
            event_type,
            summary: summary.into(),
            actor_id: None,
            actor_name: String::new(),
            subject_type: "",
            subject_id: String::new(),
            subject_name: String::new(),
            details: json!({}),
        }
    }

    /// Who did it. `id` is `None` for a failed sign-in with an unknown
    /// username (the `name` is then the username that was tried).
    pub fn actor(mut self, id: Option<Uuid>, name: impl Into<String>) -> Self {
        self.actor_id = id;
        self.actor_name = name.into();
        self
    }

    pub fn place(self, id: Uuid, name: impl Into<String>) -> Self {
        self.subject("place", id.to_string(), name)
    }

    pub fn user(self, id: Uuid, name: impl Into<String>) -> Self {
        self.subject("user", id.to_string(), name)
    }

    pub fn invite(self, code: impl Into<String>, name: impl Into<String>) -> Self {
        self.subject("invite", code, name)
    }

    fn subject(
        mut self,
        kind: &'static str,
        id: impl Into<String>,
        name: impl Into<String>,
    ) -> Self {
        self.subject_type = kind;
        self.subject_id = id.into();
        self.subject_name = name.into();
        self
    }

    pub fn details(mut self, details: serde_json::Value) -> Self {
        self.details = details;
        self
    }
}

/// Records `event`. Best-effort: errors are logged, never returned.
pub async fn log(pool: &PgPool, client: &ClientInfo, event: Event) {
    let result = sqlx::query(
        "INSERT INTO event_log (category, event_type, actor_id, actor_name, subject_type, \
         subject_id, subject_name, summary, details, ip, user_agent) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
    )
    .bind(event.event_type.category().as_str())
    .bind(event.event_type.as_str())
    .bind(event.actor_id)
    .bind(&event.actor_name)
    .bind(event.subject_type)
    .bind(&event.subject_id)
    .bind(&event.subject_name)
    .bind(&event.summary)
    .bind(&event.details)
    .bind(&client.ip)
    .bind(&client.user_agent)
    .execute(pool)
    .await;
    if let Err(e) = result {
        tracing::error!(
            error = %e,
            event_type = event.event_type.as_str(),
            summary = %event.summary,
            "failed to write event log entry"
        );
    }
}

/// One page of the log, newest first, filtered by `q`.
pub async fn list(pool: &PgPool, q: &EventLogQuery) -> Result<EventLogPage, ApiError> {
    let limit = event_log_limit(q.limit);
    let mut sql = QueryBuilder::new(
        "SELECT id, created_at, category, event_type, actor_name, subject_type, subject_id, \
         subject_name, summary, ip, user_agent FROM event_log WHERE TRUE",
    );
    if let Some(category) = q.category.as_deref().filter(|s| !s.is_empty()) {
        sql.push(" AND category = ").push_bind(category.to_owned());
    }
    if let Some(event_type) = q.event_type.as_deref().filter(|s| !s.is_empty()) {
        sql.push(" AND event_type = ")
            .push_bind(event_type.to_owned());
    }
    if let Some(text) = q.q.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let pattern = format!("%{}%", escape_like(text));
        sql.push(" AND (summary ILIKE ")
            .push_bind(pattern.clone())
            .push(" OR actor_name ILIKE ")
            .push_bind(pattern.clone())
            .push(" OR subject_name ILIKE ")
            .push_bind(pattern.clone())
            .push(" OR ip ILIKE ")
            .push_bind(pattern)
            .push(")");
    }
    if let Some(before) = q.before {
        sql.push(" AND id < ").push_bind(before);
    }
    // One extra row tells us whether an older page exists.
    sql.push(" ORDER BY id DESC LIMIT ").push_bind(limit + 1);

    let rows = sql.build().fetch_all(pool).await?;
    let has_more = rows.len() as i64 > limit;
    let now = Utc::now();
    let mut events = Vec::with_capacity(rows.len());
    for row in rows.into_iter().take(limit as usize) {
        let created_at: DateTime<Utc> = row.try_get("created_at")?;
        events.push(EventLogEntry {
            id: row.try_get("id")?,
            created_at: created_at.to_rfc3339(),
            time_ago: time_ago(created_at, now),
            category: row.try_get("category")?,
            event_type: row.try_get("event_type")?,
            actor_name: row.try_get("actor_name")?,
            subject_type: row.try_get("subject_type")?,
            subject_id: row.try_get("subject_id")?,
            subject_name: row.try_get("subject_name")?,
            summary: row.try_get("summary")?,
            ip: row.try_get("ip")?,
            user_agent: row.try_get("user_agent")?,
        });
    }
    let next_before = if has_more {
        events.last().map(|e| e.id)
    } else {
        None
    };
    Ok(EventLogPage {
        events,
        next_before,
    })
}

/// Escapes `%`, `_` and `\` so user text matches literally in `ILIKE`.
fn escape_like(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if matches!(c, '%' | '_' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// "Label: old → new" for one changed field, as shown in log summaries.
pub fn change_text(label: &str, old: &str, new: &str) -> String {
    format!(
        "{label}: {} → {}",
        shared::edit_value_display(old),
        shared::edit_value_display(new)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_like_escapes_wildcards() {
        assert_eq!(escape_like("50%_off\\"), "50\\%\\_off\\\\");
        assert_eq!(escape_like("plain"), "plain");
    }

    #[test]
    fn change_text_shows_empty_values() {
        assert_eq!(change_text("Hours", "", "7–5"), "Hours: (empty) → 7–5");
    }

    #[test]
    fn client_info_prefers_forwarded_for_and_truncates_user_agent() {
        let long_ua = "x".repeat(MAX_USER_AGENT_LEN + 50);
        let req = actix_web::test::TestRequest::default()
            .insert_header(("X-Forwarded-For", "203.0.113.7, 10.0.0.2"))
            .insert_header(("User-Agent", long_ua.as_str()))
            .to_http_request();
        let info = ClientInfo::from_request(&req);
        assert_eq!(info.ip, "203.0.113.7");
        assert_eq!(info.user_agent.len(), MAX_USER_AGENT_LEN);
    }
}
