# Widget input setup (T-031) — design

Status: approved approach (S-018, 2026-11-30). Decision to log: **D-046**.

## Intent

Platform dashboards should hold only widgets that run for everyone without per-person choices. Some are general, like
service-catalog and announcements. The rest get their inputs from facts already known about the user, like
`{{ user.team }}`. Anything personal that can't be inferred belongs on the user's **own** dashboards, and there the app
should ask for it.

Today a widget input (e.g. `pods.namespace`) gets a value only from the dashboard YAML that places the widget:
- Add widget stores no inputs.
- Settings lists only platform inputs.
- So Pods added to a personal dashboard cannot run. It fails with `MissingValue("inputs.namespace")` at run time
  instead of asking for setup.

The starter pack also hard-codes `namespace: default` on the platform Cluster dashboard, which is the kind of personal
value a platform dashboard shouldn't carry.

Facts about the user come **only from Settings inputs** declared in `pharos.yaml`. The app derives nothing on its own:
no OS login, no git config (user choice). To make those facts available early, onboarding gains an "About you" step.

## Goals

1. **"About you" onboarding step.**
   - It comes right after the first **Approve and apply**. It can't come earlier, because the inputs are known only
     once `pharos.yaml` is read.
   - It asks for the platform's inputs: required ones first, optional ones skippable.
   - Inferred widgets on platform dashboards then run without a detour through Settings.
2. **Per-widget setup on the user's own dashboards (approach A).**
   - A leaf placement whose widget has a required input with no value shows **Needs setup** with the input fields
     **inside the card**. Save it and the widget runs.
   - In edit mode, an **Inputs** link in the card header opens the same fields for any declared input, required or
     optional.
   - Values are stored per placement, so two Pods cards can watch different namespaces.
3. **Starter pack:** Cluster places Pods with `namespace: "{{ user.team }}"` instead of `default`. README guidance:
   platform placements use inferred values only.

## Non-goals

- Overriding values on **platform** dashboards. They stay read-only; **Customize** gives an editable copy.
- Built-in identity facts (`{{ me.login }}`, git email). Rejected: a new data source feeding commands and URLs.
- Passing a composite widget's placement inputs into its children. This is the existing 8a non-goal, unchanged.
- A lint rule that forbids literal values on platform placements. Guidance only for now.
- Asking again in a wizard when a later sync adds new platform inputs. The existing Needs setup state and Settings
  cover that.

## Anti-goals (a failure even if it works)

- A typed value becoming a template, an executable, an arg list or a URL. Values are plain data, like `set_input`
  (D-030).
- Platform dashboards silently drifting per user.
- Any capability or consent change caused by inputs. Capabilities stay derived from `spec.source`.

## Constraints

- **CLAUDE.md security rules.** The frontend sends only:
  - the dashboard id,
  - the placement id,
  - input keys and plain string values.

  The engine validates every key against the stored manifest's `spec.inputs`. Values keep the existing treatment:
  percent-encoded in URLs, and passed as single argv entries to commands, never through a shell.
- **Bindings are generated** (tauri-specta, pinned rc.26): new types and commands derive `specta`.
- **One small migration (005).** Placement values the user types are stored apart from the template values that
  Customize copies. See "Typed values vs copied templates" below.
- In-app dialogs only, no `prompt()`. Existing tokens only (DESIGN.md).

## Approaches considered

- **A — Setup inside the widget card (picked).**
  - Needs setup shows the fields in the card, and edit mode adds an Inputs link that reopens them.
  - It covers every way a widget reaches a dashboard: Add widget, Customize, a later sync adding an input, or a
    widget already there.
  - It mirrors the in-card Needs approval pattern.
- **B — A dialog at Add widget time, plus an Inputs dialog in edit mode.**
  - The prompt comes at the obvious moment.
  - But widgets that arrive by Customize, or gain an input in a sync, need A's state anyway, so B builds two paths.
  - Rejected.

## Design

### Engine (`crates/pharos-engine`)

**Status.**
- `PlacementStatus::NeedsSetup` gains `placement_inputs: Vec<String>`.
- A key goes in it when the widget declares it with `required: true`, it has no `default`, and the placement has no
  value for it (empty counts as no value).
- This applies to user-dashboard placements. On a platform placement the same condition is already the lint error
  `missing-input`, so it can't occur there.
- Precedence is unchanged: NeedsSetup is one status covering user inputs, secrets and placement inputs.
- A widget whose only gap is placement inputs is `NeedsSetup { inputs: [], secrets: [], placement_inputs: [..] }`.

**New command** `set_placement_inputs(dashboard_id: String, placement_id: u32, values: BTreeMap<String, Option<String>>)
-> DashboardView`:
- **Scope:**
  - **User dashboards only.** A platform id is refused, as the other mutating commands refuse it.
  - **Leaf placements only.** Groups and composites are refused.
