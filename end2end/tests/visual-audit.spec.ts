import { execSync } from "child_process";
import { type Page, type Locator } from "@playwright/test";
import { test, expect } from "./fixtures/cached-context";
import { MailClubPage } from "./fixtures/mail_club_page";
import {
  ADMIN_PHONE,
  MOBILE_VIEWPORT,
  DESKTOP_VIEWPORT,
  BREAKPOINT_VIEWPORT,
  TABLET_VIEWPORT,
  paintSettle,
  futureDeadline,
} from "./fixtures/capture-constants";
import * as fs from "fs";
import * as path from "path";

/**
 * Visual Audit — screenshot harvester for every meaningful app state.
 *
 * One serial block. State builds progressively (same pattern as mail_club.spec.ts).
 * Each test navigates to a state, captures mobile + desktop screenshots, moves on.
 *
 * No assertions beyond what is needed to confirm the page has reached the target
 * state before the camera fires. This spec documents the UI; mail_club.spec.ts
 * verifies correctness.
 *
 * Screenshot paths resolve relative to end2end/ (the Playwright working directory):
 *   screenshots/light-desktop/{area}-{state-slug}[__{variant}].png
 *   screenshots/light-mobile/{area}-{state-slug}[__{variant}].png
 *   screenshots/dark-desktop/{area}-{state-slug}[__{variant}].png
 *   screenshots/dark-mobile/{area}-{state-slug}[__{variant}].png
 *   screenshots/sections/{area}-{state-slug}__{testid}.png
 *   screenshots/INDEX.md (generated in afterAll)
 *
 * Naming: {area}-{state-slug}[__{variant}].png  — stable across runs,
 * no sequential counter. A failed capture produces a missing file, not a
 * shifted index for all subsequent captures.
 *
 * Env (same as main suite):
 *   SAMETE_TEST_MODE=true   — fixed OTP "000000", deadline gates bypassed
 *   SAMETE_SMS_DRY_RUN=true — SMS logged, not sent
 *
 * Geometric layout gate: every capture — recordScreenshot (full-page/
 * viewport shots) and captureSection (element-locator crops), the two
 * page.screenshot call sites — is checked for page-level horizontal overflow
 * and elements exceeding the viewport before the shot is taken. See
 * assertNoGeometricDefects below for exactly what is and isn't checked.
 */

// ── Phone constants ────────────────────────────────────────────────────────────
// Separate phones from the main suite so the two suites can run independently.
// ADMIN_PHONE is imported from capture-constants (shared with mail_club.spec.ts).

const AUDIT_PHONES = {
  A: "+380680000002",
  B: "+380680000003",
  C: "+380680000004",
  NEW: "+380680000005",
  // SC-02: exact match required — src/sms.rs::TEST_FORCED_FAILURE_PHONE forces
  // a deterministic send failure for this one phone, dry-run + test-mode only.
  SENTINEL: "+380680000006",
};

const AUDIT_NAMES = {
  A: "Аудит Учасник А",
  B: "Аудит Учасник Б",
  C: "Аудит Учасник В",
  SENTINEL: "Аудит Сигнальний Учасник",
};

// Long-content name and address for participant A — exercises text-overflow
// in cards, badges, .deadline, headings, and table cells.
const LONG_NAME_A = "Олександра-Вікторія Кравченко-Мельниченко";
const LONG_CITY_A = "Кривий Ріг Дніпропетровська область";
const LONG_BRANCH_A = "128";

// ── Deadline helpers ───────────────────────────────────────────────────────────
// futureDeadline() is imported from capture-constants (shared with mail_club.spec.ts).

const SIGNUP_DEADLINE = futureDeadline(7);
const CONFIRM_DEADLINE = futureDeadline(21);
// Long theme string — exercises theme display in season summary and admin headings.
const SEASON_THEME =
  "Аудит — Перший сезон: Книги про мандри та подорожі навколо світу";

// ── Invite codes captured during the run ──────────────────────────────────────

const AUDIT_CODES = { A: "", B: "", C: "", NEW: "", SENTINEL: "" };

// ── Manifest accumulator ───────────────────────────────────────────────────────
// Populated during capture calls; written to INDEX.md in afterAll.

interface ManifestEntry {
  file: string;
  stateId: string;
  route: string;
}

const MANIFEST: ManifestEntry[] = [];

function addManifestEntry(file: string, stateId: string, route: string): void {
  MANIFEST.push({ file, stateId, route });
}

// ── Screenshot directories ─────────────────────────────────────────────────────

const SCREENSHOT_DIRS = [
  "screenshots/light-desktop",
  "screenshots/light-mobile",
  "screenshots/dark-desktop",
  "screenshots/dark-mobile",
  "screenshots/sections",
  "screenshots/viewport-matrix",
  "screenshots/dpr2",
  "screenshots/above-fold",
] as const;

// ── Viewport + timing constants ────────────────────────────────────────────────
// MOBILE_VIEWPORT, DESKTOP_VIEWPORT, and paintSettle are
// imported from capture-constants (shared with visual-audit-cohort.spec.ts).

// ── Geometric layout gate (deferred since 2026-06-25) ──────────────────────────
//
// Deterministic, no-heuristic checks only. Both are pure geometry / computed-
// style reads at the instant of capture — no timing window, no visual
// judgment, so neither can be flaky the way a pixel-diff or animation-timing
// check would be:
//
//   1. Page-level horizontal overflow — document.documentElement.scrollWidth
//      must not exceed clientWidth. This is exactly
//      component-evaluation-framework.md's E1 criterion, made mechanical.
//   2. Element-past-viewport — no visible element's right edge may exceed the
//      viewport's right edge, UNLESS an ancestor (or itself) has computed
//      overflow-x: auto|scroll — that marks an intentional scroll region
//      (e.g. the .data-table mobile wrapper), where content extending past
//      the container's edge is the designed behavior, not a defect.
//
// Excluded — NOT implemented, and not a gap so much as a non-fit: pairwise
// overlap/overprint between arbitrary elements. There is no current list of
// "known-risk" element pairs to check (the historical invite-table overprint
// was fixed structurally, by switching to cards, not by adding a check for
// it). A generic "do any two text-bearing elements' boxes intersect" scan is
// NOT a physical-measurement check the way (1) and (2) are — legitimate
// intersections are routine (focus rings, box-shadows, badge-on-button
// compositing, the grain overlay's own stacking) — so it would need a
// judgment call per pair, which is a heuristic, which the brief explicitly
// excludes. Left to REVIEW-CONTRACT.md's human/agent eye until a concrete
// pair list exists to check deterministically.
async function assertNoGeometricDefects(page: Page, relPath: string): Promise<void> {
  const violations = await page.evaluate(() => {
    const TOLERANCE = 1; // subpixel rounding
    const doc = document.documentElement;
    const found: string[] = [];

    const overflowX = doc.scrollWidth - doc.clientWidth;
    if (overflowX > TOLERANCE) {
      found.push(
        `page horizontal overflow: scrollWidth=${doc.scrollWidth} > ` +
          `clientWidth=${doc.clientWidth} (+${overflowX}px)`,
      );
    }

    function isInScrollRegion(el: Element): boolean {
      for (let node: Element | null = el; node; node = node.parentElement) {
        const overflowXStyle = getComputedStyle(node).overflowX;
        if (overflowXStyle === "auto" || overflowXStyle === "scroll") {
          return true;
        }
      }
      return false;
    }

    const viewportWidth = window.innerWidth;
    for (const el of Array.from(document.body.querySelectorAll("*"))) {
      const style = getComputedStyle(el);
      if (style.display === "none" || style.visibility === "hidden") continue;
      const rect = el.getBoundingClientRect();
      if (rect.width === 0 && rect.height === 0) continue;
      if (rect.right > viewportWidth + TOLERANCE && !isInScrollRegion(el)) {
        const testid = el.getAttribute("data-testid");
        const label = testid
          ? `[data-testid="${testid}"]`
          : el.tagName.toLowerCase() +
            (el.className && typeof el.className === "string"
              ? `.${el.className.trim().split(/\s+/).join(".")}`
              : "");
        found.push(
          `element past viewport: ${label} right=${rect.right.toFixed(1)} > ${viewportWidth}`,
        );
      }
    }
    return found;
  });

  if (violations.length > 0) {
    throw new Error(`[GEO] Geometric defect(s) in ${relPath}:\n  - ${violations.join("\n  - ")}`);
  }
}

