use crate::{
    error::AppError,
    types::{UserRole, UserStatus},
};
use base64::Engine as _;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use uuid::Uuid;

// ── Private row types (only used inside this module) ─────────────────────────

struct OtpRow {
    id: Uuid,
    code_hash: String,
    attempts: i32,
}

struct SessionRow {
    user_id: Uuid,
    expires_at: time::OffsetDateTime,
}

struct UserRow {
    name: String,
    role: UserRole,
    status: UserStatus,
    onboarded: bool,
}

// ── Helpers ──────────────────────────────────────────────────────────────────

pub(crate) fn sha256_hex(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    hasher
        .finalize()
        .iter()
        .fold(String::with_capacity(64), |mut acc, b| {
            use std::fmt::Write as _;
            write!(acc, "{b:02x}").expect("write to String is infallible");
            acc
        })
}

/// Compare two hex-encoded hashes in constant time to prevent timing attacks.
#[must_use]
pub(crate) fn constant_time_hash_eq(a: &str, b: &str) -> bool {
    use subtle::ConstantTimeEq as _;
    a.as_bytes().ct_eq(b.as_bytes()).into()
}

fn extract_session_cookie(parts: &http::request::Parts) -> Option<String> {
    let cookie_header = parts.headers.get(http::header::COOKIE)?.to_str().ok()?;
    // Parse "session=<token>" from the Cookie header (multiple cookies possible)
    for pair in cookie_header.split(';') {
        let pair = pair.trim();
        if let Some(value) = pair.strip_prefix("session=") {
            return Some(value.to_owned());
        }
    }
    None
}

/// Extract the caller's IP from the connection's `ConnectInfo` (TCP remote
/// address) — NOT `X-Forwarded-For`/`X-Real-IP`. This app has no reverse
/// proxy in front of it (see `src/main.rs`, `Dockerfile`: a direct axum
/// listener); forwarded headers are client-spoofable without a trusted-proxy
/// allowlist. If a proxy is ever introduced, switch to a validated
/// forwarded-header parse — do not blindly trust the header.
pub(crate) fn extract_client_ip(parts: &http::request::Parts) -> Option<String> {
    parts
        .extensions
        .get::<axum::extract::ConnectInfo<std::net::SocketAddr>>()
        .map(|connect_info| connect_info.0.ip().to_string())
}

// ── OTP rate-limit tiers ─────────────────────────────────────────────────────

const PHONE_LIMIT_PER_60S: i64 = 1;
const PHONE_LIMIT_PER_HOUR: i64 = 5;

/// One IP may legitimately serve several participants behind NAT (shared
/// office wifi, mobile carrier CGNAT), so the IP tier scales the phone tier
/// up by this factor: a burst of concurrent legitimate users on one IP stays
/// unblocked, while a single IP hammering many phone numbers is still capped.
const IP_LIMIT_MULTIPLIER: i64 = 10;
const IP_LIMIT_PER_60S: i64 = PHONE_LIMIT_PER_60S * IP_LIMIT_MULTIPLIER;
const IP_LIMIT_PER_HOUR: i64 = PHONE_LIMIT_PER_HOUR * IP_LIMIT_MULTIPLIER;

// ── Public API ────────────────────────────────────────────────────────────────

/// Generate a 6-digit OTP, hash it, INSERT into `otp_codes`.
///
/// Old codes are retained (not upserted) to enable rate-limit row counting.
/// Returns the raw code string (for SMS delivery).
///
/// When `SAMETE_TEST_MODE=true`, always returns `"000000"`.
///
/// # Errors
///
/// Returns `Err` on database failure.
pub async fn create_otp(pool: &PgPool, phone: &str) -> Result<String, AppError> {
    let code = if std::env::var("SAMETE_TEST_MODE").as_deref() == Ok("true") {
        "000000".to_owned()
    } else {
        // Use rand to generate a 6-digit code, zero-padded
        use rand::Rng as _;
        format!("{:06}", rand::rng().random_range(0u32..1_000_000))
    };

    let code_hash = sha256_hex(&code);

    let mut tx = pool.begin().await?;

    // Piggyback cleanup: remove all expired OTP rows to prevent unbounded table growth
    sqlx::query!("DELETE FROM otp_codes WHERE expires_at < now()")
        .execute(&mut *tx)
        .await?;

    sqlx::query!(
        r#"
        INSERT INTO otp_codes (phone, code_hash, expires_at)
        VALUES ($1, $2, now() + interval '10 minutes')
        "#,
        phone,
        code_hash,
    )
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(code)
}

