# T-013 Pre-configured build — design (short)

Date: 2026-12-11 · Slice 13 · Session S-033 · Status: approved approach (A), doc awaiting approval

## Intent
A platform team hands developers a Pharos "package" that is ready to go: it carries the team's
name and icon and already knows the platform repo, so first launch needs no URL entry. A team
that keeps its own platform repo (own catalog, dashboards, widgets) can still point the app
elsewhere. Unbranded builds behave exactly as today.

## Goals
- Build-time branding folder → one self-contained, signable app with name, window title, app id,
  icon and a built-in repo (`url`, `branch`).
- First launch of a branded build shows a one-click screen naming the built-in repo:
  "**<Product name>** — Your platform team set this app up to use: `<url>` (`<branch>`)
  [Connect]", plus a "Use a different repo…" link that reveals today's URL/branch form.
- Clone errors show exactly as today (same titles, git hint); Connect doubles as retry.
- After disconnect, the one-click screen shows again; if the user had been on another repo,
  the "different repo" form is open and pre-filled with it (today's prefill behaviour).

## Non-goals / anti-goals
- No multiple repos at once (one source at a time stays). No locking users to the built-in repo.
- No zero-click auto-clone (failures on first launch need a visible screen and a button).
- No runtime/MDM config file (option C) — possible later addition.
- Anti-goal: the built-in URL must never travel frontend → backend.

## Approaches
- **A. Baked in at build time (chosen).** Branding folder + one build command; repo compiled in,
  name/title/identifier via `tauri build --config <overlay>`, icons generated with `tauri icon`.
  Self-contained, bad config fails the build, nothing to drift after install.
- B. Bundled resource file read at launch — editing it breaks macOS signing, so it buys nothing
  over A and moves errors to runtime.
- C. One generic build configured per machine (IT/MDM) — can't change name/icon; assumes fleet
  tooling the restart plan doesn't.

## Decided
- **Branding folder** (e.g. `branding/acme/`): `platform.json` (`{ "url": "...", "branch": "main" }`),
  `icon.png` (source image), `tauri.conf.json` overlay with `productName`, window `title` and a
  **required** `identifier` (a brand must never share data with plain Pharos or another brand).
- **Build command**: `npm run build:branded -- branding/acme` validates the folder, generates the icon
  set, and runs `tauri build` with the overlay and the platform config embedded. The same env
  setting works with `npm run dev` for the demo.
- **Embedding**: `src-tauri/build.rs` reads an env var naming the `platform.json`, validates it
  (fails the build if invalid) and embeds it; no env var → no built-in repo.
- **Backend**: a read-only command returns the built-in repo (`url`, `branch`) or null, for display;
  a no-argument command clones it (same path as `add_source`, same errors). The URL never comes
  back from the frontend.
- **Isolation per brand**: the app data dir already follows the identifier; the keyring service
  (today hard-coded `io.pharos.desktop`) must follow the app identifier too.

## Left to the builder
- Env var name, script language (node script under `scripts/`), exact command names.
- Where the built-in-repo type lives (engine vs src-tauri) and how much build.rs validates
  (at least: JSON shape, non-empty url, branch passing the existing branch rules).
- Product name source for the onboarding heading (Tauri config at runtime is fine).
- An example branding folder for the demo (e.g. `branding/example/`, pointing at a local fixture repo).

## Demo (restart plan row 13)
Build/dev with an example branding folder → first launch shows the brand name and the built-in
repo → Connect → dashboards. "Use a different repo…" still connects elsewhere. Unbranded dev run
still shows the URL form.
