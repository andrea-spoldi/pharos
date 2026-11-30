# Refresh scheduler (T-028, D-043) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Widgets with `spec.refresh` re-run on their own on the visible dashboard, one at a time, with "updated Xm ago" and a manual Refresh in every runnable widget's header.

**Architecture:** One frontend scheduler (`app/src/refresh.ts`) per mounted `Dashboards` screen, handed to frames through a Solid context. Each runnable leaf registers a handle keyed by its slot; its `Run` resource reports every fetch (scheduled, manual or a version bump) as started/finished, so the scheduler knows what is in flight and when each slot last ran. A 1 s ticker starts at most one due run, and only when nothing is in flight. It calls the existing `run_placement` through the resource's `refetch`. No new IPC, no engine change. The manifest crate gets a 15 s minimum lint.

**Tech Stack:** SolidJS + vitest (fake timers), Rust (pharos-manifest lint, insta snapshots).

**Spec:** `docs/superpowers/specs/2026-11-27-data-shaping-design.md`, section *T-028 — Refresh scheduler*.

## Global Constraints

- No new IPC. Runs go only through `commands.runPlacement(dashboardId, path)`. The engine is unchanged.
- One ticker for the visible dashboard only; never more than one ticker-started run in flight; ±10% jitter.
- Pause when the document is hidden, the window has been unfocused for more than 1 minute, a sync is pending review, or the dashboard is in edit mode. On resume, each overdue placement runs once.
- Sync review pause is structural: Home's `Switch` unmounts `Dashboards` (and its scheduler) while a plan is under review or Settings is open.
- Error backoff: double the interval after each failure, up to 10 minutes. Reset on success. NeedsSetup / NotAvailable / NeedsApproval / static placements are never scheduled.
- `Sync now` keeps re-running everything (D-032), and that re-run resets every timer.
- Lint: durations `<n>s|m|h` (already `invalid-duration`). Minimum **15s**: a lint error below it, with the minimum in the message. No `refresh` means no automatic refresh.
- Gates at the end of every task: `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `npm run typecheck -w app`, `npm test -w app`.

## Review Focus

1. **Leaving a dashboard while one of its runs is in flight** must not wedge the ticker: unregistering a running handle frees it. Test in Task 2 (`unregister_running_handle_frees_ticker`).
2. **Two fetches overlapping for one slot** (a Sync now bump during a scheduled run) must leave `running` false once both finish, never negative or stuck. Test in Task 2 (`overlapping_fetches_count_correctly`).
3. **Refocusing within a minute** must not pause anything, and blur→focus cancels the pending pause. Test in Task 2 (`short_blur_does_not_pause`).
4. **An interval already longer than 10 min** is never shortened by backoff (cap = max(interval, 10 min)). Test in Task 2 (`backoff_never_shortens_long_interval`).
5. **The app starting hidden** (document.hidden true at creation) starts paused. Test in Task 2 (`starts_paused_when_hidden`).

---

### Task 1: Lint — 15 s minimum refresh

**Files:**
- Modify: `crates/pharos-manifest/src/validate.rs` (the `spec.refresh` block ~l.227)
- Create: `crates/pharos-manifest/tests/fixtures/views/widgets/refresh-too-short/widget.yaml` (a valid file-source table widget with `refresh: 10s`)
- Test: `crates/pharos-manifest/tests/snapshots/lint__views.snap` (regenerated), unit tests in `validate.rs`

**Interfaces:**
- Produces: lint error code `refresh-too-short` at `spec.refresh`, message ``10s` is shorter than the 15s minimum refresh`. Only when `parse_duration` succeeds (a malformed value keeps `invalid-duration` only). `pub const MIN_REFRESH: Duration = Duration::from_secs(15)` exported from `pharos_manifest`. `15s` itself is accepted.

- [ ] **Step 1:** Write the failing unit tests `refresh_below_minimum_is_an_error` (`10s` → one `refresh-too-short` error), `refresh_at_minimum_is_fine` (`15s` → none), and `malformed_refresh_reports_only_invalid_duration` (`fast`). Add the fixture.
- [ ] **Step 2:** Run `cargo test -p pharos-manifest`. Expect FAIL.
- [ ] **Step 3:** Implement. Then run `INSTA_UPDATE=always cargo test -p pharos-manifest` and check that the `git diff` of `lint__views.snap` adds only the new error.
- [ ] **Step 4:** Run the gates. Expect PASS. Also run `cargo run -p pharos-cli -- lint examples/platform-repo`, which must still be clean (30s / 1m / 5m).
- [ ] **Step 5:** Commit `feat(manifest): refresh must be at least 15s`.

### Task 2: Scheduler core (`app/src/refresh.ts`)

**Files:**
- Create: `app/src/refresh.ts`, `app/src/refresh.test.ts`

**Interfaces:**
- Produces:
  - `export const MIN_REFRESH_MS = 15_000, MAX_BACKOFF_MS = 600_000, UNFOCUSED_GRACE_MS = 60_000, TICK_MS = 1_000`
  - `export function parseRefresh(s: string | null | undefined): number | null`: milliseconds, using the same grammar as Rust `parse_duration` (digits, n > 0, unit s|m|h). `null` when absent or malformed. A parsed value below 15 s is raised to 15 s (defensive; lint blocks it).
  - `export function updatedAgo(lastRun: number, now: number): string`: `"updated just now"` under 60 s, `"updated 2m ago"` under 60 min, else `"updated 3h ago"` (floor).
  - `export type RefreshHandle = { started(): void; finished(ok: boolean): void; running: Accessor<boolean>; lastRun: Accessor<number | null>; refresh(): void; unregister(): void }`
  - `export type Scheduler = { register(key: string, intervalMs: number | null, run: () => void): RefreshHandle; setEditing(on: boolean): void; now: Accessor<number>; dispose(): void }`
  - `export function createRefreshScheduler(opts?: { random?: () => number; doc?: Document; win?: Window }): Scheduler`. It sets one `setInterval(TICK_MS)` and listens to `visibilitychange` on doc and `blur`/`focus` on win. `dispose` removes all of them.
  - `export function localHandle(run?: () => void): RefreshHandle`: tracks `running` and `lastRun` but never schedules; `refresh` calls `run`. Used when no scheduler is in context.
  - `export const RefreshContext = createContext<Scheduler>()`
- Semantics (decided here):
  - `running` is a per-handle counter (> 0). `started` increments it. `finished` decrements it (never below 0) and sets `lastRun = Date.now()`.
  - On success `failures = 0`; on failure `failures += 1`.
  - `base = min(interval · 2^failures, max(interval, MAX_BACKOFF_MS))`, and `due = lastRun + base · (0.9 + 0.2 · random())`, computed at `finished`.
  - A handle with `intervalMs === null` is never due. A handle that has never finished is not due: its first run comes from mount.
  - Tick: update `now`. If paused, or any registered handle is running, do nothing. Otherwise call `run()` of the single most-overdue handle with `due <= now`.
  - Paused = hidden ∨ unfocused ∨ editing. `unfocused` becomes true `UNFOCUSED_GRACE_MS` after `blur`; `focus` clears it and cancels the timer.
  - `refresh()` calls `run()` immediately, regardless of pause or other in-flight runs (user intent). The UI disables it while this handle is running.
  - `unregister` drops the handle, including its in-flight count.

- [ ] **Step 1:** Write the failing vitest tests with `vi.useFakeTimers()`, `random: () => 0.5` (zero jitter) unless stated, and jsdom `document`/`window` (toggle `hidden` with `Object.defineProperty` + dispatch `visibilitychange`). Each fake `run` calls `h.started()` and, on demand, `h.finished(ok)`.
  - `parse_refresh_matches_rust`: `30s`→30000, `5m`→300000, `2h`→7200000; `""`, `m`, `0s`, `5`, `5 m`, `-5m`, `5d`, `1.5m`, `fast`→null; `5s`→15000
  - `updated_ago_formats`: 59 s → "updated just now", 120 s → "updated 2m ago", 3 h → "updated 3h ago"
  - `interval_respected`: 30 s handle, finished at t0 → no run at t0+29 s, one run by t0+31 s
  - `jitter_within_10_percent`: random 0 → due at 27 s; random 1 → due at 33 s
  - `no_refresh_never_scheduled`: `intervalMs: null`, advance 1 h → run never called
  - `pause_on_hidden` / `edit_pauses`: overdue handle → no run while hidden / `setEditing(true)`
  - `resume_runs_overdue_once`: hidden 10 min with a 30 s handle → on visible exactly one run, then a full interval after it finishes
  - `unfocused_pauses_after_a_minute`: blur, 59 s → still runs; 61 s → paused; focus → resumes
  - `short_blur_does_not_pause`: blur 30 s, focus, advance 2 min → keeps running on schedule
  - `starts_paused_when_hidden`
  - `no_overlap` + `one_run_at_a_time`: two overdue handles → one run per tick until the first finishes; a handle still running is not run again
  - `backoff_and_reset`: 30 s handle failing → next due 60 s, then 120 s; success → 30 s
  - `backoff_caps_at_ten_minutes`: 1 min handle failing 5× → 600 s
  - `backoff_never_shortens_long_interval`: 1 h handle failing → stays 1 h
  - `sync_rerun_resets_timer`: handle finished externally at t0+20 s of a 30 s interval → next run ≈ t0+50 s
  - `manual_refresh_runs_now`: `refresh()` while paused → run called
  - `unregister_running_handle_frees_ticker`: A running, unregister A → overdue B runs on the next tick
  - `overlapping_fetches_count_correctly`: started ×2, finished ×2 → running false; an extra finished stays false
  - `dispose_stops_ticking`
- [ ] **Step 2:** Run `npm test -w app -- refresh`. Expect FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run the gates. Expect PASS.
- [ ] **Step 5:** Commit `feat(app): refresh scheduler core`.

### Task 3: Wire it in — Dashboards, WidgetFrame header, docs, demo

**Files:**
- Modify: `app/src/screens/Dashboards.tsx` (create the scheduler, provide `RefreshContext` around the grid, `createEffect(() => s.setEditing(editing()))`, `onCleanup(s.dispose)`), `app/src/components/WidgetFrame.tsx` (handle for runnable leaves, header label + button, `Run` reports fetches), `app/src/styles.css` (`.widget-updated`: muted, small, existing tokens only), `app/src/screens/Home.tsx` (update the stale "until widgets refresh on their own" comment)
- Create: `docs/demos/11-refresh.md`
- Docs: the spec's T-028 *Implementation notes* (this plan's semantics), `SESSIONS.md` D-043 + T-028 status
- Test: `app/src/components/WidgetFrame.test.tsx`, `app/src/screens/Dashboards.test.tsx`

**Interfaces:**
- Consumes: Task 2's `RefreshContext`, `localHandle`, `parseRefresh`, `updatedAgo`, `Scheduler.register/now`.
- Produces:
  - In `WidgetFrame`, for a runnable non-container placement, one handle per frame: `useContext(RefreshContext)?.register(JSON.stringify([slot.dashboardId, slot.path]), parseRefresh(manifest.spec.refresh), rerun) ?? localHandle(rerun)`, with `onCleanup(handle.unregister)`. `rerun` calls the `Run` resource's `refetch`, which `Run` hands up once through an `onRefetch(fn)` prop.
  - `Run` gets a `refresh: RefreshHandle` prop. Its fetcher calls `refresh.started()` before `runPlacement` and `refresh.finished(ok)` in a `finally` (ok = resolved). So the mount run, version bumps and manual refreshes all reset the timer.
  - Header, before Rename/Remove: `<span class="muted widget-updated">` with `updatedAgo(lastRun, now)` once `lastRun` is set (`now` from the scheduler, else `Date.now()`), and a `<button type="button" class="link">Refresh</button>` with `aria-label` "Refresh <heading>", disabled while `running()`. Shown for every runnable leaf, with or without `spec.refresh`. The header's pointerdown handler already exempts buttons from drag.
  - A background refresh that fails shows the existing error state. The next success replaces it.

- [ ] **Step 1:** Write the failing tests:
  - WidgetFrame: `header_shows_updated_and_refresh` (after the first run: "updated just now" + a "Refresh Service Catalog" button); `manual_refresh_reruns` (click → `runPlacement` called twice with the same slot args); `refresh_disabled_while_running` (a pending promise → button disabled); `no_refresh_controls_for_needs_setup`
  - Dashboards with fake timers: `refreshes_on_its_interval` (a placement with `refresh: "30s"` → a second `runPlacement` by 34 s, not at 26 s); `edit_mode_pauses_refresh` (toggle Edit → no extra run over 2 min); `only_one_scheduled_run_at_a_time` (two 30 s placements, first refresh pending → only one extra call); `version_bump_resets_timer` (version +1 at 20 s → no scheduled run at 34 s; one by ~54 s)
- [ ] **Step 2:** Run `npm test -w app`. Expect FAIL.
- [ ] **Step 3:** Implement. Write the spec's implementation notes, D-043 in `SESSIONS.md` (one paragraph: this plan's semantics) and `docs/demos/11-refresh.md` (sync the example repo; k8s-context re-runs every ~30 s and "updated" changes; Edit pauses; hide the window ≥1 min then return → one catch-up run; Refresh button; a failing command widget backs off).
- [ ] **Step 4:** Run the gates. Expect PASS. Then run the demo in the real app (`npm run dev`).
- [ ] **Step 5:** Commit `feat(app): widgets refresh on their own (spec.refresh)` and `docs: D-043 refresh scheduler, demo 11-refresh`.
