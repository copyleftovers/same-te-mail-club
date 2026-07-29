# Design System — Саме Те Mail Club

Binding specification for all visual implementation. Derived from brand guidelines, landing page analysis, CSS pattern research, and font/logo system investigation.

This document defines **what** the visual system is. For **how** to implement it, see `guidance/frontend-protocol.md`.

---

## Palette

Six brand tokens. All values in oklch for perceptual uniformity; hex provided for reference only.

### Raw Tokens

| Token | oklch | Hex | Origin |
|-------|-------|-----|--------|
| `--color-brand-orange` | `oklch(0.59 0.22 31)` | `#E22A12` | Brand orange, **contrast-corrected** from landing page `#FB4417` (fails WCAG AA on white at 3.53:1). INS-03 (2026-07-29): the prior corrected value (L=0.63, same chroma/hue) computed 3.88:1 white-on-fill — FAIL — because its reference hex never round-tripped to that oklch coordinate. Re-corrected to L=0.59, hex is an exact round-trip: computed 4.58:1. |
| `--color-brand-pink` | `oklch(0.88 0.04 15)` | `#EED3D0` | Warm accent for dark surfaces |
| `--color-brand-gray` | `oklch(0.45 0.01 250)` | `#51565B` | Body text on light surfaces; also the default `--color-border`. (Renders darker than the `#565656` approximation — relative luminance 0.091 — so white-on-gray badge text is 7.43:1, passing AA.) |
| `--color-brand-blue` | `oklch(0.78 0.11 240)` | `#71C1F7` | Tags, focus rings, secondary accent on dark. INS-03: hex corrected to an exact round-trip (was `#8DC1FF`, off by ΔL 0.018/ΔH 13°). |
| `--color-brand-black` | `oklch(0.15 0.00 0)` | `#161616` | Dark surfaces, heavy text |
| `--color-brand-cream` | `oklch(0.98 0.01 90)` | `#FAF9F6` | Page background, light surfaces |

**Contrast-correction rationale:** The original brand orange (`#FB4417`) fails WCAG AA when used as a background with white text (3.53:1 at 17.6px bold — needs 4.5:1). The corrected value darkens ~15% to pass AA at all text sizes. The brand guidelines PDF defines orange as a primary color but does not specify a contrast commitment — the visual identity is preserved; the luminance shifts slightly.

### Semantic Aliases

These are CSS custom properties on `:root`, not `@theme` tokens. They do not generate Tailwind utility classes. They are consumed via `var()` in component CSS or `bg-(--color-surface)` in Tailwind arbitrary-value syntax.

```
--color-surface           → --color-brand-cream
--color-surface-raised    → white
--color-text              → --color-brand-black
--color-text-muted        → --color-brand-gray
--color-accent            → --color-brand-orange
--color-focus             → oklch(0.58 0.15 250)
--color-error             → var(--color-badge-error)
--color-success           → oklch(0.58 0.16 160)
--color-border            → --color-brand-gray
```

`--color-border` is the semantic alias for UI-component boundaries (form-input borders, card/table/container borders, postcard perforation edge). It exists so borders can reassign in dark mode to meet WCAG 2.1 §1.4.11 (≥3:1 non-text) — `--color-brand-gray` alone is a raw token and would not reassign. All border consumers route through `--color-border`; the alpha-tinted decorative variants use `oklch(from var(--color-border) l c h / α)`.

`--color-focus` is tuned darker than `--color-brand-blue` for the same WCAG 2.1 §1.4.11 reason: brand-blue alone is 1.86:1 on cream / 1.97:1 on white — below the 3:1 non-text minimum for a focus outline. `oklch(0.58 0.15 250)` is 4.04:1 on cream / 4.28:1 on white. Dark mode reassigns it back to `--color-brand-blue` (already 9.97:1 on black) — see Dark Mode below.

### Dark Mode

`prefers-color-scheme: dark` only. No manual toggle. Semantic aliases are reassigned:

```
--color-surface       → --color-brand-black
--color-surface-raised→ oklch(0.22 0.01 250)
--color-text          → --color-brand-cream
--color-text-muted    → oklch(0.65 0.01 250)
--color-border        → oklch(0.58 0.01 250)
--color-error         → oklch(0.68 0.22 25)
--color-success       → oklch(0.72 0.16 160)
--color-focus         → --color-brand-blue
```

Plus two dark-only helper tokens (defined only inside the dark `:root`, no light-mode counterpart):

```
--color-panel-dark    → oklch(0.27 0.01 250)   /* solid fill for .alert / .sms-report-result */
--color-step-idle     → oklch(0.27 0.01 250)   /* solid stepper idle marker + connector */
```

Raw tokens do not change. Semantic tokens do.

**Why these values (computed WCAG, not eyeballed):**

