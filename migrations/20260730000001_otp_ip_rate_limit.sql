-- IP dimension for OTP rate limiting. A separate table, not a column on
-- otp_codes: this is a distinct rate-limit axis (network origin) counted
-- over its own window, with none of otp_codes' verification concerns
-- (code_hash, attempts, expires_at).
CREATE TABLE otp_ip_requests (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    ip TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_otp_ip_created ON otp_ip_requests (ip, created_at DESC);
