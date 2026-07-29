use crate::components::skeleton::SkeletonFallback;
use crate::components::toast::use_toast;
use crate::error::{FIELD_DISCRIMINANT_SEPARATOR, strip_server_error_prefix};
use crate::hooks::use_hydrated;
use crate::i18n::i18n::{Locale, td, td_string};
use crate::types::ReceiptStatus;
use leptos::prelude::*;

#[cfg(feature = "ssr")]
use crate::error::db_err;

// ── Types ─────────────────────────────────────────────────────────────────────

/// All possible states a participant's home page can show.
///
/// One enum, one match. No scattered conditionals.
/// Derives from (season phase + participant enrollment + confirmation + assignment state).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub enum HomeState {
    /// No active launched season, and none is being prepared either.
    NoSeason,

    /// A season row exists (just created, still in Enrollment phase) but has
    /// not been launched yet, so participants can't see its details. Distinct
    /// from `NoSeason` so the page doesn't claim nothing is happening when
    /// the organiser is already preparing the next season.
    EnrollmentNotOpen,

    /// Enrollment phase, participant is NOT enrolled.
    EnrollmentOpen {
        deadline: String,
        theme: Option<String>,
        /// Pre-filled from onboarding: (city, `branch_number`). `None` if no address on file.
        existing_address: Option<(String, i32)>,
    },

    /// Enrollment phase, participant IS enrolled.
    Enrolled { confirm_deadline: String },

    /// Preparation phase, participant is enrolled but NOT confirmed.
    Preparing {
        confirm_deadline: String,
        deadline_passed: bool,
    },

    /// Preparation phase, participant has confirmed.
    Confirmed,

    /// Assignment phase — organizer is preparing assignments.
    Assigning,

    /// Delivery phase, assignment exists, receipt not yet confirmed.
    Assigned {
        recipient_name: String,
        recipient_phone: String,
        recipient_city: String,
        recipient_branch_number: i32,
    },

    /// Delivery phase, participant has confirmed receipt (received or not received).
    /// Carries which outcome was confirmed so the rendered copy can distinguish
    /// "your mail arrived" from "you reported it never arrived" — see `render_receipt_confirmed`.
    ///
    /// Also carries the OUTGOING recipient, identically to `Assigned`. The incoming
    /// receipt and the outgoing send obligation are independent per-direction facts:
    /// confirming that your own mail arrived does not mean you have posted yours, so
    /// the recipient's address must survive this transition.
    ReceiptConfirmed {
        status: ReceiptStatus,
        recipient_name: String,
        recipient_phone: String,
        recipient_city: String,
        recipient_branch_number: i32,
    },

    /// Season is complete.
    Complete,

    /// Season was cancelled by the organiser.
    Cancelled,
}

// ── SSR-only row types ─────────────────────────────────────────────────────────

#[cfg(feature = "ssr")]
struct SeasonInfoRow {
    id: uuid::Uuid,
    phase: crate::types::Phase,
    signup_deadline: time::OffsetDateTime,
    confirm_deadline: time::OffsetDateTime,
    theme: Option<String>,
}

#[cfg(feature = "ssr")]
struct EnrollSeasonRow {
    id: uuid::Uuid,
    signup_deadline: time::OffsetDateTime,
}

#[cfg(feature = "ssr")]
struct ConfirmSeasonRow {
    id: uuid::Uuid,
    confirm_deadline: time::OffsetDateTime,
}

#[cfg(feature = "ssr")]
struct AssignmentRow {
    recipient_name: String,
    recipient_phone: String,
    nova_poshta_city: String,
    nova_poshta_number: i32,
}

// ── SSR helpers ────────────────────────────────────────────────────────────────

/// Resolve home state for the Enrollment phase.
#[cfg(feature = "ssr")]
async fn resolve_enrollment_state(
    pool: &sqlx::PgPool,
    user_id: uuid::Uuid,
    season: &SeasonInfoRow,
    signup_str: String,
    confirm_str: String,
) -> Result<HomeState, ServerFnError> {
    let enrolled = sqlx::query_scalar!(
        r#"
        SELECT EXISTS(
            SELECT 1 FROM enrollments
            WHERE user_id = $1 AND season_id = $2
        ) AS "exists!"
        "#,
        user_id,
        season.id,
    )
    .fetch_one(pool)
    .await
    .map_err(db_err)?;

    if enrolled {
        Ok(HomeState::Enrolled {
            confirm_deadline: confirm_str,
        })
    } else {
        let existing_address = sqlx::query!(
            r#"
            SELECT nova_poshta_city, nova_poshta_number
            FROM delivery_addresses
            WHERE user_id = $1
            "#,
            user_id,
        )
        .fetch_optional(pool)
        .await
        .map_err(db_err)?
        .map(|row| (row.nova_poshta_city, row.nova_poshta_number));

        Ok(HomeState::EnrollmentOpen {
            deadline: signup_str,
            theme: season.theme.clone(),
            existing_address,
        })
    }
}