- **`--color-surface-raised` 0.18 → 0.22.** The prior +0.03 OKLCH-L step above the base (0.15) was perceptually invisible — cards, toasts, and input backgrounds collapsed into the page. 0.22 is a +0.07 L step (2.3× larger). WCAG *contrast ratio* is the wrong metric for two near-black surfaces (both compute to ~1.1:1); OKLCH L is perceptually uniform, so the L delta is the correct measure of elevation.
- **`--color-border` 0.58.** `--color-brand-gray` (0.45) on the raised surface is only 2.33:1 — below the 3:1 non-text minimum. 0.58 is 4.04:1 on raised(0.22) and 4.60:1 on base(0.15).
- **`--color-error` 0.68 / `--color-success` 0.72.** The light values (0.55 / 0.58) as text on the dark alert/report panel are ~2.8:1 / ~3.9:1 — below AA. Lifted, error text on the solid panel is 4.59:1 and success text is 6.51:1.
- **Solid panels, not alpha washes.** `.alert` uses a 0.05-alpha colour wash in light mode (0.1-alpha computed 4.26:1 for error text — below AA; 0.05 lightens the background to 4.72:1, RV5-04); `.sms-report-result` uses a 0.1-alpha wash. Over near-black either tops out at ~1.4:1 vs the page (invisible container). In dark they switch to a solid `--color-panel-dark` fill + a 3px colour-accent left border (error red / success green) so the informational container is a real, visible surface.
- **Stepper idle marker/connector.** A 0.2-alpha gray fill over near-black is ~1.3:1 (invisible). Dark swaps to a solid `--color-step-idle` (0.27, +0.12 L step) so idle/locked steps stay visible and the 5-step sequence structure reads. INS-03 (2026-07-29): at the prior 0.30, the idle digit (`--color-text-muted` 0.65 on the fill) was 4.22:1 — FAIL; 0.27 clears 4.66:1.
- **Select arrow.** The data-URI arrow is hardcoded `#565656` (~2.5:1 on the dark input). A dark-mode override swaps it for a cream (`#FAF9F6`) arrow = 16.3:1. (Custom properties can't be interpolated into data URIs — documented exception.)
- **Secondary button border.** `currentcolor` (cream) on black reads as a ghosted label; dark pins the border to `--color-border` (4.04:1) so it reads as a control.

**Gray-badge note:** white-on-`--color-brand-gray` badge text is **7.43:1** (brand-gray = sRGB #51565B, relative luminance 0.091 — not the mid-#565656 hex suggests). It passes AA at 12px in both modes and is left unchanged; dark text on it would be 2.65:1 (a real fail).

---

## Typography

### Font Files

Three woff2 files, copied from `same-te-landing/fonts/` into `public/fonts/`:

| File | Family | Weight | Role |
|------|--------|--------|------|
| `CyGroteskGrandDark.woff2` | CyGrotesk | 900 | Display headings |
| `Mont-Regular.woff2` | Mont | 400 | Body text, form inputs |
| `Mont-SemiBold.woff2` | Mont | 600 | Labels, buttons, emphasis |

All served as woff2-only with `font-display: swap`.

CyGrotesk's foundry asset renders Cyrillic U+0454 ('є') as a defective glyph (indistinguishable from 'с'). Owner ruling: ship the native glyph as-is — no unicode-range fallback carve-out. A corrected-glyph commission is the only accepted upgrade path.

### Font Stacks

```
--font-display: 'CyGrotesk', 'Arial Black', sans-serif
--font-body:    'Mont', 'Inter', system-ui, sans-serif
```

### Hierarchy

| Level | Font | Weight | Size | Line-height | Letter-spacing | Use |
|-------|------|--------|------|-------------|----------------|-----|
| Page title | CyGrotesk | 900 | `clamp(1.8rem, 5vw, 2.8rem)` | 1.15 | -0.02em | Page-level headings (`<h1>`) |
| Section heading | CyGrotesk | 900 | 1.3rem | **1.15** | -0.02em | Section titles, step headings. Landing page used `line-height: 1` which clips Cyrillic ascenders (confirmed: 2px overflow on all step headings). Use 1.15. |
| Overline label | Mont | 600 | 0.8rem | 1.4 | 0.1em | Uppercase labels above sections (`.overline-label`) |
| Info label | Mont | 600 | text-xs (0.75rem) | 1.4 | 0.04em | Data-pair labels inside `.info-list` (`.info-label`) — a distinct, smaller/tighter-tracked pairing than Overline label; the two are NOT the same token (Overline sits above a section heading, Info label sits above a data value) — do not merge |
| Body | Mont | 400 | 1.05rem (16.8px) | 1.75 | normal | Paragraph text, descriptions |
| Body emphasis | Mont | 600 | 1.05rem | 1.75 | normal | Highlighted sentences, punchlines. **`.deadline` is a consumer** (weight 600 + `font-variant-numeric: tabular-nums`, nothing else): a callout inside a run of prose is a type level, not a container. |
| UI label | Mont | 600 | text-sm (0.875rem) | 1.4 | normal | Form labels, button text, badges |
| Body secondary | Mont | 400 | text-sm (0.875rem) | 1.5 | normal | Step descriptions, captions |
| Small | Mont | 400 | text-xs (0.75rem) | 1.5 | normal | Footer text, metadata |

### OTP/Phone Input

```css
font-variant-numeric: tabular-nums;
letter-spacing: 0.1em;
```

### Deadline callout

`.deadline` carries **weight 600 + `tabular-nums`, and nothing else** — it is the Body-emphasis level applied to a sentence, not a container. It formerly set a 3px `border-left` + 12px `padding-left`, which pushed its text 15px off the content spine while every neighbouring paragraph sat on it, and placed the content column's only vertical rule inside a run of prose. That is the blockquote/aside idiom ("set apart from the flow") applied to a sentence the reader reads *in* sequence, immediately before the CTA it constrains; on the centred `.empty-state` states it was strictly incoherent — an asymmetric left-edge mark on centred text — and in dark mode it grew *more* prominent, since `--color-border` lifts there.

General rule: **no element in a prose column introduces a vertical rule or an indent that its neighbours do not share.** Emphasis the reader must read in sequence is carried by weight and numeral style at the spine. `tabular-nums` stays because it is function, not decoration — it aligns the date's digits.

---

## Logo

### Files to Include

Copy from `same-te-landing/Logo/SVG/` and root:

| Use | File | Source |
|-----|------|--------|
| Favicon | `favicon.svg` | Mark/orange, tight crop |
| Nav header (light bg) | `same_te_mark_orange.svg` | Mark/orange, tight crop |
| Nav header (dark bg) | `same_te_mark_white.svg` | Mark/white, tight crop |
| Auth page hero | `same_te_mark_orange.svg` / `same_te_mark_white.svg` | Mark/orange, mark/white (dark-mode swap; compound `logo.svg`'s embedded wordmark is illegible at hero size) |
| Footer (dark bg) | `logo-white.svg` | Main/white, tight crop |

**A logo asset's box is its ink.** `same_te_mark_orange.svg` and `same_te_mark_white.svg` are cropped to their ink bounds — `viewBox="605 171 709 738"`, the window `favicon.svg` already ships on the byte-identical `<path d>` — so the `<img>` box **is** the glyph. They previously declared `viewBox="0 0 1920 1080"`, a 16:9 presentation canvas around a near-square mark: height-constraining to 2.5rem painted 25×26px of ink inside a 71×40px box with 23px of transparent padding on the left, so the header aligned the box while the eye aligned the ink, 22px right of the content spine. CSS cannot see an asset's internal padding, so no per-consumer compensation can fix that without braiding every consumer to the asset's interior.

Corollary: **a size token that names a mark's height is the painted height.** `--size-logo-height-header` (1.75rem) and `--size-auth-logo` (3.75rem) are painted glyph heights; both were re-derived by `new = old × 738/1080` when the crop landed, which preserved every rendered size exactly. Re-apply that conversion if either is ever re-tuned.

### Logo Rules (from brand guidelines)

- Clear space: one "C" height on all sides, measured to neighbouring **content**. The header mark's left neighbour is the viewport edge, so its left clear space is the page inset (16px) — the same inset every element on every page respects. **The mark gets no private gutter.** The former grant was 39px left / 21px top / 23px bottom: accidental and anisotropic, an artifact of the 16:9 canvas rather than a decision, and it privileged the mark with 39px while the adjacent `<h1>` got 16px.
- Never rotate, stroke, stretch, or use secondary + emblem simultaneously
- On light: orange or black. On dark: white or pink.

---

## Shape Language

Three principles govern every radius decision. They exist because radius was previously attached to component identity (`.btn` ⇒ pill, always), which made the shape blind to what the element had become at a given call site.

1. **Radius follows layout role, not component identity.** Pill radius is reserved for auto-width tokens — compact buttons and badges — where the cap is a meaningful share of the silhouette. Any element that spans its container joins the block family at `--radius-md`, matching the inputs and cards it stacks with.
2. **Affordance is carried by fill; radius is carried by layout role.** "This is the action" is already said by a solid `--color-accent` fill against a bordered white field. Fill has no geometric cost. Radius does — a rounded left edge withdraws from the alignment spine by `r(1−π/4)` on average, so a pill spends optical margin to repeat information the fill already carries.
3. **Width and shape are one decision, declared in one place.** They were previously split across two mechanisms in two files — `border-radius` in CSS, `w-full` as a call-site utility — so the shape never learned the element had stopped being a token. Both now live in `.btn[data-width="block"]`.

The pill is not deprecated: it is measurably correct where it belongs. Admin screens carry ten compact pills beside 966px rect inputs and read as intentional, because no pill there shares a width with a rect it stacks against.

---

## Components

### Buttons

Four variants via `data-variant` attribute (the `link` variant already existed in CSS; it is tabulated here for the first time). Two sizes via `data-size`. One width via `data-width`.

| Variant | Background | Text | Border | Use |
|---------|-----------|------|--------|-----|
| primary (default) | `--color-accent` | white | none | Main CTA, form submit |
| link | transparent | `--color-text-muted` | none | Quiet back/resend actions. `padding-inline: 0` — with no fill and no border the inherited inline padding held nothing off an edge and only pushed the ink 21px inside the container's left edge, breaking the auth spine. The 44px touch box comes from `min-height`, so zeroing inline padding costs no touch height and leaves the 15px *vertical* ink inset (which `.btn-group[data-direction="column"]`'s `gap: 0` relies on) intact. |
| secondary | transparent | `--color-text` | `currentcolor` | Cancel, secondary action |
| destructive | `--color-badge-error` | white | none | Dangerous, irreversible confirmation (e.g. cancel season). Routine per-row actions (revoke, deactivate) use `secondary`, not this — FU-20. |

| Size | Padding | Font size |
|------|---------|-----------|
| default | `0.625rem 1.25rem` | text-sm |
| sm | `0.375rem 0.75rem` | text-xs |
| lg | `0.75rem 1.75rem` | text-base |

| Width | Effect | Use |
|-------|--------|-----|
| auto (default) | intrinsic width, `--radius-pill` | Every compact button — all admin actions, SMS triggers, per-row actions, back-links |
| `data-width="block"` | `width: 100%` + `max-width: var(--size-action-max)` + `--radius-md` | The 7 full-width primary CTAs: `login.rs` send-otp / verify-otp / submit-invite-code / create-account, `onboarding.rs` save-onboarding, `home.rs` enroll / confirm-ready |

A block button spans its container **up to the action envelope** (`--size-action-max`, 26rem). Participant home puts prose and controls in one 65ch reading column, so an uncapped block button inherited the reading measure and painted 646px there — and 460px on a one-sentence state, since the column was fit-content. The five auth/onboarding CTAs are unchanged by the cap: 26rem **is** the auth card's inner width (`--size-content-max` 28rem less its 2 × `spacing*4` padding).

Shape follows **layout role**, not component identity (see §Shape Language). Auto-width buttons keep the pill; a button that spans its container joins the block family at `--radius-md`, matching the `.field-input` and `.postcard` it stacks against. Rationale in one line: a pill's meaning lives in the cap's share of the silhouette (`r/w`), which survives at the `r/w ≈ 0.13–0.15` of a compact button but is dead at the `≤ 0.064` of a full-width one — while the alignment cost `r(1−π/4)` is width-independent, so a full-width pill pays the maximum optical inset (4.72px vs 0.60px for `--radius-md`, a 4.12px perceived-margin error against a 16px spine) for a distinction that is no longer legible. Width and radius are therefore one declaration, in CSS; never a call-site `w-full` utility, which leaves the shape unaware the element stopped being a token.

States:
- **Disabled / hydration gate**: `opacity: 0.45; cursor: not-allowed; pointer-events: none`
- **Loading**: `cursor: wait; pointer-events: none` (no opacity dilution — INS-03: 0.75 opacity on white-on-accent computed 2.93–4.35:1, FAIL, across variant/mode combos; solid fill is the only computed-safe option)
- **Hover** (pointer devices only): `filter: brightness(0.9)`
- **Focus-visible**: `outline: 2px solid var(--_ring); outline-offset: 2px`

### Form Fields

Structure: `.field` > `.field-label` + `.field-input` + `.field-error`

`.field-row` — two fields on one row at ≥640px, stacked below it. The container is the **single owner of both boundaries**: its `gap` spaces the fields on whichever axis they currently run, and `.field + .field`'s stacking margin is nulled inside it. Members declare `flex: 1 1 0`, not a `w-1/2` call-site utility. Capped to `--size-action-max` so the pair measures with every other control.

Its one consumer is home's fresh-address enrollment pair, a **defensive branch that no navigation can reach** (`AuthGuard` gates `/` on `users.onboarded`, and `complete_onboarding` always writes the delivery address before setting that flag). It is therefore absent from the capture suite by design — see the removal note in `visual-audit.spec.ts`. Keep the class correct on inspection; do not expect a screenshot to verify it.

- Label: Mont 600, text-sm, `--color-text`
- Input: Mont 400, text-base, 1.5px border `--color-brand-gray`, `border-radius: --radius-md` (0.5rem), padding `0.625rem 0.75rem`
- Error: Mont 400, text-sm, `--color-error`, `aria-live="assertive"`
- Focus: border shifts to `--color-focus`, 3px glow ring at 15% opacity
- Error state: border shifts to `--color-error`, glow ring matches
- Disabled: `opacity: 0.5; cursor: not-allowed`

**An empty `.field-error` contributes no vertical gap.** The `<p class="field-error">` renders unconditionally at all 13 call sites — it must exist *before* content arrives so `aria-live` has a region to announce into, and so it can be the stable `aria-describedby` target. But `.field` is a flex column with a `spacing*1.5` gap, and an empty flex item still consumes its gap slot, so every field in the app was 6px taller than its content and the field→primary gap painted 38px — off the 12/20/32 scale by construction. `.field-error:empty { display: none }` removes the phantom slot without touching the element: `id`, `aria-live`, `aria-describedby` target and test id all still render, and the rule stops matching the instant content arrives, so it cannot suppress an announcement.

Consequence, deliberately left alone: after this fix the no-error `input → primary` gap is 32px while the *error-state* `error ink → primary` gap correctly stays ~37px (32px of margin plus the error paragraph's real descender box). Those two boundaries legitimately differ by ~5px. Do not chase them into equality — the previous numeric coincidence was the bug, not the alignment.

### Badges

Pill shape. Variants via `data-status`. One coherent semantic colour system, mapped by meaning-family:

| Family | Colour | Statuses |
|--------|--------|----------|
| success / positive | green | `active`, `confirmed` |
| info / awaiting-response | blue (muted) | `ready` |
| attention / open | amber | `unused`, `pending` |
| terminal / historical | gray | `inactive`, `used`, `revoked` |
| failure | red | `error` |

| Status | Background | Text | AA (both modes) | Meaning |
|--------|-----------|------|-----------------|---------|
| active | `--color-badge-success` | white | 5.25:1 | Live participant |
| confirmed | `--color-badge-success` | white | 5.25:1 | Season-complete milestone (a positive outcome → green, not terminal-gray) |
| ready | `--color-badge-info` | `--color-brand-black` | 7.46:1 | Participant confirmed ready (info); also the passive system-driven wait badge during assignment generation |
| unused | `--color-badge-amber` | `--color-brand-black` | 11.15:1 | Open (actionable) invite code |
| pending | `--color-badge-amber` | `--color-brand-black` | 11.15:1 | Pending action |
| inactive | `--color-brand-gray` | white | 7.43:1 | Deactivated participant / cancelled-season terminal badge |
| used | `--color-brand-gray` | white | 7.43:1 | Redeemed invite code (terminal) |
| revoked | `--color-brand-gray` | white | 7.43:1 | Revoked invite code (terminal — NOT an error) |
| error | `--color-badge-error` | white | 5.44:1 | Failure |

**Fills are mode-invariant.** Badge fill tokens (`--color-badge-*`) and the raw `--color-brand-*` are defined in `@theme` and do **not** reassign in dark — so each badge keeps its fill in both modes and the text pairing stays AA. This is deliberate: the semantic `--color-error` reassigns lighter in dark (0.68) for text legibility, which as a badge fill would drop white-on-fill to 3.28:1 (fail) — hence the dedicated mode-invariant `--color-badge-error` (0.55). All AA ratios above are computed oklch→sRGB→WCAG.

**Colour choices.** `--color-badge-success` is `oklch(0.50 0.16 160)` — darkened from the old `--color-success` (0.58), which gave only 3.84:1 white (fail). `--color-badge-amber` `oklch(0.82 0.16 85)` breaks the old `unused`/`confirmed` blue collision and is a distinct hue family from both the accent-orange button (hue 31) and error red. `--color-badge-info` `oklch(0.70 0.09 240)` is a muted blue (relative luminance 0.348 vs brand-blue's 0.482) so it does not glow jarringly on the dark surface. Gray renders as sRGB #51565B (relative luminance 0.091 — white-on-gray is 7.43:1, not the ~3.5:1 the mid-#565656 hex suggests).

**M3 — `confirmed` is green, not gray.** The `confirmed` status was previously mapped to `--color-brand-gray` (terminal family). It was reclassified to `--color-badge-success` (green) because season-complete is a positive outcome, not a terminal/historical one. The CSS `.badge[data-status="confirmed"]` reflects this.

**M1 — `ready` is forward-prep again.** The home assigning state formerly rendered a `.badge[data-status="ready"]` wait-chip (R3-06); it was **removed**. A badge states a *record's* status, and that state has no record to label — the participant has nothing to act on and nothing to track, and the heading plus the description already said what was happening, so the chip restated them in a colour reserved for real statuses. Verified at removal: `data-status="ready"` had exactly one emitter app-wide, and no dynamic `data-status` binding can produce it (every dynamic site resolves to `active`, `inactive`, `confirmed`, or `error`), so `ready` now has zero emitters — the same standing as `pending` in M2.

**M2 — `pending` remains forward-prep.** `pending` is a badge status defined in CSS and this spec but not currently emitted by any component as a `.badge` — it stays intentional forward-prep. (Note: the string `"pending"` at `stepper.rs:120` drives `.step-connector[data-status]` — a separate element with its own CSS rule, not `.badge[data-status="pending"]`.) `.admin-section` is the fully-consumed layout class for admin `<section>` wrappers; it appears here only so readers know it is surrounding layout, not a future badge status.

Mont 600, text-xs, uppercase, letter-spacing 0.02em.

### Info Link

Inline informational link (tel/address): `color: var(--color-text)`, `text-decoration: underline`, `text-underline-offset: 2px`. Used for non-CTA links where accent-orange would compete with primary actions.

### Content Container

`width: 100%; max-width: 65ch; margin-inline: auto; padding-inline: var(--spacing-4)`

`width: 100%` is load-bearing, not redundant. As a flex item of `.page-frame` (`flex-direction: column`), `.prose-page`'s cross-axis `margin-inline: auto` disables cross-axis stretch (Flexbox §9.6), so without a definite width the column resolves to **fit-content** and `max-width: 65ch` never binds. The rendered column measured 646 / 532 / 460px across three home states on one class — a container inheriting its width from its longest line. This is FU-01's mechanism (documented for `.auth-card`) applied to its second consumer; a container declares its width, it never inherits one.

**Participant home runs two measures on one spine.** Prose reads at 65ch; controls sit in an action envelope (`--size-action-max`, 26rem) — a CTA is not prose, and a 646px pill is the reading measure wearing a button's clothes. Both start at the same `padding-inline` spine. Content blocks (the postcard) span the reading column; controls do not. Scoped to `.page-frame > .prose-page`, which reaches home and the 404 only.

Admin pages widen the container to `--size-admin-content-max` (64rem) — admin content is forms/cards/tables, not prose, so the 65ch reading cap is the wrong constraint — via `[data-layout="admin"] .prose-page`, and additionally run tighter density (see below). Admin's `.prose-page` is not a `.page-frame` child, so it is already a normal block and both rules above are no-ops there.

### Page Frame

`.page-frame` — viewport-height layout shell for participant pages only. `min-height: calc(100dvh - var(--header-height))`. Short and terminal participant states (NoSeason, Enrolled wait, Confirmed, etc.) center their `.empty-state` via `.page-frame > .prose-page > .empty-state { margin: auto }`. Never wraps admin.

### Auth Card

`.auth-card` — centered card container for all login/onboarding steps. Consumes `.page-frame` for viewport centering. Holds the logo mark, `<h1>`, form, and back-button. `max-width: 28rem`.

**One spine, two zones.** The card is left-aligned by default (`align-items: stretch; text-align: start`), and the 16px spine is its `padding-inline`. Centering is granted to exactly two elements — the hero `<img>` and the `<h1>` — which together form the *identity zone*. That grant is earned, not decorative: the header carries its own left-aligned mark ~200px above, so centering is what differentiates hero from chrome. Everything else (description, label, input, error, primary action, meta actions) is task machinery, and task machinery is scanned down a single edge.

The card previously defaulted to `center` with per-element `text-align: start` claw-backs, which meant anything added without its own claw-back silently inherited centering — that is how one card came to carry three simultaneous justifications. Defaulting to `start` removes the whole class of defect.

Two corollaries:

- **A control's width and its alignment are independent.** A control may be narrower than the card and still start at the spine. The OTP input is the case in point: `--size-otp-field` (9rem) keeps the box visibly short so it signals "six digits expected", while its left edge sits on the spine so its label sits directly above its own left edge. Its `text-align: center` positions the *digits inside the box* — a separate, correct decision.
- **The hero `<img>` needs `align-self: center`, not inherited centering.** It is a replaced element with `width: auto` and a definite height, so under `align-items: stretch` its aspect ratio would be at the mercy of cross-axis stretch behaviour. `align-self: center` both centres it and removes that risk.

**Meta actions are a declared column** (Rule D). The back-link and OTP-resend live in `<div class="btn-group" data-direction="column">`. Left to inline flow they were bare `inline-flex` siblings that line-broke on text width, so a 3px label-length difference between the cooldown label and the resend label decided whether they composed as one row or two — a layout that was a function of copy length, locale and viewport. Content that changes with state is legitimate; layout that changes with content length is not. The countdown stays *text inside the resend button* so nothing mounts or unmounts.

### Postcard

`.postcard` — **the one address-card treatment**, with three consumers, all participant-home: the enrollment saved-address card, the delivery recipient card, and the receipt-confirmed recipient card. (It replaces `.card`, which is **deleted** — it had zero other consumers.)

**The postcard carries an affixed stamp, not a slot for one.** A perforated, filled stamp sits in the top-right corner and the address block (`.info-list` > `.info-item` > `.info-label` + `.info-value`, then optionally `.postcard-note`) **flows around it**, so the stamp shares its row with content. Raised surface, 1px border, `--radius-md`, `--density-space-md` padding. `.postcard > * + * { margin-top }` is the **single owner** of every internal boundary, and `.postcard h3, .postcard p { margin-bottom: 0 }` removes the `.prose-page` margins that would otherwise be a second owner.

- **It spans its container; no `max-width`.** The former `--size-content-max` (448px) cap sat in a 646px column beneath a 646px button — the least informative block on the page was the widest, which reads as a layout error rather than a choice.
- **The address block is stacked at every width.** An address is a block, not a two-column table. The ≥640px `.info-list` grid is overridden **inside `.postcard` only** (every other consumer keeps it): that grid exists to share one label column across *multiple* rows, and its benefit is undefined at n = 1 — on the enrollment card it spent 190px of a 407px interior on an uppercase label, wrapped a 40-character address into 217px, and left ~56px of dead space beside the one-line label.
- **The stamp is a right float, and `.postcard` is `display: flow-root`.** A float is the only primitive that corners a box *and* flows text beside it, so overlap is impossible by CSS guarantee — a float shortens the following content's line boxes rather than being painted over — with no reserved band, no viewport conditional, and no absolute positioning. `flow-root` contains the float; **never `overflow: hidden`**, which would clip the 2px-offset focus ring on the `.info-link` tel anchor inside the card. Flex is forbidden here: floats do not apply to flex items, and the earlier flex column forced the stamp into a row of its own — 81px of band whose left ~590px was empty, dead space relocated rather than removed.
- **The stamp's fill must reassign with the mode; this is arithmetic, not taste.** `--color-text-muted` (0.45 light / 0.65 dark) is the only existing token visible on both card surfaces: **7.43:1** on the light card, **5.36:1** on the dark one. Every mode-invariant candidate fails one surface — brand-pink 1.46:1 light, brand-blue 1.97:1 light, brand-gray 2.33:1 dark — and a 1px hairline edge measured 2.34:1 light / 1.99:1 dark, where in dark its dominant interior pixel was *identical* to the card. A decorative cue carrying the whole recognition burden cannot also claim exemption from being seen. Chroma 0.01 against the accent's 0.22 keeps a neutral from competing with the CTA.
- **Perforation with no mask and no asset.** `border: 3px dashed var(--color-surface-raised)` over the fill: `background-clip` defaults to `border-box`, so the fill paints under the border area, the dash gaps reveal it, and the dashes paint the card's own colour on top — the edge alternates fill/surface, giving teeth. Both colours reassign together, so the effect is mode-correct for free.
- **Non-goal: proportion.** A real postcard back is ~1.41:1, which at this width would demand ~230px of dead space — the exact defect being removed. Do not add `aspect-ratio` or a fixed height to the card. Do not add a postmark, a rotation, or an interior panel to the stamp: at 56px they add mud, not signal.

### Button Group

`.btn-group` — flex container for adjacent buttons; default is a wrapping row with a `--density-space-sm` gap. `.btn-group .btn + .btn` nulls the flow-fallback `margin-top` so the flex `gap` is the sole spacing.

`data-direction` and `data-fit` are two orthogonal axes on this one primitive; a group may set either, both, or neither (the three admin groups set neither and are untouched by both).

`.btn-group[data-direction="column"]` — one action per line, `align-items: start`, and **`gap: 0`**. The zero gap is deliberate, not an omission: each `.btn[data-variant="link"]` pads 14px of ink out to a 44px touch box, so stacked members already separate their ink by 15 + 15 = 30px, landing on the 32px zone step for free. A declared gap would double-count padding that is already visible. This is the general rule from §Density: a group whose members already pad their ink by ≥ the intended gap declares `gap: 0`.

`.btn-group[data-fit="equal"]` — members share the row equally (`flex: 1 1 0`). **An action row that answers one question is one control:** home's receipt pair painted 165px + 156px with its right edge 199px short of the textarea above it, so a binary question was answered by two differently-sized controls landing nowhere. Combined with the action envelope the row's right edge now lands with the form's other controls. One consumer today (home's "Так / Ні" receipt pair). The inherited `flex-wrap` is the overflow escape: if a locale's labels ever exceed the row, each member wraps to a full row of its own.

### Admin Section

`.admin-section` — raised-surface card class for admin `<section>` wrappers. Applies `--color-surface-raised` background, `--radius-lg` border-radius, padding via `--density-space-md`. Four peer `.admin-section` cards sit side by side inside the admin layout; no nesting. References `--density-space-*` tokens which compact automatically under `[data-layout="admin"]`.

---

## Density

Participant and admin screens share the same tokens. Density differs via `[data-layout="admin"]` on the layout root.

| Token | Participant | Admin |
|-------|-----------|-------|
| `--density-space-sm` | spacing-3 (0.75rem) | spacing-1.5 (0.375rem) |
| `--density-space-md` | spacing-5 (1.25rem) | spacing-3 (0.75rem) |
| `--density-space-lg` | spacing-8 (2rem) | spacing-5 (1.25rem) |

Admin typography: text-xs and text-sm are primary. Participant typography: text-base and text-lg are primary.

### One owner per boundary

Spacing bugs in this codebase have not been wrong *values* — the tokens were correct and consistently applied to **box** edges. Two things broke the rhythm anyway:

- **Multiple owners.** The same boundary was written by up to three mechanisms at once: a parent `gap`, an adjacent-sibling `margin-top` in CSS, and an inline `mt-(--density-space-*)` utility at the call site. Flexbox adds `gap` *between margin boxes*, so they sum. Onboarding's inter-field boundary had two owners and painted 51px where every comparable boundary on the same card painted 24px.
- **Ink-inset blindness.** Perceived rhythm runs between **ink**, and every element type pads its ink differently inside its box: a filled `.btn` has zero inset, a `.btn[data-variant="link"]` wraps 14px of ink in a 44px touch box (15px per side), a `.field-label` ~3–4px. Identical tokens therefore painted gaps from 12px to 42px.

Rules: every vertical boundary has exactly **one** owner; no auth element carries an inline vertical-margin utility; and a group whose members already pad their ink by ≥ the intended gap declares `gap: 0` rather than double-counting visible padding.

Auth-card boundary → owner → painted gap (light-mobile; desktop within 1px). Only `--density-space-sm/md/lg` = 12/20/32px are used — no parallel `--auth-gap-*` family:

| Boundary | Owner | Token | Painted |
|---|---|---|---|
| hero → h1 | `.auth-card img { margin-bottom }` | lg | **49px** — documented exception: 32px token + 15px of the mark's own mandated clear space (§Logo) + ~2px leading. Trimming to 32px would need an off-scale margin and would eat the logo's clear space. |
| h1 → label | `.auth-card h1 { margin-bottom }` | md | 24px |
| h1 → p → label | `.auth-card h1 + p { margin-bottom }` | md | 31–33px |
| label → input | `.field { gap }` | `spacing*1.5` | 12px |
| input → error | `.field { gap }` | `spacing*1.5` | 7–9px |
| input → primary (no error) | `.auth-card .field + button` | lg | 32px |
| error ink → primary | `.auth-card .field + button` | lg | ~37px — 32px + the error paragraph's real descender box. Correctly ≠ the 32px above. |
| field → field | `.field + .field` | md | 24px |
| primary → first meta action | `.auth-card .btn-group { margin-top }` | md | 35px — 20px + the link button's 15px ink inset |
| meta → meta | `.btn-group[data-direction="column"]` | `gap: 0` | 30px — entirely the two 15px ink insets |

Participant-home boundary → owner → painted gap (measured light-desktop; mobile within 1px unless noted). Home's content-to-action boundary is **`md`**, deliberately ≠ the auth card's `lg` above: the auth card is a single-task envelope, home is a page of prose that ends in one action.

| Boundary | Owner | Token | Painted |
|---|---|---|---|
| p → p | `.prose-page p { margin-bottom }` | sm | 12px declared; 16–27px painted — varies with whether the preceding line ends on a descender. Single owner; the spread is ink, not spacing. |
| `p.deadline` → postcard / → form | same | sm | 18px |
| stamp → address block | `.postcard { gap }` | md | 21px |
| `.info-label` → `.info-value` | `.info-item { gap }` | `spacing*0.5` | 11–12px |
| `.info-item` → `.info-item` | `.info-list { gap }` | sm | 19px |
| h3 → address block | `.postcard { gap }` | md | 23px |
| field → field (stacked) | `.field-row { gap }` | md | matches the auth card's `field → field` (24px), same `md` token — which is the point of nulling `.field + .field` there. Not independently verifiable in pixels: the arm is unreachable, so the capture suite does not reproduce it. |
| postcard → CTA · field-row → CTA | `.page-frame > .prose-page form > .btn:not(:first-child)` | md | 20px |
| textarea → button pair | `.page-frame > .prose-page form > .btn-group:not(:first-child)` | md | 20px |
| button ↔ button (in pair) | `.btn-group { gap }` | sm | 12px |
| postcard → receipt `<section>` | `.prose-page > :where(…) + :where(…)` | lg | 33px |

Two traps this map encodes:

- **Never add a vertical margin to a direct child of `.prose-page`.** Inside `.page-frame` that element is a flex container, so margins between its children **do not collapse** — a new `margin-top` would *sum* with the preceding element's `margin-bottom` and silently promote a 12px within-section boundary to 32px. The content-to-action rules above are scoped inside `form >` for exactly this reason: `<form>` is a normal block container, where margins collapse and no child carries a `margin-bottom`.
- **Sibling adjacency is not a boundary owner in a row.** `.field + .field` is the *stacking* owner; inside `.field-row` it both shifted the side-by-side field 20px down and summed with the container's gap when stacked (45px painted vs the canonical 24px). A row's `gap` owns both axes; the sibling margin is nulled there.

---

## Grain Overlay

SVG `feTurbulence` noise, 283 bytes inline. Applied as `body::after` with `position: fixed; pointer-events: none`.

**Changes from landing page:**
- `z-index: 1` (not 100 — app needs stacking room for modals, toasts, dropdowns)
- `opacity: 0.04`, no `mix-blend-mode` — normal/default compositing (FU-08: `overlay` measured stdev 0 / invisible at the OKLCH lightness extremes of both cream L=0.98 and black L=0.15; normal blend composites the noise at constant alpha regardless of backdrop, so the grain renders on every surface)
- `@media (prefers-reduced-motion: reduce)`: hide entirely

---

## Focus

Global default in `@layer base`:

```css
:focus { outline: none; }
:focus-visible {
  outline: 2px solid var(--color-focus);
  outline-offset: 2px;
}
```

Components may override ring color (e.g., destructive button uses `--color-badge-error` for ring — the mode-invariant fill token, not the reassigning `--color-error`, so white-on-fill stays AA in dark).

---

## Spacing Scale

Use Tailwind's default 4px-based scale. Do not define a custom scale unless a specific value is missing. The landing page's 14 ad-hoc spacing values are not carried forward — they were appropriate for a single-file landing page but would produce visual drift at app scale.

Named semantic spacing tokens (`--density-space-*`) use points on the Tailwind scale, not custom values.

---

## Radius Scale

| Token | Value | Use |
|-------|-------|-----|
| `--radius-sm` | 0.25rem | Small elements, tags |
| `--radius-md` | 0.5rem | Form inputs, cards, block buttons (`data-width="block"`) |
| `--radius-lg` | 0.75rem | Larger cards, panels |
| `--radius-pill` | `calc(infinity * 1px)` | Auto-width buttons, badges — compact tokens only. Block buttons use `--radius-md`; see §Buttons and §Shape Language. |

---

## Accessibility Commitments

- All text meets WCAG 2.1 AA contrast (4.5:1 normal, 3:1 large text ≥18.67px bold)
- The contrast-corrected orange (`--color-brand-orange`) passes AA on white and cream
- Every interactive element has `:focus-visible` ring
- `:disabled` and `[aria-disabled="true"]` styled equivalently
- `prefers-reduced-motion: reduce` disables animations
- Steps/sequences use `<ol>` not `<div>`
- Form fields use `aria-describedby` for error messages, `aria-invalid` for error state, `aria-live="assertive"` on error containers

---

## What Is NOT In This System

- No animation library. Transitions are `120ms ease` on interactive elements only.
- No dark mode toggle. System preference only.
- No icon system beyond the logo mark. If icons are needed later, add them then.
- No responsive breakpoints beyond Tailwind defaults. The app is single-column at all sizes currently.
- No print styles. The app is not printed.
