//! The admin event log's vocabulary: every kind of event the backend
//! records in `event_log`, grouped into the categories the admin log page
//! filters by. The backend writes [`EventType::as_str`] /
//! [`EventCategory::as_str`] into the table; the frontend uses the labels
//! and icons to render it.

use serde::{Deserialize, Serialize};

/// A filterable group of event types, shown as a chip on the log page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventCategory {
    /// Sign-ins (password and Google), failed attempts, sign-outs and
    /// registrations.
    SignIn,
    /// Changes people make to their own account.
    Account,
    /// Places added, edited, deleted or promoted from OpenStreetMap.
    Place,
    Rating,
    /// Places saved to or removed from a saved list.
    Saved,
    Invite,
    /// Actions taken from the admin tools.
    Admin,
}

impl EventCategory {
    pub const ALL: [EventCategory; 7] = [
        EventCategory::SignIn,
        EventCategory::Account,
        EventCategory::Place,
        EventCategory::Rating,
        EventCategory::Saved,
        EventCategory::Invite,
        EventCategory::Admin,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            EventCategory::SignIn => "sign_in",
            EventCategory::Account => "account",
            EventCategory::Place => "place",
            EventCategory::Rating => "rating",
            EventCategory::Saved => "saved",
            EventCategory::Invite => "invite",
            EventCategory::Admin => "admin",
        }
    }

    pub fn parse(s: &str) -> Option<EventCategory> {
        Self::ALL.into_iter().find(|c| c.as_str() == s)
    }

    /// Chip label on the log page.
    pub fn label(self) -> &'static str {
        match self {
            EventCategory::SignIn => "Sign-ins",
            EventCategory::Account => "Accounts",
            EventCategory::Place => "Places",
            EventCategory::Rating => "Ratings",
            EventCategory::Saved => "Saved",
            EventCategory::Invite => "Invites",
            EventCategory::Admin => "Admin",
        }
    }

    /// Material icon name for the chip.
    pub fn icon(self) -> &'static str {
        match self {
            EventCategory::SignIn => "login",
            EventCategory::Account => "manage_accounts",
            EventCategory::Place => "location_on",
            EventCategory::Rating => "star_rate",
            EventCategory::Saved => "bookmark",
            EventCategory::Invite => "mail",
            EventCategory::Admin => "admin_panel_settings",
        }
    }
}

/// One kind of logged event.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventType {
    Login,
    LoginFailed,
    Logout,
    GoogleLogin,
    GoogleLoginFailed,
    Registered,
    GoogleRegistered,

    ProfileChanged,
    PasswordChanged,
    PasswordChangeFailed,
    PasswordSet,
    GoogleLinked,
    GoogleUnlinked,

    PlaceCreated,
    PlaceEdited,
    PlaceDeleted,
    /// An OpenStreetMap POI became an app place (first save/rate/edit).
    PlacePromoted,

    RatingPosted,

    PlaceSaved,
    PlaceUnsaved,

    InviteCreated,
    InviteRenamed,
    /// A pending invite was cancelled so it can't be redeemed.
    InviteRevoked,
    /// An already-expired invite was removed from the list.
    InviteDeleted,

    AdminUserEdited,
    AdminUserDeleted,
    AdminExport,
    AdminImport,
}

impl EventType {
    pub const ALL: [EventType; 28] = [
        EventType::Login,
        EventType::LoginFailed,
        EventType::Logout,
        EventType::GoogleLogin,
        EventType::GoogleLoginFailed,
        EventType::Registered,
        EventType::GoogleRegistered,
        EventType::ProfileChanged,
        EventType::PasswordChanged,
        EventType::PasswordChangeFailed,
        EventType::PasswordSet,
        EventType::GoogleLinked,
        EventType::GoogleUnlinked,
        EventType::PlaceCreated,
        EventType::PlaceEdited,
        EventType::PlaceDeleted,
        EventType::PlacePromoted,
        EventType::RatingPosted,
        EventType::PlaceSaved,
        EventType::PlaceUnsaved,
        EventType::InviteCreated,
        EventType::InviteRenamed,
        EventType::InviteRevoked,
        EventType::InviteDeleted,
        EventType::AdminUserEdited,
        EventType::AdminUserDeleted,
        EventType::AdminExport,
        EventType::AdminImport,
    ];