/// Check OTP rate limits by counting existing rows (no in-memory state).
///
/// Two tiers:
/// - Max 1 OTP per 60 seconds per phone
/// - Max 5 OTPs per hour per phone
///
/// # Errors
///
/// Returns `Err(AppError::RateLimited)` if either limit is exceeded.
/// Returns `Err(AppError::Database(_))` on DB failure.
pub async fn check_otp_rate_limit(pool: &PgPool, phone: &str) -> Result<(), AppError> {
    if std::env::var("SAMETE_TEST_MODE").as_deref() == Ok("true") {
        return Ok(());
    }

    let count_60s = sqlx::query_scalar!(
        r#"
        SELECT COUNT(*) AS "count!"
        FROM otp_codes
        WHERE phone = $1
          AND created_at > now() - interval '60 seconds'
        "#,
        phone,
    )
    .fetch_one(pool)
    .await?;

    if count_60s >= PHONE_LIMIT_PER_60S {
        return Err(AppError::RateLimited);
    }

    let count_1h = sqlx::query_scalar!(
        r#"
        SELECT COUNT(*) AS "count!"
        FROM otp_codes
        WHERE phone = $1
          AND created_at > now() - interval '1 hour'
        "#,
        phone,
    )
    .fetch_one(pool)
    .await?;

    if count_1h >= PHONE_LIMIT_PER_HOUR {
        return Err(AppError::RateLimited);
    }

    Ok(())
}

/// Check OTP rate limits by IP — mirrors `check_otp_rate_limit`'s shape and
/// error surface, keyed by network origin instead of phone.
///
/// # Errors
///
/// Returns `Err(AppError::RateLimited)` if either window's IP threshold is
/// exceeded. Returns `Err(AppError::Database(_))` on DB failure.
pub async fn check_otp_ip_rate_limit(pool: &PgPool, ip: &str) -> Result<(), AppError> {
    if std::env::var("SAMETE_TEST_MODE").as_deref() == Ok("true") {
        return Ok(());
    }

    let count_60s = sqlx::query_scalar!(
        r#"
        SELECT COUNT(*) AS "count!"
        FROM otp_ip_requests
        WHERE ip = $1
          AND created_at > now() - interval '60 seconds'
        "#,
        ip,
    )
    .fetch_one(pool)
    .await?;

    if count_60s >= IP_LIMIT_PER_60S {
        return Err(AppError::RateLimited);
    }

    let count_1h = sqlx::query_scalar!(
        r#"
        SELECT COUNT(*) AS "count!"
        FROM otp_ip_requests
        WHERE ip = $1
          AND created_at > now() - interval '1 hour'
        "#,
        ip,
    )
    .fetch_one(pool)
    .await?;

    if count_1h >= IP_LIMIT_PER_HOUR {
        return Err(AppError::RateLimited);
    }

    Ok(())
}

/// Record an OTP request from `ip` — counts toward the IP-dimension rate
/// limit. Mirrors `create_otp`'s piggyback-cleanup shape: rows older than the
/// longest rate-limit window are deleted before the insert, bounding table
/// growth. Always records regardless of `SAMETE_TEST_MODE` (mirrors
/// `create_otp`, which is also unconditional — only the *check* bypasses).
///
/// Returns the inserted row id so the caller can delete it if OTP delivery
/// later fails: an undelivered OTP must not consume a rate-limit slot,
/// mirroring the `otp_codes` cleanup-on-SMS-failure behavior.
///
/// # Errors
///
/// Returns `Err` on database failure.
pub async fn record_otp_ip_request(pool: &PgPool, ip: &str) -> Result<Uuid, AppError> {
    let mut tx = pool.begin().await?;

    sqlx::query!("DELETE FROM otp_ip_requests WHERE created_at < now() - interval '1 hour'")
        .execute(&mut *tx)
        .await?;

    let id = sqlx::query_scalar!(
        r#"
        INSERT INTO otp_ip_requests (ip)
        VALUES ($1)
        RETURNING id
        "#,
        ip,
    )
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(id)
}

