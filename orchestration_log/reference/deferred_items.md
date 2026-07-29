# Deferred Items

Currently-open items only. Resolved items are deleted, not stamped — history lives in `codebase_state.md` Changes sections and `history/*/session.md`. Last swept: 2026-07-29.

## Open

- Manifesto SubagentStart oath hook injects 0 constitution elements — plugin-side, outside this repo's control; mitigated per-dispatch by carrying full manifesto paths in every prompt, but the hook itself is unfixed and taxes every subagent dispatch (first flagged: 2026-07-03).
- IP-based OTP rate-limiting absent — only phone-keyed limits exist (`check_otp_rate_limit`); needs middleware or an external store to add an IP dimension (first flagged: 2026-06-22).
- Mechanical/geometric visual assertions unbuilt — zero clip/overflow/overprint/`scrollWidth<=innerWidth` checks in `visual-audit.spec.ts` (the 2026-07-29 INS-09 gate covers count-integrity, not geometry); agent eyes remain the only geometric gate (first flagged: 2026-06-25).
- `#[cfg(any(feature = "ssr", test))]` gate formula (10 sites across `phone.rs`, `invite_codes.rs`, `assignment.rs`, `home.rs`) has no orienting WHY comment for future module authors — cosmetic, add on next touch (first flagged: 2026-07-12).
- Orphan Postgres DB `samete_ssr_debug2` still exists — `psql -c 'DROP DATABASE samete_ssr_debug2;'` at convenience (first flagged: 2026-07-10).
- `cohort-seed.sql` uses bare `ON CONFLICT DO NOTHING` (×5, no conflict target) — works, documented as deliberate, but untightened; add explicit conflict targets on next touch (first flagged: 2026-07-11).
- CyGrotesk `є` glyph is a one-glyph type-design defect (near-с notch/blob; full 74/74 Ukrainian cmap coverage confirmed in every brand cut incl. foundry OTF) — SHELVED by owner 2026-07-29; shipped Mont-SemiBold carve-out stands; only upgrade path = commission a corrected uni0454. The landing page (separate repo) ships the defect raw in `.step h3`. Evidence: `recon/2026-07-29/font-glyph-audit.md` (first flagged: 2026-07-17 as R2-01; re-scoped 2026-07-29).
- Playwright `page.clock` loses WASM timer interception after long real-time action sequences on the same document — isolated probes intercept the toast timeline fine; embedded in a long test they don't. Blocks deterministic mid-transition captures (toast `data-state="leaving"` frame dropped from the matrix; robust not-visible auto-dismiss assertion stands). Comment at the toast-lifecycle block in `visual-audit.spec.ts` (first flagged: 2026-07-29).
- `error.rs` `FIELD_DISCRIMINANT_SEPARATOR` doc-comment consumer list omits the new admin swap-form consumer — one-line doc nit, fold on next touch (quality review 2026-07-29).
- `.badge[data-status="error"]` (SMS-failure path, `admin/page.rs` gated on `report.failed>0`) is code-real but capture-unreachable under dry-run SMS — needs a forced render or seeded failure for pixel coverage (SC-02; first flagged: 2026-07-29).
- `admin-season-cancelled` / terminal-season create-form capture: NOTE 2026-07-29 — source-verification (w1-verifier) found `page.rs:791-806` renders the create-form via `is_terminal` (Complete+Cancelled), refuting the "structurally unreachable" claim; the CAPTURE of that state is still absent. Re-scoped from product-decision to capture-gap (first flagged: 2026-06-25).
- `.btn[data-variant="link"]:disabled` renders `--color-text-muted` at 0.45 alpha — near-illegible in dark (OTP resend cooldown label). App-wide `:disabled` rule; needs its own unit (first flagged: 2026-07-29, auth intervention out-of-scope surface).
- Toast text sits at x≈20 while every other element on admin desktop aligns at x≈145 — the only element breaking the page's alignment spine (full-width sticky band was deliberate; candidate fix = content-column-aligned inner text). Evidence: recon/2026-07-29/design-judgment.md tail (first flagged: 2026-07-29).
- `mail_club.spec.ts:426` "participant C enrolls" 10s click-timeout flake observed once (cascaded 37 skips); re-run clean; documented flake class — add a deferred investigation if it recurs (first flagged: 2026-07-29).

## Decisions pending (not code work)

- `orchestration_log/reference/implementation_plan.md` (22KB, dated April, unreferenced anywhere) — needs a user keep/archive/delete call (first flagged: 2026-07-12).