/// Resolve home state for the Preparation phase.
#[cfg(feature = "ssr")]
async fn resolve_preparation_state(
    pool: &sqlx::PgPool,
    user_id: uuid::Uuid,
    season: &SeasonInfoRow,
    confirm_str: String,
) -> Result<HomeState, ServerFnError> {
    let confirmed = sqlx::query_scalar!(
        r#"
        SELECT EXISTS(
            SELECT 1 FROM enrollments
            WHERE user_id = $1 AND season_id = $2
              AND confirmed_ready_at IS NOT NULL
        ) AS "exists!"
        "#,
        user_id,
        season.id,
    )
    .fetch_one(pool)
    .await
    .map_err(db_err)?;

    if confirmed {
        Ok(HomeState::Confirmed)
    } else {
        let test_mode = std::env::var("SAMETE_TEST_MODE").as_deref() == Ok("true");
        let deadline_passed = is_past_deadline(season.confirm_deadline, test_mode);
        Ok(HomeState::Preparing {
            confirm_deadline: confirm_str,
            deadline_passed,
        })
    }
}

/// Resolve home state for the Delivery phase.
///
/// Two independent queries:
/// 1. Outgoing assignment (`sender_id` = user) — provides recipient details to display.
/// 2. Incoming assignment (`recipient_id` = user) — tracks whether the user has confirmed
///    their own receipt. These are different rows and must not be conflated.
#[cfg(feature = "ssr")]
async fn resolve_delivery_state(
    pool: &sqlx::PgPool,
    user_id: uuid::Uuid,
    season_id: uuid::Uuid,
) -> Result<HomeState, ServerFnError> {
    // Outgoing assignment: who does this user need to send to?
    let outgoing = sqlx::query_as!(
        AssignmentRow,
        r#"
        SELECT
            u.name AS recipient_name,
            u.phone AS recipient_phone,
            da.nova_poshta_city,
            da.nova_poshta_number
        FROM assignments a
        JOIN users u ON u.id = a.recipient_id
        JOIN delivery_addresses da ON da.user_id = a.recipient_id
        WHERE a.sender_id = $1 AND a.season_id = $2
        "#,
        user_id,
        season_id,
    )
    .fetch_optional(pool)
    .await
    .map_err(db_err)?;

    // No outgoing assignment yet — organizer is still in the assignment phase.
    let Some(a) = outgoing else {
        return Ok(HomeState::Assigning);
    };

    // Incoming assignment: has this user confirmed receiving their own mail?
    let incoming_status = sqlx::query_scalar!(
        r#"
        SELECT receipt_status AS "receipt_status: ReceiptStatus"
        FROM assignments
        WHERE recipient_id = $1 AND season_id = $2
        "#,
        user_id,
        season_id,
    )
    .fetch_optional(pool)
    .await
    .map_err(db_err)?;

    match incoming_status {
        Some(status @ (ReceiptStatus::Received | ReceiptStatus::NotReceived)) => {
            Ok(HomeState::ReceiptConfirmed {
                status,
                recipient_name: a.recipient_name,
                recipient_phone: a.recipient_phone,
                recipient_city: a.nova_poshta_city,
                recipient_branch_number: a.nova_poshta_number,
            })
        }
        _ => Ok(HomeState::Assigned {
            recipient_name: a.recipient_name,
            recipient_phone: a.recipient_phone,
            recipient_city: a.nova_poshta_city,
            recipient_branch_number: a.nova_poshta_number,
        }),
    }
}

// ── Pure helpers (testable without SSR context) ────────────────────────────────

/// Returns `true` when `deadline` is in the past and `test_mode` is `false`.
///
/// Used by [`enroll_in_season`] and [`confirm_ready`] to gate deadline enforcement.
/// Extracted so unit tests can exercise it without a server context.
// Compiles under `ssr` (server) or `test` (bare `cargo test`) — never `hydrate`; keeps this out of the WASM client bundle.
#[cfg(any(feature = "ssr", test))]
fn is_past_deadline(deadline: time::OffsetDateTime, test_mode: bool) -> bool {
    !test_mode && deadline < time::OffsetDateTime::now_utc()
}

/// Returns `true` when a newly supplied address forms a complete delivery address.
///
/// `city` must be non-empty and `number` must be positive.
/// Only consulted when the participant is NOT reusing their existing address.
// Compiles under `ssr` (server) or `test` (bare `cargo test`) — never `hydrate`; keeps this out of the WASM client bundle.
#[cfg(any(feature = "ssr", test))]
fn enrollment_new_address_is_complete(city: &str, number: i32) -> bool {
    !city.is_empty() && number > 0
}

// ── Server functions ───────────────────────────────────────────────────────────