/// Delete a previously recorded IP-dimension request — used when OTP
/// delivery fails so the undelivered request does not consume a rate-limit
/// slot (mirrors the `otp_codes` deletion in the same failure path).
///
/// # Errors
///
/// Returns `Err` on database failure.
pub async fn delete_otp_ip_request(pool: &PgPool, id: Uuid) -> Result<(), AppError> {
    sqlx::query!("DELETE FROM otp_ip_requests WHERE id = $1", id)
        .execute(pool)
        .await?;
    Ok(())
}

/// Verify an OTP code against the stored hash.
///
/// Selects the most recent non-expired code for the phone.
/// On success: deletes the OTP row, looks up the user, creates a session,
/// and returns `(user_id, session_token)`.
///
/// # Errors
///
/// Returns `Err(AppError::Unauthorized)` if no valid code exists, the code is
/// wrong, attempts are exhausted, or the user is not found / not active.
pub async fn verify_otp(
    pool: &PgPool,
    phone: &str,
    code: &str,
) -> Result<(Uuid, String), AppError> {
    let row = sqlx::query_as!(
        OtpRow,
        r#"
        SELECT id, code_hash, attempts
        FROM otp_codes
        WHERE phone = $1
          AND expires_at > now()
        ORDER BY created_at DESC
        LIMIT 1
        "#,
        phone,
    )
    .fetch_optional(pool)
    .await?;

    let row = row.ok_or(AppError::Unauthorized)?;

    // Exhausted attempt counter: delete and reject
    if row.attempts >= 3 {
        sqlx::query!("DELETE FROM otp_codes WHERE id = $1", row.id)
            .execute(pool)
            .await?;
        return Err(AppError::Unauthorized);
    }

    let submitted_hash = sha256_hex(code);

    if !constant_time_hash_eq(&submitted_hash, &row.code_hash) {
        sqlx::query!(
            "UPDATE otp_codes SET attempts = attempts + 1 WHERE id = $1",
            row.id
        )
        .execute(pool)
        .await?;
        return Err(AppError::Unauthorized);
    }

    // Code matches — consume it
    sqlx::query!("DELETE FROM otp_codes WHERE id = $1", row.id)
        .execute(pool)
        .await?;

    // Look up active user by phone
    let user_id = sqlx::query_scalar!(
        r#"SELECT id FROM users WHERE phone = $1 AND status = 'active'"#,
        phone,
    )
    .fetch_optional(pool)
    .await?
    .ok_or(AppError::Unauthorized)?;

    let token = create_session(pool, user_id).await?;
    Ok((user_id, token))
}

/// Create a new session and return the raw (unhashed) token for cookie use.
///
/// # Errors
///
/// Returns `Err` on database failure.
pub async fn create_session(pool: &PgPool, user_id: Uuid) -> Result<String, AppError> {
    use rand::RngCore as _;
    let mut bytes = [0u8; 32];
    rand::rng().fill_bytes(&mut bytes);
    let raw_token = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes);

    let token_hash = sha256_hex(&raw_token);

    sqlx::query!(
        r#"
        INSERT INTO sessions (token_hash, user_id, expires_at)
        VALUES ($1, $2, now() + interval '90 days')
        "#,
        token_hash,
        user_id,
    )
    .execute(pool)
    .await?;

    Ok(raw_token)
}

