# Design System — Саме Те Mail Club

Binding specification for all visual implementation. Derived from brand guidelines, landing page analysis, CSS pattern research, and font/logo system investigation.

This document defines **what** the visual system is. For **how** to implement it, see `guidance/frontend-protocol.md`.

---

## Palette

Six brand tokens. All values in oklch for perceptual uniformity; hex provided for reference only.

### Raw Tokens

| Token | oklch | Hex | Origin |
|-------|-------|-----|--------|
| `--color-brand-orange` | `oklch(0.59 0.22 31)` | `#E22A12` | Brand orange, **contrast-corrected** from landing page `#FB4417` (fails WCAG AA on white at 3.53:1). INS-03 (2026-07-29): the prior corrected value (`oklch(0.63 0.22 31)`) computed 3.88:1 white-on-fill — FAIL — because its reference hex (`#D93A12`) never round-tripped to that oklch coordinate. Re-corrected to L=0.59, hex is an exact round-trip: computed 4.58:1. |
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

`--color-border` is the semantic alias for UI-component boundaries (form-input borders, card/table/container borders, deadline stripe). It exists so borders can reassign in dark mode to meet WCAG 2.1 §1.4.11 (≥3:1 non-text) — `--color-brand-gray` alone is a raw token and would not reassign. All border consumers route through `--color-border`; the alpha-tinted decorative variants use `oklch(from var(--color-border) l c h / α)`.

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
| Body emphasis | Mont | 600 | 1.05rem | 1.75 | normal | Highlighted sentences, punchlines |
| UI label | Mont | 600 | text-sm (0.875rem) | 1.4 | normal | Form labels, button text, badges |
| Body secondary | Mont | 400 | text-sm (0.875rem) | 1.5 | normal | Step descriptions, captions |
| Small | Mont | 400 | text-xs (0.75rem) | 1.5 | normal | Footer text, metadata |

### OTP/Phone Input

```css
font-variant-numeric: tabular-nums;
letter-spacing: 0.1em;
```

---

## Logo

### Files to Include

Copy from `same-te-landing/Logo/SVG/` and root:

| Use | File | Source |
|-----|------|--------|
| Favicon | `favicon.svg` | Mark/orange, tight crop |
| Nav header (light bg) | `same_te_mark_orange.svg` | Mark/orange |
| Nav header (dark bg) | `same_te_mark_white.svg` | Mark/white |
| Auth page hero | `same_te_mark_orange.svg` / `same_te_mark_white.svg` | Mark/orange, mark/white (dark-mode swap; compound `logo.svg`'s embedded wordmark is illegible at hero size) |
| Footer (dark bg) | `logo-white.svg` | Main/white, tight crop |

### Logo Rules (from brand guidelines)

- Clear space: one "C" height on all sides
- Never rotate, stroke, stretch, or use secondary + emblem simultaneously
- On light: orange or black. On dark: white or pink.

---

## Components

### Buttons

Three variants via `data-variant` attribute. Two sizes via `data-size`.

| Variant | Background | Text | Border | Use |
|---------|-----------|------|--------|-----|
| primary (default) | `--color-accent` | white | none | Main CTA, form submit |
| secondary | transparent | `--color-text` | `currentcolor` | Cancel, secondary action |
| destructive | `--color-badge-error` | white | none | Dangerous, irreversible confirmation (e.g. cancel season). Routine per-row actions (revoke, deactivate) use `secondary`, not this — FU-20. |

| Size | Padding | Font size |
|------|---------|-----------|
| default | `0.625rem 1.25rem` | text-sm |
| sm | `0.375rem 0.75rem` | text-xs |
| lg | `0.75rem 1.75rem` | text-base |

Shape: `border-radius: 100px` (pill). All buttons.

States:
- **Disabled / hydration gate**: `opacity: 0.45; cursor: not-allowed; pointer-events: none`
- **Loading**: `cursor: wait; pointer-events: none` (no opacity dilution — INS-03: 0.75 opacity on white-on-accent computed 2.93–4.35:1, FAIL, across variant/mode combos; solid fill is the only computed-safe option)
- **Hover** (pointer devices only): `filter: brightness(0.9)`
- **Focus-visible**: `outline: 2px solid var(--_ring); outline-offset: 2px`

### Form Fields

Structure: `.field` > `.field-label` + `.field-input` + `.field-error`

- Label: Mont 600, text-sm, `--color-text`
- Input: Mont 400, text-base, 1.5px border `--color-brand-gray`, `border-radius: --radius-md` (0.5rem), padding `0.625rem 0.75rem`
- Error: Mont 400, text-sm, `--color-error`, `aria-live="assertive"`
- Focus: border shifts to `--color-focus`, 3px glow ring at 15% opacity
- Error state: border shifts to `--color-error`, glow ring matches
- Disabled: `opacity: 0.5; cursor: not-allowed`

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

**M1 — `ready` is now emitted.** The home assigning/in-progress badge (a passive, system-driven wait — not an actionable state) renders `.badge[data-status="ready"]` (R3-06), so `ready` is no longer forward-prep.

**M2 — `pending` remains forward-prep.** `pending` is a badge status defined in CSS and this spec but not currently emitted by any component as a `.badge` — it stays intentional forward-prep. (Note: the string `"pending"` at `stepper.rs:120` drives `.step-connector[data-status]` — a separate element with its own CSS rule, not `.badge[data-status="pending"]`.) `.admin-section` is the fully-consumed layout class for admin `<section>` wrappers; it appears here only so readers know it is surrounding layout, not a future badge status.

Mont 600, text-xs, uppercase, letter-spacing 0.02em.

### Info Link

Inline informational link (tel/address): `color: var(--color-text)`, `text-decoration: underline`, `text-underline-offset: 2px`. Used for non-CTA links where accent-orange would compete with primary actions.

### Content Container

`max-width: 65ch; margin-inline: auto; padding-inline: var(--spacing-4)`

Participant-facing pages: spacious (65ch). Admin pages widen the container to `--size-admin-content-max` (64rem) — admin content is forms/cards/tables, not prose, so the 65ch reading cap is the wrong constraint — via `[data-layout="admin"] .prose-page`, and additionally run tighter density (see below).

### Page Frame

`.page-frame` — viewport-height layout shell for participant pages only. `min-height: calc(100dvh - var(--header-height))`. Short and terminal participant states (NoSeason, Enrolled wait, Confirmed, etc.) center their `.empty-state` via `.page-frame > .prose-page > .empty-state { margin: auto }`. Never wraps admin.

### Auth Card

`.auth-card` — centered card container for all login/onboarding steps. Consumes `.page-frame` for viewport centering. Holds the logo mark, `<h1>`, form, and back-button. `max-width: 28rem`.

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
| `--radius-md` | 0.5rem | Form inputs, cards |
| `--radius-lg` | 0.75rem | Larger cards, panels |
| `--radius-pill` | `calc(infinity * 1px)` | Buttons, badges |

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