/// Compute the home page state for the authenticated participant.
///
/// # Errors
///
/// Returns `Err` if session is invalid or DB fails.
#[server]
pub async fn get_home_state() -> Result<HomeState, ServerFnError> {
    use crate::{auth, date_format::format_date_uk, types::Phase};

    let (pool, user) = auth::require_auth().await?;

    let season = sqlx::query_as!(
        SeasonInfoRow,
        r#"
        SELECT id, phase AS "phase: Phase", signup_deadline, confirm_deadline, theme
        FROM seasons
        WHERE phase NOT IN ('complete', 'cancelled')
          AND launched_at IS NOT NULL
        "#,
    )
    .fetch_optional(&pool)
    .await
    .map_err(db_err)?;

    let Some(season) = season else {
        // Show Complete only when the most recently created season is Complete.
        // A Cancelled season means the organizer abandoned it — the participant
        // should see "no season / SMS pending", not the completion message.
        let most_recent_phase = sqlx::query_scalar!(
            r#"
            SELECT phase AS "phase: Phase"
            FROM seasons
            ORDER BY created_at DESC
            LIMIT 1
            "#,
        )
        .fetch_optional(&pool)
        .await
        .map_err(db_err)?;

        return match most_recent_phase {
            Some(Phase::Complete) => Ok(HomeState::Complete),
            Some(Phase::Cancelled) => Ok(HomeState::Cancelled),
            // Reaching here means this season failed the launched_at filter
            // above — creation always starts unlaunched in Enrollment phase,
            // and advancing phase requires already being launched — so any
            // other phase found here means a season exists but isn't live yet.
            Some(_) => Ok(HomeState::EnrollmentNotOpen),
            None => Ok(HomeState::NoSeason),
        };
    };

    let signup_str = format_date_uk(season.signup_deadline);
    let confirm_str = format_date_uk(season.confirm_deadline);

    match season.phase {
        Phase::Enrollment => {
            resolve_enrollment_state(&pool, user.id, &season, signup_str, confirm_str).await
        }
        Phase::Preparation => resolve_preparation_state(&pool, user.id, &season, confirm_str).await,
        Phase::Assignment => Ok(HomeState::Assigning),
        Phase::Delivery => resolve_delivery_state(&pool, user.id, season.id).await,
        // Cancelled is excluded by the SQL WHERE predicate; only Complete reaches here
        Phase::Complete => Ok(HomeState::Complete),
        Phase::Cancelled => {
            unreachable!("cancelled seasons are excluded by the SQL WHERE predicate")
        }
    }
}

/// Enroll the current participant in the active season.
///
/// When `use_existing_address` is `true`, the existing delivery address is used
/// as-is and `city`/`np_number` are ignored. When `false`, the provided
/// `city` and `np_number` are validated and upserted as the delivery address.
///
/// Enrollment requires a delivery address to exist (set during onboarding or here).
///
/// # Errors
///
/// Returns `Err` if not logged in, season not in Enrollment phase, deadline passed,
/// no delivery address, or already enrolled.
// Field-discriminated validation (city vs np_number) adds real branches, not
// boilerplate — genuinely 1 line over the limit; splitting further would fragment
// one cohesive validation flow across functions for no clarity gain.
#[allow(clippy::too_many_lines)]
#[server]
pub async fn enroll_in_season(
    use_existing_address: bool,
    city: String,
    np_number: String,
) -> Result<(), ServerFnError> {
    use crate::{
        auth,
        i18n::i18n::{Locale, td_string},
    };

    /// Build a field-discriminated `ServerFnError` for the enrollment form —
    /// see `FIELD_DISCRIMINANT_SEPARATOR` for the wire format.
    fn field_error(field_key: &str, message: impl std::fmt::Display) -> ServerFnError {
        ServerFnError::new(format!(
            "{field_key}{FIELD_DISCRIMINANT_SEPARATOR}{message}"
        ))
    }

    let (pool, user) = auth::require_auth().await?;

    let season = sqlx::query_as!(
        EnrollSeasonRow,
        r#"
        SELECT id, signup_deadline
        FROM seasons
        WHERE phase = 'enrollment'
          AND launched_at IS NOT NULL
        "#,
    )
    .fetch_optional(&pool)
    .await
    .map_err(db_err)?
    .ok_or_else(|| ServerFnError::new(td_string!(Locale::uk, home_error_enrollment_not_open)))?;

    // Deadline check — bypassed in test mode
    let test_mode = std::env::var("SAMETE_TEST_MODE").as_deref() == Ok("true");
    if is_past_deadline(season.signup_deadline, test_mode) {
        return Err(ServerFnError::new(td_string!(
            Locale::uk,
            home_error_enrollment_deadline_passed
        )));
    }

    if !use_existing_address {
        let city = city.trim().to_owned();
        let number: i32 = if np_number.trim().is_empty() {
            0
        } else {
            np_number.trim().parse().map_err(|_| {
                field_error(
                    "np_number",
                    td_string!(Locale::uk, home_error_invalid_branch_number),
                )
            })?
        };

        // Route the "incomplete address" failure to whichever field is actually
        // empty/invalid, so the client can show the message next to that field
        // instead of only on the page-wide banner.
        if !enrollment_new_address_is_complete(&city, number) {
            if city.is_empty() {
                return Err(field_error(
                    "city",
                    td_string!(Locale::uk, home_error_city_required),
                ));
            }
            return Err(field_error(
                "np_number",
                td_string!(Locale::uk, home_error_invalid_branch_number),
            ));
        }

        sqlx::query!(
            r#"
            INSERT INTO delivery_addresses (user_id, nova_poshta_city, nova_poshta_number)
            VALUES ($1, $2, $3)
            ON CONFLICT (user_id) DO UPDATE
                SET nova_poshta_city = EXCLUDED.nova_poshta_city,
                nova_poshta_number = EXCLUDED.nova_poshta_number,
                updated_at = now()
            "#,
            user.id,
            city,
            number,
        )
        .execute(&pool)
        .await
        .map_err(db_err)?;
    }

    // Verify user has a delivery address
    let has_address = sqlx::query_scalar!(
        r#"
        SELECT EXISTS(
            SELECT 1 FROM delivery_addresses WHERE user_id = $1
        ) AS "exists!"
        "#,
        user.id,
    )
    .fetch_one(&pool)
    .await
    .map_err(db_err)?;

    if !has_address {
        return Err(ServerFnError::new(td_string!(
            Locale::uk,
            home_error_no_delivery_address
        )));
    }

    sqlx::query!(
        r#"
        INSERT INTO enrollments (user_id, season_id)
        VALUES ($1, $2)
        ON CONFLICT (user_id, season_id) DO NOTHING
        "#,
        user.id,
        season.id,
    )
    .execute(&pool)
    .await
    .map_err(db_err)?;

    Ok(())
}

