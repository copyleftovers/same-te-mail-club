use leptos::prelude::*;

#[cfg(feature = "ssr")]
use crate::error::db_err;

// ── Types ──────────────────────────────────────────────────────────────────────

/// Unified admin state: everything the admin UI needs in one fetch.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct AdminState {
    pub season: Option<AdminSeason>,
    /// Total active participants (role = 'participant', status = 'active').
    pub participant_count: i64,
}

/// Full season data for the unified admin view.
///
/// Combines season metadata, enrollment counts, SMS target counts,
/// and assignment status into a single fetch.
///
/// Timestamps are pre-formatted as Ukrainian display strings by the server
/// function so SSR and WASM render identical text (no hydration mismatch).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct AdminSeason {
    pub id: uuid::Uuid,
    pub phase: crate::types::Phase,
    /// Pre-formatted signup deadline, e.g. "25 березня 2026, 21:09".
    pub signup_deadline: String,
    /// Pre-formatted confirm deadline, e.g. "25 березня 2026, 21:09".
    pub confirm_deadline: String,
    pub theme: Option<String>,
    pub launched: bool,
    pub enrolled_count: i64,
    pub confirmed_count: i64,
    /// Participants who actively reported they did not receive their package.
    pub not_received_count: i64,
    /// Per-recipient detail behind `not_received_count` — who reported it and
    /// their free-text note, if any (UX-01: the count alone gave the admin no
    /// way to act on a report).
    pub not_received_reports: Vec<NotReceivedReport>,
    /// True when at least one assignment row exists for this season.
    pub assignments_released: bool,
    // SMS target counts
    pub season_open_target_count: i64,
    pub unnotified_sender_count: i64,
    pub unconfirmed_enrolled_count: i64,
    pub no_response_count: i64,
}

/// A single "package not received" report: which participant reported it and
/// the free-text diagnostic note they wrote, if any.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct NotReceivedReport {
    pub recipient_name: String,
    /// Written by the recipient in `pages::home::confirm_receipt`; `None`
    /// when they left the note blank.
    pub note: Option<String>,
}

// ── SSR-only row types ─────────────────────────────────────────────────────────

#[cfg(feature = "ssr")]
struct AdminSeasonRow {
    id: uuid::Uuid,
    phase: crate::types::Phase,
    signup_deadline: time::OffsetDateTime,
    confirm_deadline: time::OffsetDateTime,
    theme: Option<String>,
    launched: bool,
    enrolled_count: i64,
    confirmed_count: i64,
    not_received_count: i64,
    assignments_released: bool,
}

/// Private query row for `query_not_received_reports` — not exposed outside
/// this module.
#[cfg(feature = "ssr")]
struct NotReceivedReportRow {
    recipient_name: String,
    note: Option<String>,
}

// ── SSR-only helpers ───────────────────────────────────────────────────────────

/// Query active participant count.
#[cfg(feature = "ssr")]
async fn query_participant_count(pool: &sqlx::PgPool) -> Result<i64, ServerFnError> {
    sqlx::query_scalar!(
        r#"SELECT COUNT(*) AS "count!: i64" FROM users WHERE status = 'active' AND role = 'participant'"#,
    )
    .fetch_one(pool)
    .await
    .map_err(db_err)
}

/// Query SMS-related counts for a season.
///
/// Delegates to the count helpers in `sms.rs` so each targeting predicate
/// has exactly one home — the corresponding `send_*_sms` function and its
/// matching `count_*` helper share the same WHERE clause.
///
/// Returns `(season_open_target_count, unnotified_sender_count, unconfirmed_enrolled_count, no_response_count)`.
#[cfg(feature = "ssr")]
async fn query_sms_counts(
    pool: &sqlx::PgPool,
    season_id: uuid::Uuid,
) -> Result<(i64, i64, i64, i64), ServerFnError> {
    let season_open_target_count = super::sms::count_season_open_targets(pool, season_id)
        .await
        .map_err(db_err)?;

    let unnotified_sender_count = super::sms::count_unnotified_senders(pool, season_id)
        .await
        .map_err(db_err)?;

    let unconfirmed_enrolled_count = super::sms::count_unconfirmed_enrolled(pool, season_id)
        .await
        .map_err(db_err)?;

    let no_response_count = super::sms::count_no_response_recipients(pool, season_id)
        .await
        .map_err(db_err)?;

    Ok((
        season_open_target_count,
        unnotified_sender_count,
        unconfirmed_enrolled_count,
        no_response_count,
    ))
}

