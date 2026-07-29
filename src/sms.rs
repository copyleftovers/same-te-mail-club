use std::time::Duration;

use crate::config::Config;

const TURBOSMS_SEND_URL: &str = "https://api.turbosms.ua/message/send.json";
const RETRY_DELAY: Duration = Duration::from_secs(1);
const HTTP_TIMEOUT: Duration = Duration::from_secs(10);

/// Sentinel phone that forces a deterministic send failure in dry-run mode,
/// gated on `SAMETE_TEST_MODE` so it can never fire outside the E2E harness.
///
/// Dry-run (the only mode any test suite runs under) always returns `Ok` —
/// there is no way to observe the app's failed-send UI
/// (`.badge[data-status="error"]` on the SMS report, reachable in production
/// on a genuine `TurboSMS` error) without a hook. Mirrors the fixed-OTP
/// test-mode sentinel in `auth.rs`. Kept EXACTLY in sync with
/// `end2end/tests/visual-audit.spec.ts` (`AUDIT_PHONES.SENTINEL`).
///
/// Applied only in [`send_notification_sms`], NOT in [`send_sms`] itself:
/// `send_sms` is also the OTP-delivery primitive (`pages/login.rs`), and the
/// sentinel participant must be able to complete their OWN registration OTP
/// on this same phone — only admin-triggered batch notifications should see
/// the forced failure.
pub const TEST_FORCED_FAILURE_PHONE: &str = "+380680000006";

/// Build a shared HTTP client for SMS delivery.
///
/// Called once at startup. The returned client enforces a 10-second timeout
/// per request and reuses connections across all SMS calls.
///
/// # Errors
///
/// Returns `Err` if the TLS backend or client builder fails.
pub fn build_http_client() -> Result<reqwest::Client, reqwest::Error> {
    reqwest::ClientBuilder::new().timeout(HTTP_TIMEOUT).build()
}

/// Send an SMS via the `TurboSMS` API.
///
/// When `config.sms_dry_run` is true, the message is logged instead of sent.
///
/// Uses the shared `client` for connection reuse and enforced timeout.
/// On transient errors (HTTP 5xx or network failure), retries once after
/// one second. Client errors (4xx) are not retried.
///
/// # Errors
///
/// Returns `Err` on HTTP transport error, non-success API response,
/// missing `response_result` in the `TurboSMS` payload, or a non-zero
/// `response_code` in any result entry.
pub async fn send_sms(
    config: &Config,
    client: &reqwest::Client,
    phone: &str,
    message: &str,
) -> Result<(), SmsError> {
    if config.sms_dry_run {
        tracing::info!(
            phone = phone,
            message = message,
            "[DRY RUN] SMS would be sent"
        );
        return Ok(());
    }

    let body = serde_json::json!({
        "recipients": [phone],
        "sms": {
            "sender": config.turbosms_sender,
            "text": message,
        }
    });

    match post_to_turbosms(client, config, &body).await {
        Ok(()) => Ok(()),
        Err(e) if is_transient(&e) => {
            tracing::warn!(phone = phone, error = %e, "transient SMS error, retrying in 1s");
            tokio::time::sleep(RETRY_DELAY).await;
            post_to_turbosms(client, config, &body).await
        }
        Err(e) => Err(e),
    }
}

/// Send an admin-triggered batch notification (season-open, assignment,
/// confirm-nudge, receipt-nudge) — thin wrapper over [`send_sms`] that
/// additionally honors [`TEST_FORCED_FAILURE_PHONE`] in dry-run + test mode.
///
/// Deliberately NOT applied inside `send_sms` itself: OTP delivery
/// (`pages/login.rs`) calls `send_sms` directly and must succeed for the
/// sentinel phone too, so its own registration OTP isn't blocked by the
/// same hook used to test the failed-notification UI.
///
/// # Errors
///
/// Same as [`send_sms`], plus the forced sentinel failure.
pub async fn send_notification_sms(
    config: &Config,
    client: &reqwest::Client,
    phone: &str,
    message: &str,
) -> Result<(), SmsError> {
    if config.sms_dry_run
        && phone == TEST_FORCED_FAILURE_PHONE
        && std::env::var("SAMETE_TEST_MODE").as_deref() == Ok("true")
    {
        tracing::info!(
            phone = phone,
            "[DRY RUN] forced failure (test-mode sentinel phone)"
        );
        return Err(SmsError::ApiError(
            "simulated failure (test-mode sentinel phone)".to_owned(),
        ));
    }
    send_sms(config, client, phone, message).await
}

/// Execute a single POST to `TurboSMS` and validate the response.
async fn post_to_turbosms(
    client: &reqwest::Client,
    config: &Config,
    body: &serde_json::Value,
) -> Result<(), SmsError> {
    let response = client
        .post(TURBOSMS_SEND_URL)
        .bearer_auth(&config.turbosms_token)
        .json(body)
        .send()
        .await?;

    let status = response.status();
    if !status.is_success() {
        let text = response.text().await.unwrap_or_default();
        return Err(if status.is_server_error() {
            SmsError::TransientApiError(format!("HTTP {status}: {text}"))
        } else {
            SmsError::ApiError(format!("HTTP {status}: {text}"))
        });
    }

    validate_turbosms_response(response).await
}

/// Parse the `TurboSMS` JSON response and ensure every recipient succeeded.
///
/// Requires `response_result` to be present as an array.
/// Each entry must have `response_code == 0`; any non-zero code or
/// missing `response_code` is treated as an error.
async fn validate_turbosms_response(response: reqwest::Response) -> Result<(), SmsError> {
    let body = response.text().await?;
    tracing::debug!(raw_body = %body, "TurboSMS response body");

    let json: serde_json::Value = serde_json::from_str(&body)?;

    let results = json
        .get("response_result")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| {
            SmsError::ApiError("missing response_result in TurboSMS response".to_owned())
        })?;

    for result in results {
        let code = result
            .get("response_code")
            .and_then(serde_json::Value::as_i64)
            .ok_or_else(|| {
                SmsError::ApiError("missing response_code in TurboSMS result entry".to_owned())
            })?;

        if code != 0 {
            let msg = result
                .get("response_status")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("unknown error")
                .to_owned();
            return Err(SmsError::ApiError(msg));
        }
    }

    Ok(())
}

/// Whether an error is transient and worth retrying.
fn is_transient(error: &SmsError) -> bool {
    match error {
        SmsError::HttpError(e) => e.is_timeout() || e.is_connect(),
        SmsError::TransientApiError(_) => true,
        SmsError::ApiError(_) | SmsError::JsonError(_) => false,
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SmsError {
    #[error("TurboSMS API error: {0}")]
    ApiError(String),
    #[error("TurboSMS transient error: {0}")]
    TransientApiError(String),
    #[error("HTTP error: {0}")]
    HttpError(#[from] reqwest::Error),
    #[error("JSON error: {0}")]
    JsonError(#[from] serde_json::Error),
}