/// Confirm the participant is ready for assignment.
///
/// Sets `confirmed_ready_at = now()` on their enrollment row.
/// One-way latch: once confirmed, cannot be un-confirmed.
///
/// # Errors
///
/// Returns `Err` if not in Preparation phase, deadline passed, or not enrolled.
#[server]
pub async fn confirm_ready() -> Result<(), ServerFnError> {
    use crate::{
        auth,
        i18n::i18n::{Locale, td_string},
    };

    let (pool, user) = auth::require_auth().await?;

    let season = sqlx::query_as!(
        ConfirmSeasonRow,
        r#"
        SELECT id, confirm_deadline
        FROM seasons
        WHERE phase = 'preparation'
          AND launched_at IS NOT NULL
        "#,
    )
    .fetch_optional(&pool)
    .await
    .map_err(db_err)?
    .ok_or_else(|| ServerFnError::new(td_string!(Locale::uk, home_error_confirmation_not_open)))?;

    // Deadline check — bypassed in test mode
    let test_mode = std::env::var("SAMETE_TEST_MODE").as_deref() == Ok("true");
    if is_past_deadline(season.confirm_deadline, test_mode) {
        return Err(ServerFnError::new(td_string!(
            Locale::uk,
            home_error_confirmation_deadline_passed
        )));
    }

    // Idempotent — if already confirmed, rows_affected == 0, that's fine
    sqlx::query!(
        r#"
        UPDATE enrollments
        SET confirmed_ready_at = now()
        WHERE user_id = $1 AND season_id = $2
          AND confirmed_ready_at IS NULL
        "#,
        user.id,
        season.id,
    )
    .execute(&pool)
    .await
    .map_err(db_err)?;

    Ok(())
}

/// Confirm the participant has received (or not received) their mail.
///
/// `received` is passed as a string "true"/"false" from the HTML form (submit button value).
/// One-way latch: once confirmed, cannot be changed.
/// The participant is the RECIPIENT — this query uses `recipient_id`.
///
/// # Errors
///
/// Returns `Err` if not logged in, season not in Delivery phase, or already confirmed.
#[server]
pub async fn confirm_receipt(received: String, note: Option<String>) -> Result<(), ServerFnError> {
    use crate::{
        auth,
        i18n::i18n::{Locale, td_string},
    };

    let (pool, user) = auth::require_auth().await?;

    // Parse received from "true"/"false" string (HTML form submit button value)
    let received_bool = match received.as_str() {
        "true" => true,
        "false" => false,
        other => {
            return Err(ServerFnError::new(format!(
                "invalid received value: {other}"
            )));
        }
    };

    // Get active season in Delivery phase
    let season_id = sqlx::query_scalar!(
        r#"
        SELECT id
        FROM seasons
        WHERE phase = 'delivery'
          AND launched_at IS NOT NULL
        "#,
    )
    .fetch_optional(&pool)
    .await
    .map_err(db_err)?
    .ok_or_else(|| ServerFnError::new(td_string!(Locale::uk, home_error_no_delivery_season)))?;

    // Find assignment where this user is the RECIPIENT
    let assignment_id = sqlx::query_scalar!(
        r#"
        SELECT id
        FROM assignments
        WHERE recipient_id = $1 AND season_id = $2
          AND receipt_status = 'no_response'
        "#,
        user.id,
        season_id,
    )
    .fetch_optional(&pool)
    .await
    .map_err(db_err)?
    .ok_or_else(|| ServerFnError::new(td_string!(Locale::uk, home_error_already_confirmed)))?;

    let new_status = if received_bool {
        ReceiptStatus::Received
    } else {
        ReceiptStatus::NotReceived
    };

    // Normalize empty string to None
    let note = note.and_then(|n| {
        let t = n.trim().to_owned();
        if t.is_empty() { None } else { Some(t) }
    });

    sqlx::query!(
        r#"
        UPDATE assignments
        SET receipt_status = $1, receipt_note = $2
        WHERE id = $3
        "#,
        new_status as ReceiptStatus,
        note,
        assignment_id,
    )
    .execute(&pool)
    .await
    .map_err(db_err)?;

    Ok(())
}

// ── Component ─────────────────────────────────────────────────────────────────