/// Validate a session from the raw cookie token value.
///
/// # Errors
///
/// Returns `Err(AppError::Unauthorized)` if the session is not found or expired.
pub async fn validate_session(pool: &PgPool, raw_token: &str) -> Result<Uuid, AppError> {
    let token_hash = sha256_hex(raw_token);

    let row = sqlx::query_as!(
        SessionRow,
        r#"
        SELECT user_id, expires_at
        FROM sessions
        WHERE token_hash = $1
        "#,
        token_hash,
    )
    .fetch_optional(pool)
    .await?;

    let row = row.ok_or(AppError::Unauthorized)?;

    let now = time::OffsetDateTime::now_utc();
    if row.expires_at < now {
        sqlx::query!("DELETE FROM sessions WHERE token_hash = $1", token_hash)
            .execute(pool)
            .await?;
        return Err(AppError::Unauthorized);
    }

    Ok(row.user_id)
}

/// Delete a session (logout).
///
/// # Errors
///
/// Returns `Err` on database failure.
pub async fn delete_session(pool: &PgPool, raw_token: &str) -> Result<(), AppError> {
    let token_hash = sha256_hex(raw_token);
    sqlx::query!("DELETE FROM sessions WHERE token_hash = $1", token_hash)
        .execute(pool)
        .await?;
    Ok(())
}

/// Get the current user from request cookies.
///
/// Used by server functions and route guards.
///
/// # Errors
///
/// Returns `Err(AppError::Unauthorized)` if no valid session exists or the user is inactive.
pub async fn current_user(
    pool: &PgPool,
    parts: &http::request::Parts,
) -> Result<CurrentUser, AppError> {
    let raw_token = extract_session_cookie(parts).ok_or(AppError::Unauthorized)?;
    let user_id = validate_session(pool, &raw_token).await?;

    let row = sqlx::query_as!(
        UserRow,
        r#"
        SELECT
            name,
            role AS "role: UserRole",
            status AS "status: UserStatus",
            onboarded
        FROM users
        WHERE id = $1
        "#,
        user_id,
    )
    .fetch_optional(pool)
    .await?
    .ok_or(AppError::Unauthorized)?;

    if row.status != UserStatus::Active {
        return Err(AppError::Unauthorized);
    }

    Ok(CurrentUser {
        id: user_id,
        name: row.name,
        role: row.role,
        onboarded: row.onboarded,
    })
}

// `CurrentUser` lives in `crate::types` so it's available in both SSR and WASM builds.
pub use crate::types::CurrentUser;

#[cfg(test)]
mod tests {
    use super::{constant_time_hash_eq, sha256_hex};

    // SHA-256 of the empty string — NIST FIPS 180-4 published test vector.
    // This verifies the algorithm identity, not any application constant.
    const SHA256_OF_EMPTY_STRING: &str =
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

    #[test]
    fn sha256_hex_matches_published_empty_string_vector() {
        assert_eq!(sha256_hex(""), SHA256_OF_EMPTY_STRING);
    }

    #[test]
    fn sha256_hex_is_deterministic_for_same_input() {
        let first = sha256_hex("hello");
        let second = sha256_hex("hello");
        assert_eq!(first, second);
    }

    #[test]
    fn sha256_hex_produces_distinct_digests_for_distinct_inputs() {
        assert_ne!(sha256_hex("abc"), sha256_hex("abd"));
    }