// ── Core capture helpers ───────────────────────────────────────────────────────

/**
 * The single full-page shoot primitive: sets the viewport, waits for the
 * paint settle, screenshots to `screenshots/{relPath}`, and appends the
 * matching manifest entry. Screenshot and INDEX.md row are one atomic
 * operation — an unmanifested capture is structurally impossible.
 *
 * Also runs the geometric layout gate (see above) at the viewport just set —
 * every capture is checked, named by its own relPath on failure.
 */
async function recordScreenshot(
  page: Page,
  viewport: { width: number; height: number },
  relPath: string,
  stateId: string,
  route: string,
  fullPage = true,
): Promise<void> {
  await page.setViewportSize(viewport);
  await paintSettle(page);
  await assertNoGeometricDefects(page, relPath);
  await page.screenshot({ path: `screenshots/${relPath}`, fullPage });
  addManifestEntry(relPath, stateId, route);
}

/**
 * Capture all four full-page variants (light/dark × desktop/mobile) for a
 * named app state. Adds four INDEX.md entries.
 */
async function captureState(
  page: Page,
  name: string,
  meta: { stateId?: string; route?: string } = {},
): Promise<void> {
  const stateId = meta.stateId ?? name;
  const route = meta.route ?? "";

  await page.emulateMedia({ colorScheme: "light" });
  await recordScreenshot(page, MOBILE_VIEWPORT, `light-mobile/${name}.png`, stateId, route);
  await recordScreenshot(page, DESKTOP_VIEWPORT, `light-desktop/${name}.png`, stateId, route);

  await page.emulateMedia({ colorScheme: "dark" });
  await recordScreenshot(page, DESKTOP_VIEWPORT, `dark-desktop/${name}.png`, stateId, route);
  await recordScreenshot(page, MOBILE_VIEWPORT, `dark-mobile/${name}.png`, stateId, route);

  // Reset to light so subsequent interactions use the default color scheme.
  await page.emulateMedia({ colorScheme: "light" });
}

/**
 * Capture a single element-state variant (error, focus) in all four
 * light+dark × desktop+mobile combinations.
 *
 * `captureElementState` adds dark variants; the `field-error` dark-mode gap
 * from deferred_items is closed here.
 */
async function captureElementState(
  page: Page,
  name: string,
  suffix: string,
  meta: { stateId?: string; route?: string } = {},
): Promise<void> {
  const stateId = meta.stateId ?? name;
  const route = meta.route ?? "";
  const filename = `${name}__${suffix}.png`;

  for (const scheme of ["light", "dark"] as const) {
    await page.emulateMedia({ colorScheme: scheme });
    await recordScreenshot(page, DESKTOP_VIEWPORT, `${scheme}-desktop/${filename}`, stateId, route);
    await recordScreenshot(page, MOBILE_VIEWPORT, `${scheme}-mobile/${filename}`, stateId, route);
  }

  // Reset to light.
  await page.emulateMedia({ colorScheme: "light" });
}

/**
 * Capture focus-visible (and optionally hover) treatment for an interactive
 * element: focus -> capture (`focus-${label}`) -> blur, then optionally
 * hover -> capture (`hover-${label}`). `--btn-ring`/hover-filter can differ
 * by variant (e.g. destructive vs primary), so callers pass a distinct label
 * per element under test.
 */
async function captureFocusState(
  page: Page,
  locator: Locator,
  stateName: string,
  label: string,
  options: { hover?: boolean } = {},
): Promise<void> {
  await locator.focus();
  await captureElementState(page, stateName, `focus-${label}`);
  await locator.blur();
  if (options.hover) {
    await locator.hover();
    await captureElementState(page, stateName, `hover-${label}`);
  }
}

/**
 * Capture one non-standard viewport (CO-01: tablet mid-zone or the exact
 * 640px CSS-breakpoint boundary), light mode only, full page. Distinct
 * directory — this is a third axis, not a light/dark × mobile/desktop pair.
 */
async function captureViewportVariant(
  page: Page,
  name: string,
  viewport: { width: number; height: number },
  label: string,
  meta: { stateId?: string; route?: string } = {},
): Promise<void> {
  const stateId = meta.stateId ?? name;
  const route = meta.route ?? "";
  await page.emulateMedia({ colorScheme: "light" });
  await recordScreenshot(
    page,
    viewport,
    `viewport-matrix/${name}__vp-${label}.png`,
    stateId,
    route,
  );
}

/**
 * Trigger invite-code generation on the CURRENT document (no navigation) —
 * selects the first non-placeholder distributor option and clicks generate.
 * Mirrors MailClubPage.generateInviteCode()'s selection logic, but without its
 * internal page.goto("/admin"): callers that install page.clock beforehand
 * (MO-01 toast-lifecycle captures) need the trigger on the SAME document the
 * clock was installed on — a navigation in between breaks the fake clock's
 * tie to the toast's setTimeout.
 */
async function triggerInviteCodeGeneration(page: Page): Promise<void> {
  const select = page.getByTestId("distributor-select");
  const options = await select.locator("option").all();
  if (options.length > 1) {
    const val = await options[1].getAttribute("value");
    if (val) {
      await select.selectOption(val);
    }
  }
  await page.getByTestId("generate-code-button").click();
  await expect(page.getByTestId("generated-code-display")).toBeVisible();
}

/**
 * Capture the above-the-fold composition (CO-05: `fullPage: false`) at both
 * viewports, light mode only — what a user sees before scrolling, a
 * structurally different question from the full-page shots.
 */
async function captureAboveFold(
  page: Page,
  name: string,
  meta: { stateId?: string; route?: string } = {},
): Promise<void> {
  const stateId = meta.stateId ?? name;
  const route = meta.route ?? "";
  await page.emulateMedia({ colorScheme: "light" });
  for (const [label, viewport] of [
    ["mobile", MOBILE_VIEWPORT],
    ["desktop", DESKTOP_VIEWPORT],
  ] as const) {
    await recordScreenshot(
      page,
      viewport,
      `above-fold/${name}__above-fold-${label}.png`,
      stateId,
      route,
      false,
    );
  }
}

/**
 * Capture a single admin section by testid, desktop/light only.
 * Section crops are detail close-ups; full-page shots cover both modes.
 */
async function captureSection(
  page: Page,
  stateName: string,
  sectionTestid: string,
): Promise<void> {
  await page.setViewportSize(DESKTOP_VIEWPORT);
  await paintSettle(page);
  const filename = `${stateName}__${sectionTestid}.png`;
  const relPath = `sections/${filename}`;
  // Page-level checks (overflow, any element past the viewport) are about
  // the PAGE this crop is taken from, not the cropped element itself — they
  // apply just as much before an element-locator screenshot as before a
  // full-page one, so the gate runs here too, not just in recordScreenshot.
  await assertNoGeometricDefects(page, relPath);
  await page.getByTestId(sectionTestid).screenshot({
    path: `screenshots/${relPath}`,
  });
  addManifestEntry(relPath, stateName, "");
}

// ── Directory creation + stale-file cleanup ────────────────────────────────────

test.beforeAll(() => {
  for (const dir of SCREENSHOT_DIRS) {
    fs.mkdirSync(dir, { recursive: true });
  }
  // Remove stale .png files so orphans from prior runs don't accumulate.
  for (const dir of SCREENSHOT_DIRS) {
    for (const file of fs.readdirSync(dir)) {
      if (file.endsWith(".png")) {
        fs.rmSync(path.join(dir, file));
      }
    }
  }
});