/// Home page for authenticated, onboarded participants.
///
/// Single component, single match on `HomeState`. No scattered conditionals.
#[component]
pub fn HomePage() -> impl IntoView {
    let enroll_action = ServerAction::<EnrollInSeason>::new();
    let confirm_action = ServerAction::<ConfirmReady>::new();
    let receipt_action = ServerAction::<ConfirmReceipt>::new();

    // Refetch home state after any action
    let home_state = Resource::new(
        move || {
            (
                enroll_action.version().get(),
                confirm_action.version().get(),
                receipt_action.version().get(),
            )
        },
        |_| get_home_state(),
    );

    let hydrated = use_hydrated();
    let set_toast = use_toast();

    // Toast feedback for successful actions
    Effect::new(move |_| {
        if let Some(Ok(())) = enroll_action.value().get() {
            set_toast.set(Some(
                td_string!(Locale::uk, home_toast_enrolled).to_string(),
            ));
        }
    });

    Effect::new(move |_| {
        if let Some(Ok(())) = confirm_action.value().get() {
            set_toast.set(Some(
                td_string!(Locale::uk, home_toast_confirmed_ready).to_string(),
            ));
        }
    });

    // Receipt confirmation transitions to ReceiptConfirmed, which renders an
    // inline thank-you heading — a toast would be redundant, so we omit it.

    // enroll_action's field-discriminated errors (city/np_number) render locally
    // next to their input (see render_enrollment_open); only the field-less
    // remainder (season state/deadline/no-delivery-address) belongs on this banner.
    let enroll_error_for_banner = move || {
        enroll_action
            .value()
            .get()
            .and_then(Result::err)
            .filter(|e| {
                let stripped = strip_server_error_prefix(e);
                parse_enroll_field_error(&stripped).0.is_none()
            })
    };

    view! {
        <div class="page-frame">
            <div class="prose-page">
                // Action error display
                <div id="action-error" role="alert" aria-live="assertive" data-testid="action-error">
                    {move || {
                        let err = enroll_error_for_banner()
                            .or_else(|| confirm_action.value().get().and_then(Result::err))
                            .or_else(|| receipt_action.value().get().and_then(Result::err));
                        err.map(|e| view! { <p class="alert">{strip_server_error_prefix(&e)}</p> })
                    }}
                </div>

                <Suspense fallback=move || view! { <SkeletonFallback /> }>
                    {move || {
                        home_state
                            .get()
                            .map(|result| match result {
                                Err(e) => view! { <p class="alert">{strip_server_error_prefix(&e)}</p> }.into_any(),
                                Ok(state) => {
                                    render_home_state(
                                        state,
                                        enroll_action,
                                        confirm_action,
                                        receipt_action,
                                        hydrated,
                                    )
                                }
                            })
                    }}
                </Suspense>
            </div>
        </div>
    }
}

/// Which enrollment field the server rejected.
#[derive(Clone, Copy, PartialEq)]
enum EnrollRejectedField {
    City,
    NpNumber,
}

/// Split a stripped enrollment error into `(field, display_message)`.
///
/// Mirrors the `field_key\u{1f}message` wire format `enroll_in_season` encodes;
/// `None` means the error is field-less (season state/deadline/infra) and
/// belongs on the page-level banner only.
fn parse_enroll_field_error(stripped: &str) -> (Option<EnrollRejectedField>, &str) {
    if let Some((key, msg)) = stripped.split_once(FIELD_DISCRIMINANT_SEPARATOR) {
        let field = match key {
            "city" => Some(EnrollRejectedField::City),
            "np_number" => Some(EnrollRejectedField::NpNumber),
            _ => None,
        };
        (field, msg)
    } else {
        (None, stripped)
    }
}

// The `view!` macro's HTML attribute verbosity inflates line count beyond what
// reflects logic complexity; extracting sub-components here would be YAGNI.
#[allow(clippy::too_many_lines)]
fn render_enrollment_open(
    deadline: &str,
    theme: Option<&String>,
    existing_address: Option<(String, i32)>,
    enroll_action: ServerAction<EnrollInSeason>,
    hydrated: ReadSignal<bool>,
) -> AnyView {
    let pending = enroll_action.pending();
    // Per-field error messages, derived from enroll_action's discriminated
    // error — only the rejected field's `.field-error` shows text.
    let city_error = move || {
        enroll_action
            .value()
            .get()
            .and_then(Result::err)
            .and_then(|e| {
                let stripped = strip_server_error_prefix(&e);
                match parse_enroll_field_error(&stripped) {
                    (Some(EnrollRejectedField::City), msg) => Some(msg.to_owned()),
                    _ => None,
                }
            })
    };
    let np_number_error = move || {
        enroll_action
            .value()
            .get()
            .and_then(Result::err)
            .and_then(|e| {
                let stripped = strip_server_error_prefix(&e);
                match parse_enroll_field_error(&stripped) {
                    (Some(EnrollRejectedField::NpNumber), msg) => Some(msg.to_owned()),
                    _ => None,
                }
            })
    };
    view! {
        <h1>{td!(Locale::uk, home_enroll_open_heading)}</h1>

        {theme
            .map(|theme_val| {
                view! {
                    <p class="overline-label" data-testid="season-theme">
                        {td!(Locale::uk, home_theme_label)}
                        {theme_val.clone()}
                    </p>
                }
            })}

        <p>{td!(Locale::uk, home_enroll_invitation)}</p>

        <p>{td!(Locale::uk, home_enroll_expectation)}</p>

        <p>{td!(Locale::uk, home_guideline)}</p>

        <p class="deadline">
            {td!(Locale::uk, home_enroll_deadline, deadline = deadline.to_string())}
        </p>

        <leptos::form::ActionForm action=enroll_action>
            {match existing_address {
                Some((city, branch_number)) => {
                    let branch_text = td!(Locale::uk,
                        home_recipient_branch,
                        branch_number = branch_number,
                        city = city.clone()
                    );
                    view! {
                        // Framed card + explicit "saved" label distinguishes this
                        // reuse-my-address branch from the fresh-entry input fields
                        // (the None arm below), which otherwise occupy the same slot.
                        <article class="postcard" data-testid="existing-address">
                            <dl class="info-list">
                                <div class="info-item">
                                    <dt class="info-label">{td!(Locale::uk, home_saved_address_label)}</dt>
                                    <dd class="info-value">{branch_text}</dd>
                                </div>
                            </dl>
                            <p class="postcard-note">
                                {td!(Locale::uk, home_saved_address_note)}
                            </p>
                        </article>
                        <input type="hidden" name="use_existing_address" value="true" />
                        // city and np_number are required by form deserialization but
                        // ignored by the server when use_existing_address is true.
                        <input type="hidden" name="city" value="" />
                        <input type="hidden" name="np_number" value="" />
                    }.into_any()
                },
                None => view! {
                    <input type="hidden" name="use_existing_address" value="false" />
                    <div class="field-row">
                        <div class="field">
                            <label class="field-label" for="enroll-city">
                                {td!(Locale::uk, home_city_label)}
                            </label>
                            <input
                                class="field-input"
                                type="text"
                                id="enroll-city"
                                name="city"
                                placeholder="Київ"
                                data-testid="np-city-input"
                                aria-invalid=move || city_error().is_some().then_some("true")
                                aria-describedby="enroll-city-error"
                            />
                            <p
                                id="enroll-city-error"
                                class="field-error"
                                aria-live="assertive"
                                data-testid="enroll-city-error"
                            >
                                {move || city_error()}
                            </p>
                        </div>
                        <div class="field">
                            <label class="field-label" for="enroll-number">
                                {td!(Locale::uk, home_np_number_label)}
                            </label>
                            <input
                                class="field-input"
                                id="enroll-number"
                                type="text"
                                inputmode="numeric"
                                name="np_number"
                                placeholder="123"
                                data-testid="np-number-input"
                                aria-invalid=move || np_number_error().is_some().then_some("true")
                                aria-describedby="enroll-number-error"
                            />
                            <p
                                id="enroll-number-error"
                                class="field-error"
                                aria-live="assertive"
                                data-testid="enroll-number-error"
                            >
                                {move || np_number_error()}
                            </p>
                        </div>
                    </div>
                }.into_any(),
            }}
            <button
                class="btn"
                data-width="block"
                type="submit"
                data-testid="enroll-button"
                disabled=move || pending.get() || !hydrated.get()
            >
                {move || if pending.get() {
                    td!(Locale::uk, home_pending_enrolling).into_any()
                } else {
                    td!(Locale::uk, home_enroll_button).into_any()
                }}
            </button>
        </leptos::form::ActionForm>
    }
    .into_any()
}