- **Validation:**
  - Every key must be declared in the widget's stored `spec.inputs`; anything else is refused (`UnknownInput` or
    similar).
  - Values are trimmed. `None` or empty **removes** the key.
  - A value containing `{{` or `}}` is refused (`InvalidValue`), so a typed value can never become a template.
  - For `type: enum` the value must be one of the choices: static `values`, or a catalog `from`/`field` read
    with the same reader as platform inputs (D-029).
  - Length cap: 1 KB per value (builder's call on the exact number).
- **Merge semantics:** keys not in `values` are left untouched. A template value copied by Customize (e.g.
  `acme%2F{{ user.team }}`) survives until the user edits that field.
- **Returns** the fresh dashboard view, like `add_widget` and `remove_widget`.

**Typed values vs copied templates (my call, from the builder check).**
- `placements.inputs` holds **manifest-style text**, which Customize copies from a platform dashboard
  (`acme%2F{{ user.team }}`). In URLs its literal parts are kept and only the `user.*` values in it are
  percent-encoded.
- A value the user **types** is user data, like a Settings input, so it must be percent-encoded **whole** in URLs.
  That way `acme/backend`, `../x` or `?` can't change the path or the query.
- The engine can't tell the two apart in one column. So migration 005 adds
  `placements.typed_inputs TEXT NOT NULL DEFAULT '{}'`:
  - `set_placement_inputs` writes only there.
  - A typed value **wins** over a copied one for the same key.
  - Clearing a typed value falls back to the copied one, if any.
- `Values::get` (Inputs arm) checks `typed_inputs` first and treats that value as user data: encoded in URLs, used
  as is in headers and args, never rendered as a template.
- The edit form shows a copied template as read-only text with **Replace**. Replacing writes a typed value.

**Which missing inputs count (my call).**
- `placement_inputs` lists every declared input that has no typed value, no copied value and no default, **unless**
  it says `required: false` explicitly **and** is used only in command args (D-045 drops those).
- So an input that leaves `required` out also asks for setup instead of failing at run time with `MissingValue`.
  So does an optional one used in a URL or header.
- The same rule computes the status of platform placements too:
  - Lint `missing-input` stays as it is (widening it would break existing repos at sync).
  - A platform placement that ends up in this state shows Needs setup with the text "This dashboard doesn't set
    `<key>`; ask your platform team", and no form.

**Stale values (my call).**
- A typed enum value that is no longer among the choices counts as missing. That applies both to static `values` and
  to catalog `from`/`field`, which use the same reader Settings uses for platform inputs. The card shows Needs setup
  with the old value pre-selected, if still listed, or blank.
- Stored keys the widget no longer declares are ignored at run time and dropped on the next save. The form doesn't
  show them.

**Run.** No change. `Values::get` already reads `placement.inputs` and renders `user.*` templates inside them.
D-045's drop rule still applies to optional widget inputs with no value.

### App (`app/src`)

**Shared input field.**
- Extract `InputField` from `screens/Settings.tsx` into `components/InputField.tsx`: label, text or select, required
  marker, `aria-required`, a save-on-commit pattern.
- Settings, the About you step and the card form all use it.
- The card form batches its fields and saves them with one call to `set_placement_inputs`.

**Card.**
- In `WidgetFrame`, `NeedsSetup` with non-empty `placement_inputs` on an editable placement shows a form for the
  widget's declared inputs, required ones first, with **Save**.
- On success the dashboards refetch, and the widget becomes Runnable and runs.
- If user inputs or secrets are missing too, the existing "Needs … · Open Settings" lines show under the form.
- On a non-editable placement, which can't happen per lint, it falls back to today's text.
- In edit mode, a leaf user placement whose widget declares any input gets an **Inputs** header link, next to Rename
  and Remove. It toggles the same form inline and sends only the fields that changed.
- A template value (from Customize) shows as text and can be replaced. If it's left alone, it isn't sent.

**About you.**
- After the **first** Approve and apply (`neverSynced` → synced in `Home`), the main area shows an "About you" panel
  before the dashboards.
- It holds the platform's inputs (required first) and secrets, using the Settings components.
- **Continue** goes to the landing dashboard at any time. Unfilled required inputs simply leave their widgets in
  Needs setup.
- It shows once per connection (state in `Home`, not persisted). Disconnect and reconnect shows it again.
- If the platform declares no inputs and no secrets, the step is skipped (my call).
- Secrets are included because the GitLab widgets need a token to run. That's my call; the user may drop it.

### Starter pack and docs

- `examples/platform-repo/dashboards/cluster.yaml`: pods `namespace: "{{ user.team }}"`.
- README: a short "Inputs: who provides them" section covering:
  - platform inputs (Settings / About you);
  - placement inputs on platform dashboards (inferred only: literal or `{{ user.* }}`);
  - placement inputs on your own dashboards (asked in the card).
- Demo script `docs/demos/12-widget-inputs.md`:
  - first run with About you;
  - Pods added to a personal dashboard → in-card setup → runs;
  - a second Pods card with another namespace;
  - Inputs in edit mode;
  - a template value from Customize.

## Tests (outline; builder fills in names)

- **Engine:**
  - NeedsSetup lists missing placement inputs: required, `required` left out, and optional-but-used-in-a-URL. An
    optional input used only in a command arg is not listed.
  - A typed value is percent-encoded whole in a URL (`acme/backend` → `acme%2Fbackend`). A copied template keeps its
    literal text. A typed value overrides a copied one, and clearing it falls back.
  - A stale typed enum value counts as missing.
  - `set_placement_inputs` clears the status and the run uses the value.
  - Refusals: platform dashboard, group, unknown key, `{{`, an enum value not in the choices.
  - Untouched keys survive, and an empty value removes its key.
  - Two placements of one widget keep separate values.
- **App (vitest):**
  - The card form appears only for editable Needs setup with placement inputs.
  - Save calls the command with only the changed keys.
  - The Inputs link appears only in edit mode on declared-input leaves.
  - About you appears after the first apply and not after later syncs. Continue navigates.
  - Settings still works with the extracted `InputField`.

## Left to the builder

- Copy, layout and spacing within DESIGN.md tokens.
- Error kinds and messages (reuse `InvalidValue` and `UnknownInput`-style kinds where they exist).
- The exact value length cap.
- Whether About you is a route or a state in `Home`.