/// Query per-recipient "not received" reports for a season (UX-01).
///
/// Same `season_id` + `receipt_status = 'not_received'` predicate as
/// `not_received_count` in the main season query above — the count and this
/// list must never disagree on what counts as "not received".
#[cfg(feature = "ssr")]
async fn query_not_received_reports(
    pool: &sqlx::PgPool,
    season_id: uuid::Uuid,
) -> Result<Vec<NotReceivedReport>, ServerFnError> {
    let rows = sqlx::query_as!(
        NotReceivedReportRow,
        r#"
        SELECT
            u.name AS recipient_name,
            a.receipt_note AS note
        FROM assignments a
        JOIN users u ON u.id = a.recipient_id
        WHERE a.season_id = $1 AND a.receipt_status = 'not_received'
        ORDER BY u.name
        "#,
        season_id,
    )
    .fetch_all(pool)
    .await
    .map_err(db_err)?;

    Ok(rows
        .into_iter()
        .map(|r| NotReceivedReport {
            recipient_name: r.recipient_name,
            note: r.note,
        })
        .collect())
}

// ── Server function ────────────────────────────────────────────────────────────

/// Get unified admin state (admin only).
///
/// Returns full season data (if any season exists) plus the active participant
/// count. Uses a single season query plus four scalar queries for SMS counts.
///
/// Season selection mirrors the dashboard approach: most recent season by
/// `created_at DESC LIMIT 1` with no phase filter, so complete and cancelled
/// seasons are included.
///
/// # Errors
///
/// Returns `Err` if caller is not admin or DB fails.
#[server]
pub async fn get_admin_state() -> Result<AdminState, ServerFnError> {
    use crate::{auth, types::Phase};

    let (pool, _user) = auth::require_admin().await?;

    let participant_count = query_participant_count(&pool).await?;

    let season_row = sqlx::query_as!(
        AdminSeasonRow,
        r#"
        SELECT
            s.id,
            s.phase                                               AS "phase: Phase",
            s.signup_deadline,
            s.confirm_deadline,
            s.theme,
            (s.launched_at IS NOT NULL)                           AS "launched!: bool",
            COUNT(DISTINCT e.user_id)                             AS "enrolled_count!: i64",
            COUNT(DISTINCT e.user_id) FILTER (
                WHERE e.confirmed_ready_at IS NOT NULL
            )                                                     AS "confirmed_count!: i64",
            COUNT(DISTINCT a.id) FILTER (
                WHERE a.receipt_status = 'not_received'
            )                                                     AS "not_received_count!: i64",
            (COUNT(DISTINCT a.sender_id) > 0)                     AS "assignments_released!: bool"
        FROM seasons s
        LEFT JOIN enrollments e ON e.season_id = s.id
        LEFT JOIN assignments a ON a.season_id = s.id
        GROUP BY s.id
        ORDER BY s.created_at DESC
        LIMIT 1
        "#,
    )
    .fetch_optional(&pool)
    .await
    .map_err(db_err)?;

    let Some(row) = season_row else {
        return Ok(AdminState {
            season: None,
            participant_count,
        });
    };

    let (
        season_open_target_count,
        unnotified_sender_count,
        unconfirmed_enrolled_count,
        no_response_count,
    ) = query_sms_counts(&pool, row.id).await?;

    let not_received_reports = query_not_received_reports(&pool, row.id).await?;

    Ok(AdminState {
        season: Some(AdminSeason {
            id: row.id,
            phase: row.phase,
            signup_deadline: crate::date_format::format_date_uk(row.signup_deadline),
            confirm_deadline: crate::date_format::format_date_uk(row.confirm_deadline),
            theme: row.theme,
            launched: row.launched,
            enrolled_count: row.enrolled_count,
            confirmed_count: row.confirmed_count,
            not_received_count: row.not_received_count,
            not_received_reports,
            assignments_released: row.assignments_released,
            season_open_target_count,
            unnotified_sender_count,
            unconfirmed_enrolled_count,
            no_response_count,
        }),
        participant_count,
    })
}