fn render_preparing(
    confirm_deadline: String,
    deadline_passed: bool,
    confirm_action: ServerAction<ConfirmReady>,
    hydrated: ReadSignal<bool>,
) -> AnyView {
    let confirm_pending = confirm_action.pending();

    // Deadline passed: no confirm CTA, so this is a pure announcement — center it
    // like the other short terminal states. Deadline open: the confirm-ready form is
    // the point, so top-flow the worklist and keep the full-width button reachable.
    if deadline_passed {
        return view! {
            <div class="empty-state">
                <h1 class="empty-state-headline">{td!(Locale::uk, home_preparing_heading)}</h1>
                <p class="empty-state-body">{td!(Locale::uk, home_preparing_body)}</p>
                <p class="deadline" data-testid="season-deadline">
                    {td!(Locale::uk, home_deadline_label)}
                    {confirm_deadline}
                </p>
            </div>
        }
        .into_any();
    }

    view! {
        <h1>{td!(Locale::uk, home_preparing_heading)}</h1>
        <p>{td!(Locale::uk, home_preparing_body)}</p>
        <p class="deadline" data-testid="season-deadline">
            {td!(Locale::uk, home_deadline_label)}
            {confirm_deadline}
        </p>

        <leptos::form::ActionForm action=confirm_action>
            <button
                class="btn"
                data-width="block"
                type="submit"
                data-testid="confirm-ready-button"
                disabled=move || confirm_pending.get() || !hydrated.get()
            >
                {move || if confirm_pending.get() {
                    td!(Locale::uk, home_pending_confirming).into_any()
                } else {
                    td!(Locale::uk, home_confirm_ready_button).into_any()
                }}
            </button>
        </leptos::form::ActionForm>
    }
    .into_any()
}

fn render_receipt_form(
    receipt_action: ServerAction<ConfirmReceipt>,
    receipt_pending: Memo<bool>,
    hydrated: ReadSignal<bool>,
) -> impl IntoView {
    view! {
        <section>
            <h3 class="overline-label">{td!(Locale::uk, home_confirm_receipt_heading)}</h3>

            <leptos::form::ActionForm action=receipt_action>
                <div class="field">
                    <label class="field-label" for="receipt-note">
                        {td!(Locale::uk, home_receipt_note_label)}
                    </label>
                    <textarea
                        class="field-input"
                        id="receipt-note"
                        name="note"
                        placeholder=move || td_string!(Locale::uk, home_receipt_note_placeholder)
                        data-testid="receipt-note-input"
                        aria-invalid=move || {
                            receipt_action.value().get().and_then(Result::err).map(|_| "true")
                        }
                        aria-describedby="action-error"
                    ></textarea>
                </div>
                <div class="btn-group" data-fit="equal">
                    <button
                        class="btn"
                        type="submit"
                        name="received"
                        value="true"
                        data-testid="received-button"
                        disabled=move || receipt_pending.get() || !hydrated.get()
                    >
                        {move || if receipt_pending.get() {
                            td!(Locale::uk, home_pending_sending).into_any()
                        } else {
                            td!(Locale::uk, home_received_button).into_any()
                        }}
                    </button>
                    <button
                        class="btn"
                        data-variant="secondary"
                        type="submit"
                        name="received"
                        value="false"
                        data-testid="not-received-button"
                        disabled=move || receipt_pending.get() || !hydrated.get()
                    >
                        {move || if receipt_pending.get() {
                            td!(Locale::uk, home_pending_sending).into_any()
                        } else {
                            td!(Locale::uk, home_not_received_button).into_any()
                        }}
                    </button>
                </div>
            </leptos::form::ActionForm>
        </section>
    }
}