    /// The value stored in `event_log.event_type` (same as its serde name).
    pub fn as_str(self) -> &'static str {
        match self {
            EventType::Login => "login",
            EventType::LoginFailed => "login_failed",
            EventType::Logout => "logout",
            EventType::GoogleLogin => "google_login",
            EventType::GoogleLoginFailed => "google_login_failed",
            EventType::Registered => "registered",
            EventType::GoogleRegistered => "google_registered",
            EventType::ProfileChanged => "profile_changed",
            EventType::PasswordChanged => "password_changed",
            EventType::PasswordChangeFailed => "password_change_failed",
            EventType::PasswordSet => "password_set",
            EventType::GoogleLinked => "google_linked",
            EventType::GoogleUnlinked => "google_unlinked",
            EventType::PlaceCreated => "place_created",
            EventType::PlaceEdited => "place_edited",
            EventType::PlaceDeleted => "place_deleted",
            EventType::PlacePromoted => "place_promoted",
            EventType::RatingPosted => "rating_posted",
            EventType::PlaceSaved => "place_saved",
            EventType::PlaceUnsaved => "place_unsaved",
            EventType::InviteCreated => "invite_created",
            EventType::InviteRenamed => "invite_renamed",
            EventType::InviteRevoked => "invite_revoked",
            EventType::InviteDeleted => "invite_deleted",
            EventType::AdminUserEdited => "admin_user_edited",
            EventType::AdminUserDeleted => "admin_user_deleted",
            EventType::AdminExport => "admin_export",
            EventType::AdminImport => "admin_import",
        }
    }

    pub fn parse(s: &str) -> Option<EventType> {
        Self::ALL.into_iter().find(|t| t.as_str() == s)
    }

    pub fn category(self) -> EventCategory {
        use EventType::*;
        match self {
            Login | LoginFailed | Logout | GoogleLogin | GoogleLoginFailed | Registered
            | GoogleRegistered => EventCategory::SignIn,
            ProfileChanged | PasswordChanged | PasswordChangeFailed | PasswordSet
            | GoogleLinked | GoogleUnlinked => EventCategory::Account,
            PlaceCreated | PlaceEdited | PlaceDeleted | PlacePromoted => EventCategory::Place,
            RatingPosted => EventCategory::Rating,
            PlaceSaved | PlaceUnsaved => EventCategory::Saved,
            InviteCreated | InviteRenamed | InviteRevoked | InviteDeleted => EventCategory::Invite,
            AdminUserEdited | AdminUserDeleted | AdminExport | AdminImport => EventCategory::Admin,
        }
    }

    /// True for failed attempts, which the log page highlights.
    pub fn is_failure(self) -> bool {
        matches!(
            self,
            EventType::LoginFailed | EventType::GoogleLoginFailed | EventType::PasswordChangeFailed
        )
    }

    /// Material icon name for a log row.
    pub fn icon(self) -> &'static str {
        use EventType::*;
        match self {
            Login | GoogleLogin => "login",
            LoginFailed | GoogleLoginFailed | PasswordChangeFailed => "gpp_maybe",
            Logout => "logout",
            Registered | GoogleRegistered => "person_add",
            ProfileChanged => "manage_accounts",
            PasswordChanged | PasswordSet => "key",
            GoogleLinked => "link",
            GoogleUnlinked => "link_off",
            PlaceCreated => "add_location",
            PlaceEdited => "edit_location_alt",
            PlaceDeleted => "wrong_location",
            PlacePromoted => "add_location_alt",
            RatingPosted => "star_rate",
            PlaceSaved => "bookmark_add",
            PlaceUnsaved => "bookmark_remove",
            InviteCreated => "forward_to_inbox",
            InviteRenamed => "edit",
            InviteRevoked | InviteDeleted => "cancel_schedule_send",
            AdminUserEdited => "manage_accounts",
            AdminUserDeleted => "person_remove",
            AdminExport => "download",
            AdminImport => "upload",
        }
    }
}

/// One row of `GET /api/admin/events`. `event_type` and `category` stay
/// strings (see [`EventType::parse`]) so a row written by a newer backend
/// never breaks an older page.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EventLogEntry {
    pub id: i64,
    pub created_at: String,
    pub time_ago: String,
    pub category: String,
    pub event_type: String,
    /// Username of whoever did it; for a failed sign-in, the username that
    /// was tried. Empty when unknown.
    pub actor_name: String,
    /// What the event is about: "place", "user", "invite", or "".
    pub subject_type: String,
    pub subject_id: String,
    pub subject_name: String,
    /// One pre-formatted line, e.g. "Rated Camber Coffee — cleanliness 4/5".
    pub summary: String,
    /// Client IP (from `X-Forwarded-For` behind the proxy); empty for
    /// back-filled history.
    pub ip: String,
    pub user_agent: String,
}