// ── INDEX.md generation ────────────────────────────────────────────────────────

// ── INS-09: coverage-integrity expected counts ─────────────────────────────────
// Hand-derived, not computed at runtime: a code change that silently deletes an
// entire category of captures must be caught even though the manifest and the
// filesystem would still agree with EACH OTHER (self-consistency alone can't
// catch that — only a fixed expectation can). Verified arithmetic this floor
// is built from: orchestration_log/recon/2026-07-29/wave1/contradiction-resolution.md
// (C-6) — pre-INS-01 baseline was 35 captureState + 6 captureElementState = 41
// "states" × 4 base dirs (164) + 3 sections = 167. INS-01 adds 10
// captureElementState calls (focus/hover/reduced-motion/toast) to the base
// dirs, plus 3 new non-base-dir axes. A later rebase onto main absorbed one
// more captureElementState call (UX-02's "confirm-dialog" capture on
// admin-participants-mixed-statuses) — verified empirically via grep count
// (16 -> 17), not assumed. Update these constants when adding or removing
// capture calls.
//
// 2026-07-29: 52 -> 51. The H2b enrollment capture was REMOVED (its arm is
// unreachable by design — see the removal note in the Visual Audit block), so
// captureState drops 35 -> 34. The captureElementState total is unchanged at 17:
// H2b's enroll-button focus/hover call was relocated to H2a, not deleted.
//
// Capture-debt round: 51 -> 52. SC-02 (admin-sms-report-failure) adds one
// captureState call — 34 -> 35 (verified via grep -c "await captureState(page").
// captureElementState stays at 17, verified via manual runtime-invocation
// count (10 direct captureElementState calls + 7 via captureFocusState — 3
// focus-only + 2 focus+hover pairs — matches the prior documented 17
// exactly, confirming the counting method; the toast leaving-frame capture
// was investigated and NOT added — see the MO-01 comment above for why the
// visual frame is uncapturable even though the DOM state is reachable).
// EXPECTED_SECTIONS 3 -> 5: the SC-02 sms-report-failure crop and the
// terminal-season create-form crop (season-cancelled) each add one section
// (verified via grep -c "await captureSection(page").

const BASE_CAPTURE_COUNT_H1_PRESENT = 52; // 35 captureState + 17 captureElementState
const BASE_CAPTURE_COUNT_H1_SKIPPED = 51; // same, minus H1 (CO-12: skipped under mode=full)
const EXPECTED_SECTIONS = 5;
const EXPECTED_VIEWPORT_MATRIX = 8; // 4 states × {tablet, breakpoint}
const EXPECTED_DPR2 = 2; // 2 states × 1 DPR-2 shot each
const EXPECTED_ABOVE_FOLD = 4; // 2 states × {mobile, desktop}

function countPngs(dir: string): number {
  return fs.readdirSync(dir).filter((f) => f.endsWith(".png")).length;
}

// ── INDEX.md generation + coverage-integrity gate ──────────────────────────────