/// Render the outgoing recipient's postcard — the ONE owner of this markup.
///
/// Two consumers: the delivery state that still shows the receipt form
/// ([`render_assignment_details`]) and the state after this participant confirmed
/// their OWN incoming mail ([`render_receipt_confirmed`]). The send obligation and
/// the receipt confirmation are independent per-direction facts (story 2.3 vs 2.4),
/// so confirming receipt must not hide who this participant still owes a letter.
fn render_recipient_postcard(
    recipient_name: &str,
    recipient_phone: &str,
    recipient_city: &str,
    recipient_branch_number: i32,
) -> AnyView {
    let recipient_branch_text = td!(
        Locale::uk,
        home_recipient_branch,
        branch_number = recipient_branch_number,
        city = recipient_city.to_string()
    );

    view! {
        <article class="postcard">
            <h3 data-testid="recipient-name">
                {recipient_name.to_string()}
            </h3>
            <dl class="info-list">
                <div class="info-item">
                    <dt class="info-label">{td!(Locale::uk, home_branch_label)}</dt>
                    <dd class="info-value" data-testid="recipient-branch">
                        {recipient_branch_text}
                    </dd>
                </div>
                <div class="info-item">
                    <dt class="info-label">{td!(Locale::uk, home_phone_label)}</dt>
                    <dd class="info-value">
                        <a
                            href=format!("tel:{}", recipient_phone.to_string())
                            class="info-link"
                            data-testid="recipient-phone"
                        >
                            {recipient_phone.to_string()}
                        </a>
                    </dd>
                </div>
            </dl>
        </article>
    }
    .into_any()
}

fn render_assignment_details(
    recipient_name: &str,
    recipient_phone: &str,
    recipient_city: &str,
    recipient_branch_number: i32,
    receipt_action: ServerAction<ConfirmReceipt>,
    hydrated: ReadSignal<bool>,
) -> AnyView {
    let receipt_pending = receipt_action.pending();

    view! {
        <h1>{td!(Locale::uk, home_assigned_heading)}</h1>
        <p>{td!(Locale::uk, home_send_instructions)}</p>

        {render_recipient_postcard(
            recipient_name,
            recipient_phone,
            recipient_city,
            recipient_branch_number,
        )}

        {render_receipt_form(receipt_action, receipt_pending, hydrated)}
    }
    .into_any()
}

/// Render the delivery-phase receipt-confirmed state.
///
/// Branches on `status`: a participant who reported their mail never arrived must
/// see that fact reflected back, not the same "thank you" copy shown for a
/// successful delivery. `NoResponse` cannot reach here — `resolve_delivery_state`
/// only produces `HomeState::ReceiptConfirmed` for `Received`/`NotReceived`.
///
/// The recipient postcard stays: confirming an INCOMING receipt says nothing about
/// whether this participant has posted their own OUTGOING letter, so the send
/// obligation must remain on screen. That content is why this state is top-flow
/// rather than a centred `.empty-state` — a centred headline above a full-width
/// left-aligned card would put two alignments in one column.
fn render_receipt_confirmed(
    status: ReceiptStatus,
    recipient_name: &str,
    recipient_phone: &str,
    recipient_city: &str,
    recipient_branch_number: i32,
) -> AnyView {
    // td_string! (not td!): td! expands to a distinct opaque closure type per call
    // site, so two match arms returning td! values cannot unify. Selecting Strings
    // keeps ONE view below instead of duplicating it per status.
    let (heading, body) = match status {
        ReceiptStatus::NotReceived => (
            td_string!(Locale::uk, home_not_received_heading),
            td_string!(Locale::uk, home_reported_label),
        ),
        ReceiptStatus::Received | ReceiptStatus::NoResponse => (
            td_string!(Locale::uk, home_thanks_heading),
            td_string!(Locale::uk, home_received_confirmed_body),
        ),
    };

    view! {
        <h1>{heading}</h1>
        <p data-testid="receipt-thanks">{body}</p>
        <p>{td!(Locale::uk, home_send_instructions)}</p>

        {render_recipient_postcard(
            recipient_name,
            recipient_phone,
            recipient_city,
            recipient_branch_number,
        )}
    }
    .into_any()
}