/// A page of the event log, newest first. Pass `next_before` back as
/// [`EventLogQuery::before`] to get the next (older) page; `None` means
/// there are no older events.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EventLogPage {
    pub events: Vec<EventLogEntry>,
    pub next_before: Option<i64>,
}

/// Query string for `GET /api/admin/events`. Every filter is optional.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct EventLogQuery {
    /// An [`EventCategory::as_str`] value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    /// An [`EventType::as_str`] value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event_type: Option<String>,
    /// Case-insensitive text matched against the summary, actor, subject
    /// and IP.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub q: Option<String>,
    /// Only events with an id below this (the previous page's
    /// `next_before`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<i64>,
    /// Page size; the backend clamps it to 1..=200 and defaults to 50.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<i64>,
}

impl EventLogQuery {
    /// URL query string (without the leading `?`), skipping unset and
    /// blank filters.
    pub fn to_query_string(&self) -> String {
        let mut parts = Vec::new();
        let text = [
            ("category", &self.category),
            ("event_type", &self.event_type),
            ("q", &self.q),
        ];
        for (key, value) in text {
            if let Some(v) = value.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
                parts.push(format!("{key}={}", crate::encode_query_component(v)));
            }
        }
        if let Some(before) = self.before {
            parts.push(format!("before={before}"));
        }
        if let Some(limit) = self.limit {
            parts.push(format!("limit={limit}"));
        }
        parts.join("&")
    }
}

/// Default and maximum page sizes for the event log.
pub const EVENT_LOG_DEFAULT_LIMIT: i64 = 50;
pub const EVENT_LOG_MAX_LIMIT: i64 = 200;

/// Clamps a requested page size into `1..=EVENT_LOG_MAX_LIMIT`, defaulting
/// to [`EVENT_LOG_DEFAULT_LIMIT`].
pub fn event_log_limit(requested: Option<i64>) -> i64 {
    requested
        .unwrap_or(EVENT_LOG_DEFAULT_LIMIT)
        .clamp(1, EVENT_LOG_MAX_LIMIT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_type_strings_round_trip_and_match_serde() {
        for t in EventType::ALL {
            assert_eq!(EventType::parse(t.as_str()), Some(t));
            assert_eq!(
                serde_json::to_value(t).unwrap(),
                serde_json::Value::String(t.as_str().to_owned())
            );
        }
        assert_eq!(EventType::parse("nope"), None);
    }

    #[test]
    fn event_type_strings_are_unique() {
        let mut names: Vec<&str> = EventType::ALL.iter().map(|t| t.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), EventType::ALL.len());
    }

    #[test]
    fn category_strings_round_trip_and_match_serde() {
        for c in EventCategory::ALL {
            assert_eq!(EventCategory::parse(c.as_str()), Some(c));
            assert_eq!(
                serde_json::to_value(c).unwrap(),
                serde_json::Value::String(c.as_str().to_owned())
            );
        }
        assert_eq!(EventCategory::parse("nope"), None);
    }

    #[test]
    fn every_category_has_at_least_one_event_type() {
        for c in EventCategory::ALL {
            assert!(
                EventType::ALL.iter().any(|t| t.category() == c),
                "{c:?} has no event types"
            );
        }
    }

    #[test]
    fn failures_are_flagged() {
        assert!(EventType::LoginFailed.is_failure());
        assert!(EventType::GoogleLoginFailed.is_failure());
        assert!(EventType::PasswordChangeFailed.is_failure());
        assert!(!EventType::Login.is_failure());
    }

    #[test]
    fn event_log_query_string_skips_blank_filters_and_encodes_text() {
        assert_eq!(EventLogQuery::default().to_query_string(), "");
        let q = EventLogQuery {
            category: Some("sign_in".to_owned()),
            event_type: Some("  ".to_owned()),
            q: Some("Camber & Co".to_owned()),
            before: Some(42),
            limit: Some(50),
        };
        assert_eq!(
            q.to_query_string(),
            "category=sign_in&q=Camber%20%26%20Co&before=42&limit=50"
        );
    }

    #[test]
    fn event_log_limit_defaults_and_clamps() {
        assert_eq!(event_log_limit(None), EVENT_LOG_DEFAULT_LIMIT);
        assert_eq!(event_log_limit(Some(0)), 1);
        assert_eq!(event_log_limit(Some(-5)), 1);
        assert_eq!(event_log_limit(Some(10)), 10);
        assert_eq!(event_log_limit(Some(10_000)), EVENT_LOG_MAX_LIMIT);
    }
}