test.afterAll(() => {
  const timestamp = new Date().toISOString();
  let head = "(unknown)";
  try {
    head = execSync("git rev-parse HEAD", { cwd: path.resolve("..") })
      .toString()
      .trim();
  } catch {
    // non-fatal: git may not be available in all harness environments
  }

  // CO-12: H1 (home-no-season) is conditionally skipped when the shared DB
  // already carries a cancelled season (mode=full). Detected from the
  // manifest itself — no hand-maintained flag to drift — and called out in
  // INDEX.md so the gap is documented in-band, not silently absent.
  const h1Captured = MANIFEST.some((e) => e.stateId === "H1");

  const rows = MANIFEST.map(
    (e) =>
      `| ${e.file} | ${e.stateId} | ${e.route} |`,
  ).join("\n");

  const coverageNotes = [
    "",
    "## Coverage notes",
    "",
    h1Captured
      ? "- H1 (home-no-season) captured this run (isolated visual-only pass)."
      : "- **CO-12: H1 (home-no-season) SKIPPED this run** — shared DB carried a " +
        "cancelled season (mode=full). Run the isolated visual-only pass for the " +
        "true zero-season state.",
    "- **CO-11: the 12-node cohort pass is NOT included above.** " +
      "`visual-audit-cohort.spec.ts` is opt-in gated (`COHORT_CAPTURE=1`) and " +
      "runs as a separate invocation: " +
      "`VISUAL_SPEC=tests/visual-audit-cohort.spec.ts bash scripts/isolated-capture.sh <suffix> visual`.",
  ].join("\n");

  const content = [
    "# Screenshot Index",
    `Generated: ${timestamp} | HEAD: ${head}`,
    "",
    "| File | State | Route |",
    "|------|-------|-------|",
    rows,
    coverageNotes,
  ].join("\n");

  fs.writeFileSync("screenshots/INDEX.md", content + "\n");

  // ── INS-09: coverage-integrity assertions — fail loudly on drift ────────────

  // Direction 1: every manifest entry has a file on disk.
  const missingFiles = MANIFEST.filter(
    (e) => !fs.existsSync(path.join("screenshots", e.file)),
  );
  if (missingFiles.length > 0) {
    throw new Error(
      `[INS-09] Coverage integrity FAILED: ${missingFiles.length} manifest ` +
        `entries have no file on disk: ${missingFiles.map((e) => e.file).join(", ")}`,
    );
  }

  // Direction 2: every .png on disk has a manifest entry (no orphans from a
  // stale run or a capture that bypassed recordScreenshot/addManifestEntry).
  const manifestPaths = new Set(MANIFEST.map((e) => e.file));
  const orphanFiles = SCREENSHOT_DIRS.flatMap((dir) => {
    const relDir = dir.replace(/^screenshots\//, "");
    return fs
      .readdirSync(dir)
      .filter((f) => f.endsWith(".png"))
      .map((f) => `${relDir}/${f}`)
      .filter((f) => !manifestPaths.has(f));
  });
  if (orphanFiles.length > 0) {
    throw new Error(
      `[INS-09] Coverage integrity FAILED: ${orphanFiles.length} .png files on ` +
        `disk have no manifest entry: ${orphanFiles.join(", ")}`,
    );
  }

  // Direction 3: raw counts agree (belt-and-suspenders on 1 + 2).
  const totalPngs = SCREENSHOT_DIRS.reduce((sum, dir) => sum + countPngs(dir), 0);
  if (totalPngs !== MANIFEST.length) {
    throw new Error(
      `[INS-09] Coverage integrity FAILED: ${totalPngs} .png files on disk vs ` +
        `${MANIFEST.length} manifest entries.`,
    );
  }

  // Per-directory expected-count floor — catches a silent deletion of an
  // entire capture category (files and manifest could still agree with each
  // other while both silently shrank).
  const expectedBaseDirCount = h1Captured
    ? BASE_CAPTURE_COUNT_H1_PRESENT
    : BASE_CAPTURE_COUNT_H1_SKIPPED;
  for (const dir of [
    "screenshots/light-desktop",
    "screenshots/light-mobile",
    "screenshots/dark-desktop",
    "screenshots/dark-mobile",
  ]) {
    const actual = countPngs(dir);
    if (actual !== expectedBaseDirCount) {
      throw new Error(
        `[INS-09] Coverage integrity FAILED: ${dir} has ${actual} files, expected ` +
          `${expectedBaseDirCount} (${h1Captured ? "H1 present" : "H1 skipped, CO-12"}).`,
      );
    }
  }

  const expectedNonBase: Record<string, number> = {
    "screenshots/sections": EXPECTED_SECTIONS,
    "screenshots/viewport-matrix": EXPECTED_VIEWPORT_MATRIX,
    "screenshots/dpr2": EXPECTED_DPR2,
    "screenshots/above-fold": EXPECTED_ABOVE_FOLD,
  };
  for (const [dir, expected] of Object.entries(expectedNonBase)) {
    const actual = countPngs(dir);
    if (actual !== expected) {
      throw new Error(
        `[INS-09] Coverage integrity FAILED: ${dir} has ${actual} files, expected ${expected}.`,
      );
    }
  }
});

// ── Visual Audit ──────────────────────────────────────────────────────────────

test.describe.serial("Visual Audit", () => {

  // ── Login flow (admin) ───────────────────────────────────────────────────────

  test("capture login — phone input", async ({ page }) => {
    await page.context().clearCookies();
    await page.goto("/login");
    await expect(page.getByTestId("send-otp-button")).toBeEnabled();
    // ── Focus state: focus the phone input to capture :focus-visible ring ──
    await page.getByTestId("phone-input").focus();
    await captureElementState(page, "login-phone-step", "focus");
    // Blur so the ring is absent from the subsequent full-page captures.
    await page.getByTestId("phone-input").blur();
    await captureState(page, "login-phone-step", { stateId: "L1", route: "/login" });
    // ── CO-05: above-the-fold pass — the "short page" contrast case ──
    await captureAboveFold(page, "login-phone-step", { stateId: "L1", route: "/login" });
    // ── Note: phone format errors are intentionally unreachable ──
    // request_otp silently returns AccountExists for invalid phone formats
    // (to avoid phone enumeration). No "phone-error" state exists.
  });

  test("capture login — otp input", async ({ page }) => {
    const app = new MailClubPage(page);
    // Clear any lingering session/pending cookies from the previous test so
    // the login page SSR always starts from the phone-input step (step 1).
    await page.context().clearCookies();
    await page.goto("/login");
    // Step-1 check: phone-input visible confirms the phone step is rendered (not OTP).
    await expect(page.getByTestId("phone-input")).toBeVisible();
    // Hydration gate: send-otp-button is disabled until WASM hydrates; toBeEnabled()
    // is the README-prescribed wait before filling inputs (end2end/README.md §The Hydration Gate).
    await expect(page.getByTestId("send-otp-button")).toBeEnabled();
    await page.getByTestId("phone-input").fill(ADMIN_PHONE);
    await app.clickAndWaitForResponse(
      page.getByTestId("send-otp-button"),
      "request_otp",
    );
    await expect(page.getByTestId("otp-input")).toBeVisible();
    // ── CO-02: focus-visible on the OTP input ──
    await captureFocusState(page, page.getByTestId("otp-input"), "login-otp-step", "otp-input");
    await captureState(page, "login-otp-step", { stateId: "L5", route: "/login" });
    // ── L7 (login-otp-step-resend-cooldown) removed — identical to L5 ──
    // login.rs seeds a 60s cooldown the moment the OTP step activates, so the
    // resend button is always disabled at capture time. Both L5 and L7 render
    // identically: the resend button is present but disabled with the countdown
    // label. Capturing a duplicate under a different name is misleading — it
    // implies a distinct visual state that does not exist without a 60s wait.
    // The assertion below guards that the cooldown IS active (design intent check).
    await expect(page.getByTestId("resend-otp-button")).toBeDisabled();
    // ── Error state: wrong OTP reveals otp-error ──
    // The native POST form processes the bad code server-side and 302-redirects
    // to /login?otp_error=1. The browser follows the redirect and re-renders the
    // OTP step with is_otp_error=true. Wait for the URL change then assert the
    // error text is present — both are auto-retrying assertions, no waitForTimeout.
    await page.getByTestId("otp-input").fill("999999");
    await page.getByTestId("verify-otp-button").click();
    await expect(page).toHaveURL(/otp_error/);
    await expect(page.getByTestId("otp-error")).not.toBeEmpty();
    await captureElementState(page, "login-otp-step", "error");
  });

  // ── Admin: generate invite codes ─────────────────────────────────────────────

  test("capture admin — invite codes section (initial state)", async ({ page }) => {
    const app = new MailClubPage(page);
    await app.login(ADMIN_PHONE);
    await app.goToDashboard();
    await expect(page.getByTestId("generate-code-button")).toBeEnabled();
    await captureState(page, "admin-invite-codes-initial", { stateId: "A60", route: "/admin" });
  });

  test("setup — generate invite codes for audit participants", async ({ page }) => {
    const app = new MailClubPage(page);
    await app.login(ADMIN_PHONE);
    AUDIT_CODES.A = await app.generateInviteCode();
    AUDIT_CODES.B = await app.generateInviteCode();
    AUDIT_CODES.C = await app.generateInviteCode();
    AUDIT_CODES.NEW = await app.generateInviteCode();
    AUDIT_CODES.SENTINEL = await app.generateInviteCode();
    expect(AUDIT_CODES.A.length).toBeGreaterThan(0);
  });

  test("capture admin — invite codes with data + filter active", async ({ page }) => {
    const app = new MailClubPage(page);
    await app.login(ADMIN_PHONE);
    await app.goToDashboard();
    await expect(page.getByTestId("invite-code-list")).toBeVisible();
    await captureState(page, "admin-invite-codes-populated", { stateId: "A61a", route: "/admin" });
    // ── CO-01: tablet mid-zone + exact breakpoint boundary ──
    await captureViewportVariant(page, "admin-invite-codes-populated", TABLET_VIEWPORT, "tablet", { stateId: "A61a", route: "/admin" });
    await captureViewportVariant(page, "admin-invite-codes-populated", BREAKPOINT_VIEWPORT, "breakpoint", { stateId: "A61a", route: "/admin" });
    // ── A62: filter active — fill partial code to narrow the list ──
    const filterInput = page.getByTestId("invite-code-filter-input");
    await filterInput.fill(AUDIT_CODES.A.slice(0, 4));
    await paintSettle(page);
    await captureState(page, "admin-invite-codes-filter-active", { stateId: "A62", route: "/admin" });
    // Clear filter so downstream tests see unfiltered list.
    await filterInput.fill("");

    // ── CO-02: focus-visible on an admin <select> and the filter input ──
    await captureFocusState(page, page.getByTestId("distributor-select"), "admin-invite-codes-populated", "distributor-select");
    await captureFocusState(page, filterInput, "admin-invite-codes-populated", "filter-input");

    // ── CO-06: prefers-reduced-motion — grain overlay + transition suppression ──
    await page.emulateMedia({ reducedMotion: "reduce" });
    await captureElementState(page, "admin-invite-codes-populated", "reduced-motion");
    await page.emulateMedia({ reducedMotion: "no-preference" });

    // ── MO-01: toast lifecycle — appear, auto-dismiss ──
    // generate_invite_action fires admin_invite_codes_generated_toast (admin/page.rs:170-178).
    // [data-state="leaving"] (toast.rs: TOAST_EXIT_MS=3850ms .. TOAST_DISMISS_MS
    // =4000ms) is NOT capturable via a screenshot, confirmed empirically (a
    // fresh-context page.clock.install() + pauseAt(Date.now()+2000) BEFORE the
    // trigger, then runFor(3900), DOES land the DOM deterministically on
    // data-state="leaving" — install() alone does not pause the clock, per
    // Playwright's own Clock docs; pauseAt() does). The problem is the CAPTURE,
    // not the timing: the visual transition is a real CSS `animation: toast-out
    // 150ms` (components.css), driven by the compositor, not JS — page.clock
    // cannot freeze it. recordScreenshot's mandatory paintSettle is ALSO 150ms,
    // so by the time any screenshot fires, the animation has always already
    // finished (fill-mode: forwards holds it at opacity:0) — a captured
    // "leaving" frame would be visually identical to no-toast-at-all, which is
    // a misleading file, not a documented state. Two robust checks substitute:
    // the toast appearing, and it eventually clearing (no narrow-window race).
    await triggerInviteCodeGeneration(page);
    const toast = page.getByTestId("toast");
    await expect(toast).toHaveAttribute("data-state", "visible");
    await captureElementState(page, "admin-invite-codes-populated", "toast-visible");
    // Confirm auto-dismiss completes — robust element-absence check, no timing race.
    await expect(toast).not.toBeVisible({ timeout: 6000 });

    // ── CO-06 + MO-01: toast under reduced motion — confirms slide-in is suppressed ──
    // Same document, no page.clock involved here — only "visible" matters.
    await page.emulateMedia({ reducedMotion: "reduce" });
    await triggerInviteCodeGeneration(page);
    await expect(toast).toHaveAttribute("data-state", "visible");
    await captureElementState(page, "admin-invite-codes-populated", "toast-visible-reduced-motion");
    await page.emulateMedia({ reducedMotion: "no-preference" });
  });

  // ── Global: 404 fallback ──────────────────────────────────────────────────────

  test("capture global — 404 fallback", async ({ page }) => {
    const app = new MailClubPage(page);
    await app.login(ADMIN_PHONE);
    await page.goto("/this-route-does-not-exist");
    await expect(page.getByTestId("not-found")).toBeVisible();
    await captureState(page, "global-404-fallback", { stateId: "G13", route: "/this-route-does-not-exist" });
  });

  // ── Self-registration flow (new participant) ──────────────────────────────────

  test("capture login — invite code input step + error", async ({ page }) => {
    const app = new MailClubPage(page);
    await app.reachInviteCodeStep(AUDIT_PHONES.NEW);
    await captureState(page, "login-invite-code-step", { stateId: "L10", route: "/login" });
    // ── Error: submit an empty invite code ──
    await app.clickAndWaitForResponse(
      page.getByTestId("submit-invite-code-button"),
      "validate_invite_code",
    );
    await expect(page.getByTestId("invite-code-error")).not.toBeEmpty();
    await captureElementState(page, "login-invite-code-step", "error");
  });

  test("capture login — name input step", async ({ page }) => {
    const app = new MailClubPage(page);
    await app.reachInviteCodeStep(AUDIT_PHONES.NEW);
    await page.getByTestId("invite-code-input").fill(AUDIT_CODES.NEW);
    await app.clickAndWaitForResponse(
      page.getByTestId("submit-invite-code-button"),
      "validate_invite_code",
    );
    await expect(page.getByTestId("legal-name-input")).toBeVisible();
    await captureState(page, "login-name-step", { stateId: "L14", route: "/login" });
    // ── Note: name validation error (L15) is unreachable via UI ──
    // The name form uses a native POST (not ActionForm) — register_with_code
    // redirects to /login?pending=1 for empty names (server-side guard, line 410
    // of login.rs). This sends the browser back to the invite-code step, not
    // back to the name step with a DOM error. register_action.value() stays None
    // throughout a native POST round-trip, so legal-name-error is always empty.
    // No error capture for this step.
  });

  // ── Onboarding ────────────────────────────────────────────────────────────────

  // Participant A uses the long name + long city to exercise text-overflow
  // in cards, badges, and participant-list table cells throughout the rest of
  // the audit flow.
  test("capture onboarding — branch selection + errors", async ({ page }) => {
    const app = new MailClubPage(page);
    await app.selfRegister(AUDIT_PHONES.A, AUDIT_CODES.A, LONG_NAME_A);
    await expect(page).toHaveURL(/\/onboarding/);
    await expect(page.getByTestId("save-onboarding-button")).toBeEnabled();
    await captureState(page, "onboard-branch-selection", { stateId: "O1", route: "/onboarding" });
    // ── Error: np-number = 0 (branch number out of range) ──
    await page.getByTestId("np-city-input").fill(LONG_CITY_A);
    await page.getByTestId("np-number-input").fill("0");
    await app.clickAndWaitForResponse(
      page.getByTestId("save-onboarding-button"),
      "complete_onboarding",
    );
    await expect(page.getByTestId("np-number-error")).not.toBeEmpty();
    await captureElementState(page, "onboard-branch-selection", "error-np-number", { stateId: "O3" });
    // ── Note: city-empty error (O2) is unreachable via browser UI ──
    // Both city and np-number carry the HTML `required` attribute (onboarding.rs
    // lines 178 and 204). Submitting an empty city field triggers the browser's own
    // HTML5 form validation, which prevents the ActionForm POST from firing at all.
    // The server-side city validation is a defense-in-depth that normal browser
    // interaction cannot reach. No capture for O2.
    // Complete onboarding with long city so the address carries through the rest
    // of the flow (enrollment forms, participant list, assignment display).
    await app.completeOnboarding(LONG_CITY_A, LONG_BRANCH_A);
  });

  // ── Login: used invite code error (L11) ──────────────────────────────────────

  // Precondition: code A is genuinely consumed — participant A registered with it
  // in the test above. AUDIT_PHONES.NEW never completes registration, so it can
  // revisit the invite step; submitting the consumed code A yields the
  // "already used" error. The rejected submission mutates nothing: code NEW
  // stays unused for the Pass B revoke, and B/C registrations are unaffected.
  test("capture login — used invite code error", async ({ page }) => {
    const app = new MailClubPage(page);
    await app.reachInviteCodeStep(AUDIT_PHONES.NEW);
    await page.getByTestId("invite-code-input").fill(AUDIT_CODES.A);
    await app.clickAndWaitForResponse(
      page.getByTestId("submit-invite-code-button"),
      "validate_invite_code",
    );
    await expect(page.getByTestId("invite-code-error")).not.toBeEmpty();
    await captureElementState(page, "login-invite-code-step", "error-used", { stateId: "L11" });
  });

  // ── Setup: register and onboard B and C ─────────────────────────────────────

  test("setup — register and onboard participant B", async ({ page }) => {
    const app = new MailClubPage(page);
    await app.selfRegister(AUDIT_PHONES.B, AUDIT_CODES.B, AUDIT_NAMES.B);
    await app.completeOnboarding("Київ", "1");
  });

  test("setup — register and onboard participant C", async ({ page }) => {
    const app = new MailClubPage(page);
    await app.selfRegister(AUDIT_PHONES.C, AUDIT_CODES.C, AUDIT_NAMES.C);
    await app.completeOnboarding("Київ", "1");
  });

  // ── Admin: participants list ──────────────────────────────────────────────────

  test("capture admin — participants list", async ({ page }) => {
    const app = new MailClubPage(page);
    await app.login(ADMIN_PHONE);
    await app.goToDashboard();
    await expect(page.getByTestId("participant-list")).toBeVisible();
    await captureState(page, "admin-participants-list", { stateId: "A68a", route: "/admin" });
    // ── CO-01: tablet mid-zone + exact breakpoint boundary (.data-table degradation) ──
    await captureViewportVariant(page, "admin-participants-list", TABLET_VIEWPORT, "tablet", { stateId: "A68a", route: "/admin" });
    await captureViewportVariant(page, "admin-participants-list", BREAKPOINT_VIEWPORT, "breakpoint", { stateId: "A68a", route: "/admin" });
  });

  // ── Home: no season at all ────────────────────────────────────────────────────

  // In the isolated visual pass (fresh DB) no season exists at this point, so
  // participant A sees the true NoSeason empty-state. In full-suite runs the
  // shared DB carries a cancelled season left by mail_club.spec.ts — the home
  // page then renders the cancelled-season state instead. Skip honestly rather
  // than emit a mislabeled H1 file (a missing file is honest; a lie is not).
  test("capture home — no season", async ({ page }) => {
    const app = new MailClubPage(page);
    await app.login(AUDIT_PHONES.A);
    await app.goHome();
    await expect(page.locator("main")).toBeVisible();
    test.skip(
      await page.getByTestId("season-cancelled").isVisible(),
      "prior-suite season present — H1 (no-season) is only reachable on a fresh DB",
    );
    await captureState(page, "home-no-season", { stateId: "H1", route: "/" });
  });

  // ── Admin: season creation ────────────────────────────────────────────────────

  // The serial position of this capture is after invite codes A/B/C have been
  // generated AND participants A/B/C have registered (codes = used, participants =
  // active). The NAME describes the season axis (no active season, create form
  // available) — which is accurate. Participants and used codes are truthful DB
  // state: in a real deployment the admin always has existing participants and
  // historical codes. This is NOT a leaked state; it is the honest context.
  test("capture admin — no active season (participants list + create form)", async ({ page }) => {
    const app = new MailClubPage(page);
    await app.login(ADMIN_PHONE);
    await page.goto("/admin");
    await expect(page.getByTestId("create-season-button")).toBeEnabled();
    await captureState(page, "admin-no-season-create-form-available", { stateId: "A3", route: "/admin" });
    // ── Error state: submit create-season with past deadlines ──
    const pastDate = "2020-01-01T00:00";
    await page.getByTestId("signup-deadline-input").fill(pastDate);
    await page.getByTestId("confirm-deadline-input").fill(pastDate);
    await page.getByTestId("create-season-button").click();
    await expect(page.getByTestId("action-error")).not.toBeEmpty();
    await captureElementState(page, "admin-create-season-form", "error");
  });

  test("capture admin — unlaunched season (launch button visible)", async ({ page }) => {
    const app = new MailClubPage(page);
    await app.login(ADMIN_PHONE);
    await app.createSeason(SIGNUP_DEADLINE, CONFIRM_DEADLINE, SEASON_THEME);
    await expect(page.getByTestId("launch-button")).toBeVisible();
    await captureState(page, "admin-season-created-pre-launch", { stateId: "A8", route: "/admin" });
  });

  // ── Home: no enrollment available (season not yet launched) ──────────────────
  //
  // App-identical state: get_home_state() queries seasons WHERE launched_at IS NOT NULL.
  // An unlaunched season (launched_at = NULL) is invisible to participants — both
  // H1 (no season at all) and H4a (season exists but not yet launched) render the
  // same NoSeason branch. There is no distinct H4a visual to capture; the admin
  // controls launch, not participants. This capture documents the state as the
  // participant experiences it — it will look identical to home-no-season.
  test("capture home — season exists but enrollment not open", async ({ page }) => {
    const app = new MailClubPage(page);
    await app.login(AUDIT_PHONES.A);
    await app.goHome();
    // H4a and H1 are visually indistinguishable: the unlaunched season is not
    // visible to participants (get_home_state requires launched_at IS NOT NULL).
    await captureState(page, "home-enrollment-not-open", { stateId: "H4a", route: "/" });
  });

  // ── Admin: launch → signup phase ─────────────────────────────────────────────

  test("capture admin — signup phase (after launch)", async ({ page }) => {
    const app = new MailClubPage(page);
    await app.login(ADMIN_PHONE);
    await app.launchSeason();
    await app.goToDashboard();
    await expect(page.getByTestId("advance-button")).toBeVisible();
    await captureState(page, "admin-signup-phase", { stateId: "A7", route: "/admin" });
    // ── CO-01: tablet mid-zone + exact breakpoint boundary (stepper strip/compact) ──
    await captureViewportVariant(page, "admin-signup-phase", TABLET_VIEWPORT, "tablet", { stateId: "A7", route: "/admin" });
    await captureViewportVariant(page, "admin-signup-phase", BREAKPOINT_VIEWPORT, "breakpoint", { stateId: "A7", route: "/admin" });
    // ── CO-05: above-the-fold pass — is advance-button reachable without scrolling? ──
    await captureAboveFold(page, "admin-signup-phase", { stateId: "A7", route: "/admin" });
    // Cancel-confirmation dialog — requires client-side interaction; open, capture, dismiss.
    await expect(page.getByTestId("cancel-button")).toBeEnabled();
    await page.getByTestId("cancel-button").click();
    await expect(page.getByTestId("cancel-confirmation")).toBeVisible();
    await captureSection(page, "admin-signup-phase", "cancel-confirmation");
    // ── CO-02/CO-03: destructive-variant focus ring (--color-badge-error) + hover ──
    await captureFocusState(page, page.getByTestId("cancel-confirm-button"), "admin-signup-phase", "cancel-confirm-button", { hover: true });
    await page.getByTestId("cancel-back-button").click();
    await expect(page.getByTestId("cancel-button")).toBeVisible();
  });

  // ── Admin: SMS report with a delivery failure (SC-02) ────────────────────────
  //
  // report.failed drives `.badge[data-status="error"]` on the SMS-report's
  // failed-count badge (admin/page.rs render_sms_report_inline). That value is
  // the in-memory Action::value() of THIS request/response — nothing persists
  // it anywhere — so seeding a DB row (the mechanism the cohort pass uses)
  // cannot reproduce this state: there is no row to seed. The only honest
  // trigger is a genuine send_sms() failure. Dry-run (the only mode this
  // harness runs under) always returns Ok — see src/sms.rs send_sms(). A
  // dedicated test-mode sentinel phone (sms::TEST_FORCED_FAILURE_PHONE,
  // gated on SAMETE_TEST_MODE so it can never fire outside this harness)
  // forces exactly one deterministic failure, mirroring the existing
  // fixed-OTP test-mode sentinel in auth.rs.
  //
  // Registered here (after the signup-phase capture, not earlier alongside
  // A/B/C) to keep the footprint to captures taken from this point forward.
  // The sentinel never enrolls in any season, so it never touches
  // assignment/cycle generation. send-season-open-button is visible only
  // during Phase::Enrollment (admin/page.rs render_phase_sms) — the season
  // is still in that phase here, before the "confirm phase" advance below.

  test("setup — register sentinel participant for SMS-failure capture", async ({ page }) => {
    const app = new MailClubPage(page);
    await app.selfRegister(AUDIT_PHONES.SENTINEL, AUDIT_CODES.SENTINEL, AUDIT_NAMES.SENTINEL);
    await app.completeOnboarding("Київ", "1");
  });

  test("capture admin — SMS report with delivery failure (season-open target)", async ({ page }) => {
    const app = new MailClubPage(page);
    await app.login(ADMIN_PHONE);
    await app.triggerSms("season-open");
    await expect(page.getByTestId("sms-failed-confirmation")).toHaveAttribute(
      "data-status",
      "error",
    );
    await captureState(page, "admin-sms-report-failure", { stateId: "SC-02", route: "/admin" });
    await captureSection(page, "admin-sms-report-failure", "sms-report");
  });

  // ── H2b REMOVED: the fresh-address enrollment arm is unreachable by design ────
  //
  // This slot used to log in as participant A and capture "home-enrollment-available",
  // intending `render_enrollment_open`'s fresh-entry arm (`existing_address: None`
  // — two visible city/branch fields). It never showed that arm. A had already
  // onboarded with an address, so it rendered the SAVED-ADDRESS arm — byte-for-byte
  // the same state as `home-enrollment-existing-address` (H2a) below. Two files,
  // one render.
  //
  // The fresh-entry arm cannot be reached by any navigation, so there is no
  // participant to point this capture at:
  //   1. `AuthGuard(require_onboarded = true)` (app.rs) redirects `/` to
  //      `/onboarding` until `users.onboarded = true`, so an addressless
  //      participant can never load the home page.
  //   2. `complete_onboarding` (onboarding.rs) upserts the `delivery_addresses`
  //      row BEFORE setting `onboarded = true`, so the flag never precedes the row.
  //   3. No code path anywhere deletes a `delivery_addresses` row — the only SQL
  //      touching that table is two upserts (onboarding.rs, home.rs
  //      `enroll_in_season`) and two reads (home.rs).
  //
  // So the arm is live DEFENSIVE code — `enroll_in_season` independently re-checks
  // `has_address` and carries its own localized error — but not a user-reachable
  // STATE. Per project precedent (2026-07-11), a state that is unreachable by
  // design is removed from the capture suite with a source-cited reason, never
  // synthesized: a DB-fabricated render would sit in review as if a real user
  // could see it. The suite therefore keeps ONE enrollment state, H2a, which is
  // the only reachable arm.
  //
  // The enroll-button focus/hover captures that lived here moved to H2a — the
  // button is reachable and focusable there, so that coverage is unaffected.

  // ── Home: enrolled state ──────────────────────────────────────────────────────

  test("capture home — enrolled (after enroll)", async ({ page }) => {
    const app = new MailClubPage(page);
    await app.login(AUDIT_PHONES.A);
    await app.goHome();
    await app.enrollInSeason(LONG_CITY_A, LONG_BRANCH_A);
    await app.expectEnrolled();
    await captureState(page, "home-enrolled", { stateId: "H3", route: "/" });
  });

  // ── Setup: enroll B and C ─────────────────────────────────────────────────────

  test("setup — enroll participants B and C", async ({ page }) => {
    const app = new MailClubPage(page);
    await app.login(AUDIT_PHONES.B);
    await app.goHome();
    await app.enrollInSeason("Київ", "1");

    await app.login(AUDIT_PHONES.C);
    await app.goHome();
    await app.enrollInSeason("Київ", "1");
  });

  // ── Phase: advance to confirm (preparation) ──────────────────────────────────

  test("capture admin — confirm phase (preparation)", async ({ page }) => {
    const app = new MailClubPage(page);
    await app.login(ADMIN_PHONE);
    await app.advanceSeason();
    await app.goToDashboard();
    await expect(page.getByTestId("advance-button")).toBeVisible();
    await captureState(page, "admin-confirm-phase", { stateId: "A27", route: "/admin" });
  });

  // ── Home: confirmed ready ─────────────────────────────────────────────────────

  test("capture home — confirmed ready (after confirm)", async ({ page }) => {
    const app = new MailClubPage(page);
    await app.login(AUDIT_PHONES.A);
    await app.goHome();
    await expect(page.getByTestId("confirm-ready-button")).toBeVisible();
    await captureState(page, "home-confirm-ready-available", { stateId: "H5", route: "/" });
    await app.confirmReady();
    await app.expectConfirmed();
    await captureState(page, "home-confirmed-ready", { stateId: "H5", route: "/" });
  });

  // ── Setup: B and C confirm ready ─────────────────────────────────────────────

  test("setup — B and C confirm ready", async ({ page }) => {
    const app = new MailClubPage(page);
    await app.login(AUDIT_PHONES.B);
    await app.goHome();
    await app.confirmReady();

    await app.login(AUDIT_PHONES.C);
    await app.goHome();
    await app.confirmReady();
  });

  // ── Phase: advance to assignment ─────────────────────────────────────────────

  test("capture admin — assignment phase pre-generate", async ({ page }) => {
    const app = new MailClubPage(page);
    await app.login(ADMIN_PHONE);
    await app.advanceSeason();
    await page.goto("/admin");
    await expect(page.getByTestId("generate-button")).toBeVisible();
    await captureState(page, "admin-assignment-phase-pre-generate", { stateId: "A30", route: "/admin" });
  });

  // ── Home: assigning state ─────────────────────────────────────────────────────

  // Participant sees "organizer preparing assignments" between phase advance
  // and assignment generation.
  test("capture home — assigning state", async ({ page }) => {
    const app = new MailClubPage(page);
    await app.login(AUDIT_PHONES.A);
    await app.goHome();
    await expect(page.locator("main")).toBeVisible();
    await captureState(page, "home-assigning", { stateId: "H6", route: "/" });
  });

  // ── Admin: assignments generated ─────────────────────────────────────────────

  test("capture admin — assignment generated (cycle visualization)", async ({ page }) => {
    const app = new MailClubPage(page);
    await app.login(ADMIN_PHONE);
    await app.generateAssignments();
    await expect(page.getByTestId("cycle-visualization")).toBeVisible();
    await captureState(page, "admin-assignment-cycle", { stateId: "A36", route: "/admin" });
    await captureSection(page, "admin-assignment-cycle", "cycle-visualization");
  });

  // ── Note: admin swap form error (A40) is unreachable via UI ──────────────────
  // Submitting the same participant for both swap slots is a silent no-op:
  // swap_assignment (assignments.rs:330) updates two rows whose sender_id is the
  // same UUID, so UPDATE 1 and UPDATE 2 cancel each other out. The resulting
  // topology is still a valid ring — validate_swap_topology returns Ok, the server
  // function returns Ok(()), and no error reaches action-error. No capture for A40.

  // ── Phase: advance to delivery ────────────────────────────────────────────────

  test("capture admin — delivery phase (SMS controls)", async ({ page }) => {
    const app = new MailClubPage(page);
    await app.login(ADMIN_PHONE);
    await app.advanceSeason();
    await page.goto("/admin");
    await expect(page.getByTestId("send-assignment-button")).toBeVisible();
    await captureState(page, "admin-delivery-phase-sms-controls", { stateId: "A41", route: "/admin" });
    // ── CO-01: tablet mid-zone + exact breakpoint boundary (.sms-trigger-action stacking) ──
    await captureViewportVariant(page, "admin-delivery-phase-sms-controls", TABLET_VIEWPORT, "tablet", { stateId: "A41", route: "/admin" });
    await captureViewportVariant(page, "admin-delivery-phase-sms-controls", BREAKPOINT_VIEWPORT, "breakpoint", { stateId: "A41", route: "/admin" });
  });

  // ── Admin: SMS report after sending ──────────────────────────────────────────

  test("capture admin — SMS report (after assignment SMS)", async ({ page }) => {
    const app = new MailClubPage(page);
    await app.login(ADMIN_PHONE);
    await app.triggerSms("assignment");
    await expect(page.getByTestId("sms-report")).toBeVisible();
    await captureState(page, "admin-sms-report", { stateId: "A42", route: "/admin" });
    await captureSection(page, "admin-sms-report", "sms-report");
  });

  // ── Home: participant sees assignment ─────────────────────────────────────────

  test("capture home — assignment visible to participant", async ({ page }) => {
    const app = new MailClubPage(page);
    await app.login(AUDIT_PHONES.A);
    await app.goHome();
    await expect(page.getByTestId("recipient-name")).toBeVisible();
    await expect(page.getByTestId("received-button")).toBeVisible();
    await captureState(page, "home-assignment-and-receipt-form", { stateId: "H7", route: "/" });
  });

  // ── Home: receipt confirmed (thank you) ──────────────────────────────────────

  test("capture home — receipt confirmed (thank you)", async ({ page }) => {
    const app = new MailClubPage(page);
    await app.login(AUDIT_PHONES.A);
    await app.goHome();
    await app.confirmReceipt(true);
    await expect(page.getByTestId("receipt-thanks")).toBeVisible();
    await captureState(page, "home-receipt-confirmed-thanks", { stateId: "H8", route: "/" });
  });

  // ── Home: not-received receipt ────────────────────────────────────────────────

  // Participant B reports NOT received before the season advances to complete.
  // A and C confirm received. The "not received" state is the visual target.
  //
  // Root cause of the prior capture bug: the POM's confirmReceipt(false) waits
  // for `receipt-thanks` before returning — the DOM is already in the
  // post-confirmation state by the time captureState fired. The fix is to
  // capture the pre-submit assignment+receipt form while `received-button` is
  // still visible (before calling confirmReceipt), then submit. B's post-confirm
  // state (ReceiptConfirmed = receipt-thanks) is already covered by A's capture
  // of `home-receipt-confirmed-thanks` — both routes end on the same state.
  //
  // Note: if the server requires all receipts to advance to complete, B's
  // not-received report is captured but the season-complete capture below is
  // skipped gracefully (B's state is still captured either way).
  test("capture home — not-received receipt (participant B)", async ({ page }) => {
    const app = new MailClubPage(page);
    await app.login(AUDIT_PHONES.B);
    await app.goHome();
    // Confirm the form is visible before capturing — this IS the pre-submit state.
    await expect(page.getByTestId("received-button")).toBeVisible();
    // Capture the assignment+receipt form (H7): received-button + not-received-button visible.
    await captureState(page, "home-receipt-not-received", { stateId: "H7b", route: "/" });
    // Now submit the not-received report so the DB state advances for C and admin.
    await app.confirmReceipt(false);
  });

  // ── Setup: C confirms receipt (B remains not-received) ───────────────────────

  test("setup — participant C confirms receipt", async ({ page }) => {
    const app = new MailClubPage(page);
    await app.login(AUDIT_PHONES.C);
    await app.goHome();
    await app.confirmReceipt(true);
  });

  // ── Phase: advance to complete ────────────────────────────────────────────────

  // If B's not-received status blocks advance, this test (and subsequent ones
  // in this serial block) will fail. That is acceptable — the not-received
  // capture is already obtained.
  test("capture admin — complete phase", async ({ page }) => {
    const app = new MailClubPage(page);
    await app.login(ADMIN_PHONE);
    await app.advanceSeason();
    await page.goto("/admin");
    await expect(page.locator("main")).toBeVisible();
    await captureState(page, "admin-season-complete", { stateId: "A47", route: "/admin" });
  });

  // ── Home: season complete ─────────────────────────────────────────────────────

  test("capture home — season complete", async ({ page }) => {
    const app = new MailClubPage(page);
    await app.login(AUDIT_PHONES.A);
    await app.goHome();
    await app.expectHomeContent(/complete|завершено/i);
    await captureState(page, "home-season-complete", { stateId: "H9", route: "/" });
  });

  // ── Cancelled season state ────────────────────────────────────────────────────

  test("setup — create and launch a second season for cancel demo", async ({ page }) => {
    const app = new MailClubPage(page);
    await app.login(ADMIN_PHONE);
    await app.createSeason(futureDeadline(7), futureDeadline(21));
    await app.launchSeason();
  });

  test("capture admin — cancelled season", async ({ page }) => {
    const app = new MailClubPage(page);
    await app.login(ADMIN_PHONE);
    await app.cancelSeason();
    await app.goToDashboard();
    await expect(page.locator("main")).toBeVisible();
    await captureState(page, "admin-season-cancelled", { stateId: "A52", route: "/admin" });
    // ── The create-form-after-terminal-season state (admin/page.rs:791-806,
    // render_create_form with CreateFormContext::AfterTerminalSeason) already
    // renders below the summary in the full-page shot above — it is NOT the
    // unreachable admin-no-season-create-form-available state (that one
    // requires zero season rows to ever have existed; this one requires a
    // TERMINAL season row, the opposite precondition, and IS reachable here).
    // A dedicated section crop gives it its own reviewable file — the
    // full-page shot buries the form far down a long scrolled screenshot.
    await captureSection(page, "admin-season-cancelled", "create-season-form");
  });

  test("capture home — cancelled season state", async ({ page }) => {
    const app = new MailClubPage(page);
    await app.login(AUDIT_PHONES.A);
    await app.goHome();
    await expect(page.locator("main")).toBeVisible();
    await captureState(page, "home-cancelled-season", { stateId: "H10", route: "/" });
  });

  // ── Pass B: post-lifecycle mutations ─────────────────────────────────────────
  // After the full lifecycle + cancel, the DB has:
  //   - 4 invite codes: A/B/C used, NEW unused
  //   - 3 active participants
  // We mutate to capture revoked/inactive states.

  test("capture admin — mixed invite code statuses (after revoke)", async ({ page }) => {
    const app = new MailClubPage(page);
    await app.login(ADMIN_PHONE);
    // Revoke code NEW — it was never consumed (participant NEW never finished registration).
    await app.revokeInviteCode(AUDIT_CODES.NEW);
    await app.goToDashboard();
    await expect(page.getByTestId("invite-code-list")).toBeVisible();
    // At this point: A/B/C = used (gray), NEW = revoked (gray), no unused.
    await captureState(page, "admin-invite-codes-mixed-statuses", { stateId: "A61b+A61e", route: "/admin" });
  });

  test("capture admin — mixed participant statuses (after deactivate)", async ({ page }) => {
    const app = new MailClubPage(page);
    await app.login(ADMIN_PHONE);
    await app.goToDashboard();
    // ── UX-02 confirm dialog: capture the OPEN state on participant C before
    // the real deactivation below. Click-through-and-abort leaves C active,
    // so the subsequent deactivateParticipant() call is unaffected.
    const rowC = page.getByTestId("participant-row").filter({ hasText: AUDIT_NAMES.C });
    await expect(rowC).toBeVisible();
    await rowC.getByTestId("deactivate-button").click();
    await expect(rowC.getByTestId("deactivate-confirmation")).toBeVisible();
    await captureElementState(page, "admin-participants-mixed-statuses", "confirm-dialog");
    await rowC.getByTestId("deactivate-back-button").click();
    await expect(rowC.getByTestId("deactivate-confirmation")).not.toBeVisible();
    // Deactivate participant C — shows active/inactive mix in the list.
    await app.deactivateParticipant(AUDIT_NAMES.C);
    await app.goToDashboard();
    await expect(page.getByTestId("participant-list")).toBeVisible();
    await captureState(page, "admin-participants-mixed-statuses", { stateId: "A68b", route: "/admin" });
  });

  // ── Pass C: existing-address enrollment ──────────────────────────────────────
  // Create a third season. Participant A has had a delivery address since
  // onboarding, so the EnrollmentOpen state here shows the existing-address branch
  // (postcard with the info-list, hidden inputs, no text fields visible). This is
  // the suite's ONE enrollment state — the fresh-entry branch is unreachable by
  // design (see the H2b removal note above).

  test("setup — create and launch third season for existing-address capture", async ({ page }) => {
    const app = new MailClubPage(page);
    await app.login(ADMIN_PHONE);
    await app.createSeason(futureDeadline(7), futureDeadline(21), SEASON_THEME);
    await app.launchSeason();
  });

  test("capture home — enrollment open with existing address", async ({ page }) => {
    const app = new MailClubPage(page);
    await app.login(AUDIT_PHONES.A);
    await app.goHome();
    // Participant A has an address; the EnrollmentOpen state shows the
    // existing-address branch with the info-list and hidden inputs.
    await expect(page.getByTestId("enroll-button")).toBeVisible();
    await captureState(page, "home-enrollment-existing-address", { stateId: "H2a", route: "/" });
    // ── CO-02/CO-03: primary-button focus ring + hover treatment ──
    // Relocated from the removed H2b. Safe here: this is the last test in the
    // block, so nothing afterwards clicks enroll-button and transitions the state.
    await captureFocusState(page, page.getByTestId("enroll-button"), "home-enrollment-existing-address", "enroll-button", { hover: true });
  });

});

// ── CO-07: real device-pixel-ratio pass ─────────────────────────────────────────
//
// Playwright's `deviceScaleFactor` is fixed at browser-context creation and
// cannot be changed on an existing page, so this runs in its own context
// rather than reusing the shared `page` fixture (bypassing the cached-context
// asset cache — acceptable for 2 shots). Not part of the serial lifecycle
// chain: it re-authenticates independently and only needs "some" admin/login
// state to exist, which the prior serial block guarantees by the time it runs
// (same file, same worker — declaration order is execution order).
//
// Targets: the login hero (CyGrotesk heading, the family DPR/hinting risk
// concerns) and the admin participant list (renders LONG_NAME_A in a table
// cell — real device pixel density can change legibility outcomes for
// hairline/sub-glyph rendering).
test("capture global — DPR-2 (real device pixel ratio)", async ({ browser }) => {
  const context = await browser.newContext({ deviceScaleFactor: 2 });
  try {
    const page = await context.newPage();
    const app = new MailClubPage(page);

    await page.goto("/login");
    await expect(page.getByTestId("send-otp-button")).toBeEnabled();
    await recordScreenshot(
      page,
      MOBILE_VIEWPORT,
      "dpr2/login-phone-step__dpr2.png",
      "L1",
      "/login",
    );

    await app.login(ADMIN_PHONE);
    await app.goToDashboard();
    await expect(page.getByTestId("participant-list")).toBeVisible();
    await recordScreenshot(
      page,
      MOBILE_VIEWPORT,
      "dpr2/admin-participants-list__dpr2.png",
      "A68a",
      "/admin",
    );
  } finally {
    await context.close();
  }
});