    #[test]
    fn sha256_hex_output_is_64_lowercase_hex_characters() {
        let digest = sha256_hex("any input");
        assert_eq!(digest.len(), 64);
        assert!(digest.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn constant_time_hash_eq_accepts_equal_digests() {
        let digest = sha256_hex("secret");
        assert!(constant_time_hash_eq(&digest, &digest));
    }

    #[test]
    fn constant_time_hash_eq_rejects_different_digests() {
        let digest_a = sha256_hex("correct");
        let digest_b = sha256_hex("incorrect");
        assert!(!constant_time_hash_eq(&digest_a, &digest_b));
    }

    #[test]
    fn constant_time_hash_eq_rejects_empty_against_non_empty() {
        let digest = sha256_hex("something");
        assert!(!constant_time_hash_eq("", &digest));
        assert!(!constant_time_hash_eq(&digest, ""));
    }
}

/// DB-backed rate-limit tests. Real Postgres, no mocks — the behavior under
/// test IS the SQL window logic. Uses `DATABASE_URL`, the same variable the
/// `sqlx::query!` macros already require to compile this module: no new
/// operational dependency beyond what `--features ssr` already needs.
#[cfg(test)]
mod rate_limit_tests {
    use super::{
        AppError, IP_LIMIT_MULTIPLIER, IP_LIMIT_PER_60S, IP_LIMIT_PER_HOUR, PHONE_LIMIT_PER_60S,
        PHONE_LIMIT_PER_HOUR, check_otp_ip_rate_limit, check_otp_rate_limit, record_otp_ip_request,
    };
    use sqlx::PgPool;

    async fn test_pool() -> PgPool {
        // SAMETE_TEST_MODE bypasses every rate-limit check (see the phone-
        // and IP-dimension check functions). If it leaked in from a sourced
        // e2e env, these tests would pass without exercising anything —
        // fail loudly instead of lying about coverage.
        assert_ne!(
            std::env::var("SAMETE_TEST_MODE").as_deref(),
            Ok("true"),
            "unset SAMETE_TEST_MODE to run rate_limit_tests for real"
        );
        let url = std::env::var("DATABASE_URL")
            .expect("DATABASE_URL must be set to run auth::rate_limit_tests (see .env.example)");
        PgPool::connect(&url)
            .await
            .expect("failed to connect to DATABASE_URL")
    }

    /// Synthetic, collision-proof key — no real IP looks like this.
    fn unique_ip() -> String {
        format!("test-ip-{}", uuid::Uuid::new_v4())
    }

    /// Synthetic, collision-proof key — no real phone looks like this.
    fn unique_phone() -> String {
        format!("+380test{}", uuid::Uuid::new_v4().simple())
    }

    async fn cleanup_ip(pool: &PgPool, ip: &str) {
        sqlx::query!("DELETE FROM otp_ip_requests WHERE ip = $1", ip)
            .execute(pool)
            .await
            .expect("cleanup failed");
    }

    async fn cleanup_phone(pool: &PgPool, phone: &str) {
        sqlx::query!("DELETE FROM otp_codes WHERE phone = $1", phone)
            .execute(pool)
            .await
            .expect("cleanup failed");
    }

    // Numbers pinned here, not just described in prose: IP tier = phone tier
    // × IP_LIMIT_MULTIPLIER. Changing either constant without updating this
    // test fails the build — the derivation and the phone tier's own values
    // are locked together.
    #[test]
    fn ip_limit_tiers_are_pinned_multiples_of_the_phone_tiers() {
        assert_eq!(PHONE_LIMIT_PER_60S, 1);
        assert_eq!(PHONE_LIMIT_PER_HOUR, 5);
        assert_eq!(IP_LIMIT_MULTIPLIER, 10);
        assert_eq!(IP_LIMIT_PER_60S, 10);
        assert_eq!(IP_LIMIT_PER_HOUR, 50);
    }

    #[tokio::test]
    async fn ip_check_passes_below_the_60s_threshold_and_blocks_at_it() {
        let pool = test_pool().await;
        let ip = unique_ip();

        for _ in 0..IP_LIMIT_PER_60S - 1 {
            record_otp_ip_request(&pool, &ip)
                .await
                .expect("record failed");
        }
        assert!(
            check_otp_ip_rate_limit(&pool, &ip).await.is_ok(),
            "must allow one more request just below the 60s threshold"
        );

        record_otp_ip_request(&pool, &ip)
            .await
            .expect("record failed");
        assert!(matches!(
            check_otp_ip_rate_limit(&pool, &ip).await,
            Err(AppError::RateLimited)
        ));

        cleanup_ip(&pool, &ip).await;
    }

    #[tokio::test]
    async fn ip_check_ignores_requests_outside_the_60s_window() {
        let pool = test_pool().await;
        let ip = unique_ip();

        // More than IP_LIMIT_PER_60S rows, all timestamped outside the 60s
        // window but inside the 1h window (and below IP_LIMIT_PER_HOUR) —
        // the 60s check must ignore them entirely.
        let stale_count = IP_LIMIT_PER_60S + 5;
        assert!(
            stale_count < IP_LIMIT_PER_HOUR,
            "test setup must stay under the hour tier to isolate the 60s window"
        );
        for _ in 0..stale_count {
            sqlx::query!(
                r#"
                INSERT INTO otp_ip_requests (ip, created_at)
                VALUES ($1, now() - interval '90 seconds')
                "#,
                ip,
            )
            .execute(&pool)
            .await
            .expect("insert failed");
        }

        assert!(
            check_otp_ip_rate_limit(&pool, &ip).await.is_ok(),
            "rows outside the 60s window must not count toward it"
        );

        cleanup_ip(&pool, &ip).await;
    }

    #[tokio::test]
    async fn ip_check_blocks_at_the_1h_threshold_even_outside_the_60s_window() {
        let pool = test_pool().await;
        let ip = unique_ip();

        // Outside the 60s window, inside the 1h window, exactly at the
        // hourly threshold.
        for _ in 0..IP_LIMIT_PER_HOUR {
            sqlx::query!(
                r#"
                INSERT INTO otp_ip_requests (ip, created_at)
                VALUES ($1, now() - interval '5 minutes')
                "#,
                ip,
            )
            .execute(&pool)
            .await
            .expect("insert failed");
        }

        assert!(matches!(
            check_otp_ip_rate_limit(&pool, &ip).await,
            Err(AppError::RateLimited)
        ));

        cleanup_ip(&pool, &ip).await;
    }

    #[tokio::test]
    async fn ip_dimension_is_independent_of_the_phone_dimension() {
        let pool = test_pool().await;
        let ip = unique_ip();
        let phone = unique_phone();

        // Trip the phone dimension only.
        sqlx::query!(
            r#"
            INSERT INTO otp_codes (phone, code_hash, expires_at)
            VALUES ($1, 'x', now() + interval '10 minutes')
            "#,
            phone,
        )
        .execute(&pool)
        .await
        .expect("insert failed");
        assert!(matches!(
            check_otp_rate_limit(&pool, &phone).await,
            Err(AppError::RateLimited)
        ));

        // The IP dimension, untouched, must still be open.
        assert!(check_otp_ip_rate_limit(&pool, &ip).await.is_ok());

        // Now trip the IP dimension only.
        for _ in 0..IP_LIMIT_PER_60S {
            record_otp_ip_request(&pool, &ip)
                .await
                .expect("record failed");
        }
        assert!(matches!(
            check_otp_ip_rate_limit(&pool, &ip).await,
            Err(AppError::RateLimited)
        ));

        // The phone dimension, for a different untouched phone, must still be open.
        let other_phone = unique_phone();
        assert!(check_otp_rate_limit(&pool, &other_phone).await.is_ok());

        cleanup_ip(&pool, &ip).await;
        cleanup_phone(&pool, &phone).await;
    }
}

// ── Server function context helpers ─────────────────────────────────────────

/// Extract the database pool and authenticated user from server function context.
///
/// Combines context extraction + session validation into one call.
///
/// # Errors
///
/// Returns `Err(ServerFnError)` if context is missing or session is invalid.
pub async fn require_auth() -> Result<(PgPool, CurrentUser), leptos::prelude::ServerFnError> {
    let pool = leptos::context::use_context::<PgPool>()
        .ok_or_else(|| leptos::prelude::ServerFnError::new("no database pool in context"))?;
    let parts = leptos::context::use_context::<http::request::Parts>()
        .ok_or_else(|| leptos::prelude::ServerFnError::new("no request parts in context"))?;

    let user = current_user(&pool, &parts)
        .await
        .map_err(AppError::into_server_fn_error)?;

    Ok((pool, user))
}

/// Extract the database pool and verify the caller is an admin.
///
/// # Errors
///
/// Returns `Err(ServerFnError)` if not authenticated or not an admin.
pub async fn require_admin() -> Result<(PgPool, CurrentUser), leptos::prelude::ServerFnError> {
    let (pool, user) = require_auth().await?;

    if user.role != crate::types::UserRole::Admin {
        return Err(AppError::Forbidden.into_server_fn_error());
    }

    Ok((pool, user))
}
