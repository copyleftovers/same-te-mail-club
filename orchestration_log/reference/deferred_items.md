# Deferred Items

Currently-open items only. Resolved items are deleted, not stamped — history lives in `codebase_state.md` Changes sections and `history/*/session.md`. Last swept: 2026-07-30 (overnight debt wave: every fixable item was fixed and integrated; entries below are the residue).

## Open

- Manifesto SubagentStart oath hook injects 0 constitution elements — plugin-side, outside this repo's control; mitigated per-dispatch by carrying full manifesto paths in every prompt, but the hook itself is unfixed and taxes every subagent dispatch (first flagged: 2026-07-03).
- CyGrotesk `є` glyph: NATIVE glyph ships as of 2026-07-30 (owner ruling; carve-out removed in `f5fd805`). The foundry outline's weak є-vs-с differentiation is accepted; the only upgrade path remains commissioning a corrected uni0454. The landing page (separate repo) renders the same native glyph. Evidence: `recon/2026-07-29/font-glyph-audit.md` + `glyph-truth.md` (first flagged: 2026-07-17 as R2-01; re-scoped twice).
- Stale locked platform worktree `.claude/worktrees/otp-ip-ratelimit` holds a pre-rebase copy of the integrated rate-limit branch — remove when the platform unlocks it (first flagged: 2026-07-30).

## Decisions pending (not code work)

(none)
