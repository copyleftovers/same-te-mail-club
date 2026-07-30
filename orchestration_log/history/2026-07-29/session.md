# Session 2026-07-29 — UI/UX fault campaign, next layer

## Checkpoint — 14:58

### Narrative
- ARRIVE + persona binding (5-element constitution). Origin/main in sync @ 1a3c8a5, CI green, prior campaign shipped.
- **Investigation wave (6 sonnet agents, parallel)** into the last 3 sessions (2026-07-12/13/15) along six axes: deferred visual debt (q1), unexamined capture surface (q2), recurring defect families (q3), review-method blind spots (q4), UX-flow leads (q5), user-voice closure ledger (q6). All outputs: `recon/2026-07-29/investigations/`.
- **Opus synthesis** → `recon/2026-07-29/LEAD-CATALOG.md`: 51 leads (24 verify / 13 fix / 8 product / 4 design / 2 instrument), 11 instruments, 15-row do-not-re-litigate table, 6-wave dispatch manifest, 7 contradictions (3 gating).
- **Wave-0 owner forks answered** (AskUserQuestion): image-based walk (live walk too cumbersome due to DB setup); SSR 500 = parallel thread but verify-not-already-fixed first; deactivate = confirm-step only; є glyph = investigate-and-shelve ("if the font lacks extended Cyrillic I need to change the whole brand identity").
- **Wave-1 confirmations (4 read-only agents)**: 3 contradictions resolved by primary source (true capture inventory = 167; `ready` badge emitted+captured, `pending` never a badge, `error` badge code-real but capture-unreachable under dry-run SMS; hero-logo drop was taste not measurement → AE-01 stays open); source verification (DOC-01 deferred entry STALE/refuted; UX-01/02/03/05 confirmed open); INS-02 sweep (11 bypass instances, 8 definite); INS-03 computed contrast matrix (89 pairings — **accent 3.88:1 both modes, a real AA fail the docs claimed as 4.6:1**; dark stepper digit 4.22; loading-opacity dilution).
- **Font forensics**: CyGrotesk has FULL 74/74 Ukrainian cmap coverage in every cut incl. foundry OTF — є is a one-glyph *design* defect (drawn as a near-с notch/blob, 11–14% pixel diff vs 16–24% for other Ukrainian-exclusive letters). No brand change warranted; shipped Mont carve-out sufficient; landing page (other repo) ships the defect raw. `recon/2026-07-29/font-glyph-audit.md`.
- **SSR panic thread**: reproduced 21/22,367 concurrent SSR requests; root cause = leptos_i18n 0.6.1 `Effect::new_isomorphic` cookie-sync racing per-request scope disposal (NOT app code; historical suspects cleared; the 2026-06-25 deferred entry partly traced to a misattributed benign log line). No upstream fix (0.6.2 irrelevant), no feature flag skips the effect → authorized full removal of the reactive i18n context (single-locale product; td!/td_string! only).
- **Five units implemented → spec(pixels folded) → quality → integrated** (each unit's FAIL/fix cycles below):
  1. `385cf8d`+`1503125` contrast foundation — accent oklch L 0.63→0.59 (4.58:1), dark `--color-step-idle` 0.30→0.27 (4.66:1), `.btn[aria-busy]` opacity removed (no value passes AA; solid fill), doc value-sync incl. hex round-trips, theme-color mirror.
  2. `b65c720..42e05bb` admin trio — UX-02 deactivate confirm gate (mirrors cancel-season dialog), UX-01 receipt-note display (new query + .sqlx), UX-04 SMS label, + confirm-dialog capture.
  3. `03fdba4..927606c` capture matrix — INS-01 expansion (640–1279 zone + 640px boundary, focus/hover, reduced-motion, DPR-2, above-fold, toast lifecycle) + INS-09 two-direction integrity gate; 225 shots.
  4. `68da578` i18n — reactive I18nContext removed, 209 sites → td!/td_string!; SSR HTML byte-identical; **pre-swap 136 panics/41,408 vs post-swap 0/42,279**.
  5. `8e9f2e4..36630fa` INS-02 bypasses — swap form joins field-error discriminant contract, primitives adoption, + **13× `attr:aria-busy` → bare (loading styling had NEVER fired at runtime)**.
- **Owner walk surface**: `end2end/screenshots/walk.html` (35 states, 6 flow-ordered sections, 225/225 referenced-verified); set refreshed twice, current at `36630fa`. Owner inspection pending.

### Decisions
| Decision | Context | Rationale |
|----------|---------|-----------|
| Darken brand accent to true AA (L0.59, #E22A12) | INS-03 computed 3.88:1 vs doc-claimed 4.6:1 | design-system AA commitment is binding; doc hex never round-tripped; owner veto surfaced twice, not exercised |
| Remove loading opacity entirely | No opacity value passes AA across variants/modes | solid fill = only computed-safe option; cursor+pointer-events remain |
| Authorize 209-site i18n td! swap (remove reactive context) | No upstream fix; effect registration unconditional | single-locale product → reactive layer is dead weight; byte-equivalence gate made it safe; sequenced AFTER admin unit (140 shared sites) |
| Deactivate stays terminal, confirm-only | Owner answer | reactivate = new domain op, declined |
| є: keep carve-out, shelve | Forensics: design defect, not coverage gap | only upgrade path = commission corrected uni0454; no brand change |
| Owner walk = image-based on refreshed 225-set | Owner: live walk too cumbersome (DB setup) | captures must be "meaningful and complete" → INS-01/09 became the walk surface |
| Fix waves proceeded during owner walk | Confirmed defects need no walk input | owner's "now in parallel" bias; walk findings fold in later |
| RV5-03 deadline-field aria rows left as-is (no-op) | INS-02 rows 4–5 | documented deliberate design + E2E assertion dependency |

### Failures
| Failure | Root cause | Correction |
|---------|-----------|------------|
| Implementers repeatedly idle mid-verification (fix-found ×3, adm-leaves ×2, impl-capture ×2, fix-bypass ×2) | agents treat backgrounded runs as idle-able | bg log watchers (until-loop Bash) + foreground-finish mandates + orchestrator ran mechanical gates itself after 2nd stall |
| Foundation spec FAIL: theme-color still old hex | unit missed its own blast radius (hand-mirror comment) | fix cycle 1503125 + 2 stale guidance refs |
| Admin spec FAIL: no rendered evidence of confirm dialog | dialog state never captured | added __confirm-dialog capture, re-shot, PASS |
| Bypass spec FAIL: 13 attr:aria-busy sites missed | implementer numbering skipped a sweep row | fix 36630fa; reviewer reconciliation mandate caught it |
| impl-capture 3 identical suite failures on toast "leaving" assertion | page.clock loses timer interception after long real-time action sequences (isolated probes: toast itself correct) | dropped mid-transition frame; robust not-visible auto-dismiss assertion; finding documented in-code |
| Escalated fix-bypass as unresponsive when it had delivered 12 min earlier | inbox message-race | check commit timestamps before replacement threats |
| q1's "280 sites" i18n estimate | grep without word boundary (t!( matches format!() | fix-i18n re-inventoried: 209; verify-then-fix absorbed it |

### Working State
- main @ `36630fa`, **11 commits ahead of origin, UNPUSHED — owner pushes** (standing rule). Clean tree, zero worktrees.
- Owner mid-walk on walk.html @ 36630fa render; findings will seed the next fix wave.
- **CI-preflight note**: per-unit gates all ran (i18n unit ran mode=full E2E on 68da578: 117/2/0; bypass unit ran clippy+tests+visual on 36630fa) — but no single mode=full run exists on FINAL main 36630fa; run one before push.
- 15:10 one-shot safety-net cron armed (user-ordered). Heartbeat wakeup loop active.
- Open catalog items: 3 needs-pixel-check INS-02 rows; SC-02 error-badge forced render; AE-01 hero-mark scale + SC-03 toast differentiation (design-judgment on fresh pixels); DOC-02 confetti z-index doc-sync; error.rs consumer-list doc nit (quality fold-later).
- Active agents (warm, addressable): fix-bypass, spec-byp, qual-byp, spec-fnd, qual-fnd, spec-adm, qual-adm, spec-cap, qual-cap, spec-i18n, qual-i18n, fix-i18n, impl-capture, fix-found, adm-leaves, walk-curator, synth-leads, inv-q1..q6, w1-* (most idle/complete).

## Checkpoint — 20:41 (owner-walk interventions)

### Narrative
- Design-judge (opus, fresh pixels + q6 rubric): AE-01 hero-mark → FIX (measured: 3.5rem inherited the removed wordmark's constraint; raised to 5.5rem, integrated `f4ab4c6`); SC-03 toast neutrality → CLOSE; bonus observation: toast text at x≈20 breaks the x≈145 admin alignment spine (recorded in design-judgment.md, no verdict).
- Leaf unit `3cfe278`+`ecfc031` (invite-label canonical .info-list + error.rs consumer-list doc) integrated — closed all INS-02 rows.
- **Owner walk round 1 (auth)**: pill/rect mix "sloppy" (perceptual end-cap weight), OTP sizing/label alignment anarchic, unique field→button gaps, error-variant reflow. → opus design investigation (image mandate enforced mid-flight by owner hand-interrupt — queued SendMessage only delivers at idle) → auth-intervention-plan (29 images attested, 4 rules: radius-by-layout-role, one-spine-two-zones, three-value rhythm, state-swap slots) → opus implementer (4 commits, all gates, 1 pixel-caught fix: link-button padding-inline held ink 21px off spine; 5 adjudicated deviations) → spec PASS (opus) + quality YES → **integrated `2fcbd96`**.
- **Owner walk round 2 (home)**: mobile header logo not leftmost; desktop full-width CTA; postcard wish ("instantly recognizable, not inspired-to-illegibility"); deadline-callout stripe breaks type flow; existing-address state duplicate; assigning state question; receipt-confirmed hides recipient. Owner then AWAY — zero escalation, "brilliant results not brilliant excuses"; Assigning chip: "shouldn't exist at all".
- Parallel: home-designer (opus; header root cause = 16:9 viewBox dead padding — mark ink at x39 vs x16 spine; postcard = stamp+stacked-address; callout → Body-emphasis level; --size-action-max cap) + home-logic (sonnet; existing-address = capture-duplicate not app bug; assigning = phase-bound KEEP; receipt-confirmed = real bug, recipient fields discarded at home.rs:196-252).
- impl-home (opus): 10 commits. Mid-unit conflict: implementer seeded the fresh-address arm via psql before my DROP directive landed (delivery race); its deeper trace showed the arm is unreachable-by-construction (onboarding always upserts address; zero deletes). Directive executed at next idle: arm dropped per 2026-07-11 precedent, focus/hover coverage relocated to the reachable state, INS-09 51/50. The one-time seeded render exposed a REAL bug: global `.field + .field` margin colliding with row layout (45px vs canonical 24px) → `.field-row` primitive.
- Spec review r1 (opus): FAIL — 4/5 owner complaints resolved in measured pixels; postcard geometrically exact but NOT recognizable (empty dashed slot = "missing image" signifier; near-invisible dark 1.99:1; 81px dead band). → postcard-v2 (designer): slot→AFFIXED OBJECT — solid muted fill (reassigning token, 7.43/5.36:1), perforation via dashed surface-colored border, right float collapsing the band, 56×70. → impl `97735c4`, all v2 numbers green, heights REDUCED. → **blind-read gate** (fresh unprimed sonnet): named "postage stamp / mailing label" FIRST on both light+dark images. → spec re-review PASS, quality YES → **integrated `97735c4`**.
- Final: full preflight **116/2/0** (=118-suite total after capture-test removal), pristine walk set **221** (51×4+3+8+2+4), walk.html regenerated (34 states, 221/221 verified).

### Decisions
| Decision | Context | Rationale |
|----------|---------|-----------|
| Drop (not seed) the unreachable enrollment capture arm | impl-home proposed guarded psql seeding | 2026-07-11 precedent + walk-set honesty; reviewer independently ruled drop "stronger than the opt-in gate I would have ordered" |
| Keep relocated focus/hover coverage on the reachable state | dropped arm hosted the only block-CTA focus capture | button-state coverage ≠ arm coverage; reviewer upheld |
| C5d rationale-based ruling | literal 200px-ink floor unsatisfiable by short strings | available-column measure (261px ≥ 200) is the rationale's real target |
| Blind-read gate as the recognition instrument | contrast/teeth-counts are proxies | unprimed fresh agent naming the object first = the honest test |
| Assigning chip removed, state kept | owner: chip "shouldn't exist"; logic: phase-bound state | verified ready-badge had no other emitter; doc-synced to forward-prep |
| Auth Rule A radius change + home CTA cap owned, not escalated | owner: ask only genuine taste forks | both derive directly from owner's own complaints |

### Failures
| Failure | Root cause | Correction |
|---------|-----------|------------|
| Walk set dropped to 221 mid-day (4 broken gallery refs) | I ran full-mode capture AFTER visual (full overwrites with fewer reachable states) | order fixed: full FIRST, visual LAST |
| impl-home seeded the arm against my pending directive | SendMessage delivers only at idle boundaries | no fault; verify delivery timing before treating as defiance; owner hand-interrupt is the only preemption (+ TaskStop with correct id form, per owner) |
| Postcard v1 failed recognition despite passing all geometry | plan spec'd the stamp SLOT (empty outline = learned "missing image" signifier) | v2: affixed filled object; geometry gates cannot test recognition — blind-read added |
| Reviewer's artifact set rewritten during review (PROCESS-6) | concurrent capture runs on one screenshot dir | one writer per screenshot dir during a pixel gate; commit before capture (INDEX HEAD stamp) |

### Working State
- main @ `97735c4`, **29 commits ahead of origin, UNPUSHED — owner pushes**. Clean tree (3 reference docs carry checkpoint edits, uncommitted). Zero worktrees.
- Walk surface: end2end/screenshots/walk.html @ 97735c4, 34 states, 221/221 verified. Owner walked auth + participant home only; admin/onboarding/global sections unreviewed by owner. Copy issues deferred by owner to another session.
- Suite shape now: 42 capture tests / 118 total E2E (116/2/0 full-mode); INS-09 constants 51/50; INDEX carries HEAD stamp.
- Deferred adds: .btn:disabled link-variant dark contrast; toast alignment-spine observation; mail_club enroll-click flake (watch for recurrence).

## Checkpoint — 03:16 (2026-07-30, overnight: debt wave + V3)

### Narrative
- **Owner re-walk verdict** on the round-2 render: "improved but broken in NEW ways — unacceptable." Root cause owned: Rule B's one-left-spine overcorrected at desktop widths (content flushed left inside wide centered containers). Plus: postcard styling LIKED but proportions "unnaturally stretched"; OTP meta rows mis-justified; envelope margin rhythm.
- **Owner directive**: "everything you filed as deferred must actually be fixed RIGHT NOW" + є challenge ("i call bullshit... it worked fine before") + final є ruling ("USE THE FUCKING NATIVE GLYPH") + safety nets 01:10/06:15 + full overnight autonomy.
- **є truth (adversarial re-forensics, glyph-truth)**: font file NEVER changed (one blob ever, byte-identical to landing); "before" = before 2026-07-15, when login showed a wordmark IMAGE — no live CyGrotesk є ever rendered there; native є misreads as с at heading size, carve-out read as glued glyph. Owner ruled native. Shipped (f5fd805).
- **Debt wave, 6 units, all integrated**: trivia (cfg WHY ×10, cohort-seed conflict targets, implementation_plan archived) `29b1766`; native є `f5fd805`; **IP-dimension OTP rate limiting** (otp_ip_requests table, ConnectInfo extraction with honest no-proxy reasoning, ×10 NAT-scaled limits pinned in tests, 80 tests, mutation-check bite evidence) `f27282d`; css-debt (disabled-link contrast 2.07→7.02:1 via opacity pin; **toast column alignment** — one spec-FAIL cycle: the admin override was INERT, var() can't inherit across sibling subtrees; token hoisted to :root, alignment 128px→1-2px measured) `38dadbf`; **capture-debt** (geometric layout gate on every capture INCLUDING section crops after one spec-FAIL cycle; SC-02 failed-SMS badge via test-mode sentinel — my DB-seed suggestion was factually impossible, report.failed is in-memory; terminal-season create-form crop; page.clock honestly closed: pauseAt vs install root-caused, leaving-frame capture structurally impossible — compositor animation + paintSettle; the new gate caught a REAL 33px mobile overflow on run one, fixed) `db24ec0`; debt-flake **NO-OP** (2 clean runs + git archaeology: toBeEnabled hardening tried & reverted 4× in 2026-06; bare-click is the settled state).
- **Infra crisis handled solo**: 5 concurrent builds hit ENOSPC (58Mi free) → freed 24.2GiB (main debug target + stale baseline); the near-zero-disk window corrupted Docker's overlay2/containerd metadata → container lied "Up", TCP refused → hard daemon restart (soft quit hung), Postgres verified intact, DB_BACK broadcast. Two worktree-assignment collisions (fix-glyph landed in ratelimit's worktree — patch-extract/restore/re-home; impl-v3 detected the same trap ITSELF and self-made a worktree).
- **V3 desktop composition (opus designer + opus implementer)**: one-measure-per-surface (auth 384px, home 512px column, centered composition — spanning a centered column IS centered), postcard aspect-ratio 3/2 floor with content-yield, invariantly-centered meta row. Measured: painted-ink center 640.0 on EVERY home state (was −94px), OTP 352px on-axis (was 144px at −136), zero sibling width discrepancy (was 230px), postcard 1.500. Two empirical CSS defects found: min-height:fit-content DEFEATS an aspect-ratio floor (auto already floors at content); an unopened comment terminator silently folded prose into a selector killing a rule while ALL gates stayed green — caught only by measuring. Spec PASS (owner-verbatim bar) + quality YES → `9f4d128`.
- **Final gates at 9f4d128**: full E2E 118/2/0, visual 44/44, pristine 227-shot set, walk.html regenerated (35 states, 227/227 verified).

### Decisions
| Decision | Context | Rationale |
|----------|---------|-----------|
| Native є ships, carve-out deleted | Owner ruling after adversarial forensics | acceptance authority; forensics gave the honest trade (wrong-word misread vs weight seam) and owner chose |
| Debt = fix EVERYTHING now, incl. pre-session items | Owner: "RIGHT NOW" | IP rate-limiting, geometric gate, both capture gaps, css pair, trivia — all shipped; only plugin-side oath hook (outside repo) and є-commission (external, money) remain |
| V9 3.4px residual accepted | token (32px) vs predicted 58.8px | ad-hoc 35.4px value forbidden by protocol; prediction used wrong leading arithmetic |
| debt-flake no-op accepted | 4× reverted prior experiments + no repro | unfalsified hardening is noise |
| V2 governs blocks, not buttons in a centred row | literal read unsatisfiable | row is the composition unit (V4 at delta 0.0) |
| Escalated debt-capture prematurely; work was justified | 2 silent probes + growing src/ footprint | its mechanism required the files; sentinel scoped correctly after self-caught OTP breakage — verify footprint-vs-progress before threats |

### Failures
| Failure | Root cause | Correction |
|---------|-----------|------------|
| ENOSPC → Docker containerd corruption | 5 concurrent release builds + 22G stale main target | freed 24.2G; hard daemon restart; lesson: budget disk before parallel build waves |
| Toast admin override inert (spec-FAIL) | var() defined in a sibling subtree scope | token hoisted to :root; reviewer's Playwright repro = the catch; computed-style probes now part of review method |
| Geometric gate skipped section crops (spec-FAIL) | second .screenshot() call site | wired both; docstring honesty restored |
| fix-glyph worked in ratelimit's worktree | platform put it in the session's default CWD | patch-extract/restore/re-home; impl-v3 later self-avoided the same trap |
| My SC-02 seed suggestion impossible | report.failed is in-memory, no row exists | implementer verified-then-designed the sentinel wrapper instead; briefs should suggest, not prescribe, mechanisms |
| Tailwind build broken by an apostrophe in a CSS comment | v4.1.10 treats ' in block comments as string open | prose-safe comments; noted in components.css |

### Working State
- main @ `9f4d128`, **60 commits ahead of origin, UNPUSHED — owner pushes**. Clean tree except reference docs (final sweep pending in this checkpoint). Worktrees: only the stale locked otp-ip-ratelimit platform worktree (branch pre-rebase copy; integrated content lives on main — safe to remove when platform unlocks).
- Suite: 46 capture tests / 120 total E2E (118/2/0 full); geometric gate live on all captures; 227-shot pristine set + walk.html @ 9f4d128.
- Owner's morning queue: re-walk (auth + home V3 render + two new admin states), push call, remaining unwalked sections (admin detail, onboarding, global passes).
- Deferred list after sweep: oath hook (plugin-side), є glyph commission (optional upgrade), landing-repo raw є (other repo) — everything else fixed tonight.