// The `view!` macro's HTML attribute verbosity inflates line count beyond what
// reflects logic complexity; extracting sub-components here would be YAGNI.
#[allow(clippy::too_many_lines)]
fn render_home_state(
    state: HomeState,
    enroll_action: ServerAction<EnrollInSeason>,
    confirm_action: ServerAction<ConfirmReady>,
    receipt_action: ServerAction<ConfirmReceipt>,
    hydrated: ReadSignal<bool>,
) -> AnyView {
    match state {
        HomeState::NoSeason => view! {
            <div class="empty-state">
                <h1 class="empty-state-headline">{td!(Locale::uk, home_no_season_heading)}</h1>
                <p class="empty-state-body">{td!(Locale::uk, home_no_season)}</p>
            </div>
        }
        .into_any(),

        HomeState::EnrollmentNotOpen => view! {
            <div class="empty-state" data-testid="enrollment-not-open">
                <h1 class="empty-state-headline">{td!(Locale::uk, home_enrollment_not_open_heading)}</h1>
                <p class="empty-state-body">{td!(Locale::uk, home_enrollment_not_open_body)}</p>
            </div>
        }
        .into_any(),

        HomeState::EnrollmentOpen {
            deadline,
            theme,
            existing_address,
        } => render_enrollment_open(
            &deadline,
            theme.as_ref(),
            existing_address,
            enroll_action,
            hydrated,
        ),

        HomeState::Enrolled { confirm_deadline } => view! {
            <div class="empty-state">
                <h1 class="empty-state-headline">{td!(Locale::uk, home_enrolled_heading)}</h1>
                <p class="empty-state-body">{td!(Locale::uk, home_enrolled_desc)}</p>
                <p class="empty-state-body">{td!(Locale::uk, home_enrolled_milestone)}</p>
                <p class="deadline">
                    {td!(Locale::uk, home_deadline_label)}
                    {confirm_deadline}
                </p>
            </div>
        }
        .into_any(),

        HomeState::Preparing {
            confirm_deadline,
            deadline_passed,
        } => render_preparing(
            confirm_deadline,
            deadline_passed,
            confirm_action,
            hydrated,
        ),

        HomeState::Confirmed => view! {
            <div class="empty-state">
                <h1 class="empty-state-headline">{td!(Locale::uk, home_ready_confirmed_heading)}</h1>
                <p class="empty-state-body">{td!(Locale::uk, home_waiting_assignment)}</p>
            </div>
        }
        .into_any(),

        // No process-status chip. A badge states a record's status; this state has
        // no record to label — the participant has nothing to act on and nothing to
        // track. The heading and the description already say what is happening, so
        // the chip only restated them in a colour reserved for real statuses.
        HomeState::Assigning => view! {
            <div class="empty-state">
                <h1 class="empty-state-headline">{td!(Locale::uk, home_assigning_heading)}</h1>
                <p class="empty-state-body">{td!(Locale::uk, home_assigning_desc)}</p>
            </div>
        }
        .into_any(),

        HomeState::Assigned {
            recipient_name,
            recipient_phone,
            recipient_city,
            recipient_branch_number,
        } => render_assignment_details(
            &recipient_name,
            &recipient_phone,
            &recipient_city,
            recipient_branch_number,
            receipt_action,
            hydrated,
        ),

        HomeState::ReceiptConfirmed {
            status,
            recipient_name,
            recipient_phone,
            recipient_city,
            recipient_branch_number,
        } => render_receipt_confirmed(
            status,
            &recipient_name,
            &recipient_phone,
            &recipient_city,
            recipient_branch_number,
        ),

        HomeState::Complete => view! {
            <div class="empty-state">
                <h1 class="empty-state-headline">{td!(Locale::uk, home_complete_heading)}</h1>
                <p class="empty-state-body">{td!(Locale::uk, home_thanks_participation)}</p>
            </div>
        }
        .into_any(),

        HomeState::Cancelled => view! {
            <div class="empty-state" data-testid="season-cancelled">
                <h1 class="empty-state-headline">{td!(Locale::uk, home_season_cancelled_title)}</h1>
                <p class="empty-state-body">{td!(Locale::uk, home_season_cancelled_body)}</p>
            </div>
        }
        .into_any(),
    }
}

#[cfg(test)]
mod tests {
    use super::{enrollment_new_address_is_complete, is_past_deadline};

    #[test]
    fn past_deadline_blocks_when_not_test_mode() {
        let past = time::OffsetDateTime::now_utc() - time::Duration::hours(1);
        assert!(is_past_deadline(past, false));
    }

    #[test]
    fn past_deadline_allowed_in_test_mode() {
        let past = time::OffsetDateTime::now_utc() - time::Duration::hours(1);
        assert!(!is_past_deadline(past, true));
    }

    #[test]
    fn future_deadline_allowed_regardless() {
        let future = time::OffsetDateTime::now_utc() + time::Duration::hours(1);
        assert!(!is_past_deadline(future, false));
        assert!(!is_past_deadline(future, true));
    }

    #[test]
    fn deadline_exactly_now_is_not_blocked() {
        // A deadline one millisecond in the future is definitionally not past.
        // Using now_utc() directly would be racy (the inner now_utc() call in
        // is_past_deadline() advances by nanoseconds between capture and compare).
        let near_future = time::OffsetDateTime::now_utc() + time::Duration::milliseconds(1);
        assert!(!is_past_deadline(near_future, false));
    }

    // ── enrollment_new_address_is_complete ─────────────────────────────────────

    #[test]
    fn complete_address_accepted() {
        assert!(enrollment_new_address_is_complete("Київ", 42));
    }

    #[test]
    fn empty_city_rejected() {
        assert!(!enrollment_new_address_is_complete("", 42));
    }

    #[test]
    fn zero_branch_number_rejected() {
        assert!(!enrollment_new_address_is_complete("Київ", 0));
    }

    #[test]
    fn negative_branch_number_rejected() {
        assert!(!enrollment_new_address_is_complete("Київ", -5));
    }

    #[test]
    fn both_fields_empty_rejected() {
        assert!(!enrollment_new_address_is_complete("", 0));
    }
}
