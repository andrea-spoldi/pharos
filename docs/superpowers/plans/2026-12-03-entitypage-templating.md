# T-036a EntityPage kind and entity templating Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add the `EntityPage` manifest kind with its lint, and the `entity`/`annotations` template namespaces, so that a widget can run for one catalog entity without catalog text ever widening what it may touch.

**Architecture:** `pharos-manifest` learns the new namespaces (parsing and lint) and the new kind (loading and lint). `pharos-engine` gains an optional entity context in its template `Values`. Each landing place applies its own escaping: URL encoding, a leading-`-` refusal in args, glob escaping. `run_placement`'s body becomes a shared `run_leaf` that the new `run_widget_for_entity` also calls. No IPC, no UI.

**Tech Stack:** Rust (serde_yaml_ng, globset, insta), the existing engine test fixtures.

**Spec:** `docs/superpowers/specs/2026-12-03-entitypage-templating-design.md` (parent: `docs/superpowers/specs/2026-12-01-catalog-entity-pages-design.md`).

## Global Constraints

- `pharos-manifest` and `pharos-engine` must not depend on Tauri.
- Catalog values never reach a URL's scheme or host, a command's executable, a file `path`, or `permissions.hosts`. Approved capabilities stay derived from literal manifest text only, so `capabilities.rs` is unchanged.
- Entity fields are exactly `name`, `namespace`, `kind`, `ref`, `title`, `owner`, `system`, `lifecycle`, `type`. `owner` and `system` are full refs (`group:default/payments-team`).
- For `annotations.<key>`, only the first dot separates the namespace. The key is non-empty and uses `[A-Za-z0-9._/-]`.
- Glob values: escaped with `globset::escape`. Refused if empty, containing `/` or `\`, or equal to `.`/`..`.
- Arg rule: if an arg's text before its first `{{` is empty, its first reference is `entity.*`/`annotations.*`, and that value starts with `-`, the run fails with `InvalidValue`. The reason is `a catalog value can't start a command argument with "-"`.
- Without an entity context, both namespaces fail with `EngineError::EntityOnly(name)`: "`{{ {name} }}` is only available on entity pages". In the Tauri ErrorKind mapping it becomes `NotRunnable`, so there's no new ErrorKind and no bindings change.
- Gates: `cargo fmt --all --check`; `cargo clippy --all-targets -- -D warnings`; `cargo test`; `npm run typecheck -w app`; `npm test -w app`; `git diff --exit-code app/src/bindings.ts`; `cargo run -q -p pharos-cli -- lint examples/platform-repo` prints `12 widgets, 3 dashboards, 11 catalog files: 0 errors, 0 warnings`.
- Stage explicit paths only (never `git add` a whole directory).

## Review Focus

1. **An annotation value that itself contains `{{ secrets.TOKEN }}`** must be sent literally (percent-encoded), never re-rendered. Test `annotation_values_are_never_rendered`, Task 3.
2. **A container whose child uses `entity.*`, placed on a dashboard,** gets the `entity-template-on-dashboard` warning, not just direct placements. Fixture `entity-templates`, Task 1.
3. **A missing annotation** gives `MissingValue`, not an empty segment in the request. Test `missing_annotation_is_missing_value`, Task 3.
4. **Non-ASCII catalog values** are UTF-8 percent-encoded in URLs. Covered by `catalog_values_stay_in_their_url_part` (`é`), Task 3.
5. **A widget with no source or a container** passed to `run_widget_for_entity` gives the same `NotALeaf`/`NoDataSource` errors as a placement. Test `run_widget_for_entity_rejects_containers_and_static`, Task 3.

---

### Task 1: Template namespaces and where they may appear (manifest lint + engine compile)

**Files:**
- Modify: `crates/pharos-manifest/src/template.rs`, `crates/pharos-manifest/src/validate.rs`, `crates/pharos-manifest/src/lib.rs` (re-export `ENTITY_FIELDS`)
- Modify: `crates/pharos-engine/src/lib.rs` (exhaustive matches; `EntityOnly`), `src-tauri/src/commands.rs` (map `EntityOnly` → `NotRunnable`, plus a row in the mapping test)
- Create: fixture `crates/pharos-manifest/tests/fixtures/entity-templates/` + snapshot; register it in `tests/lint.rs`'s `fixture!` list

**Interfaces:**
- Produces:
  - `Namespace::Entity`, `Namespace::Annotations`;
  - `pub const ENTITY_FIELDS: [&str; 9]` in template.rs;
  - `EngineError::EntityOnly(String)`;
  - `pub(crate) fn uses_entity(widget: &WidgetSpec) -> bool` in validate.rs: true when url, a header, an arg or the glob references either namespace.

- [ ] **Step 1: Failing unit tests in template.rs**
  - `parses_entity_and_annotation_refs`:
    - `refs("{{ entity.name }}/{{ annotations.gitlab.com/project-id }}")` → `[Entity "name", Annotations "gitlab.com/project-id"]`;
    - `refs("{{ annotations. }}")` → `Malformed("annotations.")`;
    - `refs("{{ annotations.a b }}")` → `Malformed`;
    - `refs("{{ user.a.b }}")` is still `Malformed`.
  - `entity_key_is_a_plain_key`: `refs("{{ entity.a/b }}")` → `Malformed`.
  - The `UnknownNamespace` message lists `user, inputs, secrets, entity or annotations`.
- [ ] **Step 2:** `cargo test -p pharos-manifest template` → FAIL (no variants).
- [ ] **Step 3: Implement the parsing and keep the workspace compiling.** Annotations keys use an `is_annotation_key`; other namespaces keep `is_key`.
  - Engine `Values::get`: both new namespaces → `Err(EntityOnly(ref_name(r)))` (Task 3 adds the context).
  - `render_arg`'s `is_optional`: false.
  - `ref_name`: `"entity"`/`"annotations"`.
  - `dashboard::placement_status` and any other match: new namespaces never make a placement NeedsSetup.
  - Tauri: `EntityOnly(_)` → `ErrorKind::NotRunnable`.
- [ ] **Step 4:** `cargo test -p pharos-manifest template` → PASS.
- [ ] **Step 5: Fixture `entity-templates`.** A platform with one input `team`; widgets:
  - `ok-http`: url `https://gitlab.example/api/{{ annotations.gitlab.com/project-id }}?n={{ entity.name }}`, header `X-Owner: "{{ entity.owner }}"`. No diagnostics.
  - `ok-cmd`: executable `kubectl`, args `[get, pods, "-l", "app={{ annotations.backstage.io/kubernetes-id }}"]`. No diagnostics.
  - `ok-glob`: `path: ../../docs/`, `glob: "{{ entity.name }}.md"` (create `docs/`). No diagnostics.
  - `bad-field`: url `https://h.example/{{ entity.colour }}` → error `unknown-entity-field` at `spec.source.url`, "`entity.colour` is not an entity field (name, namespace, kind, ref, title, owner, system, lifecycle, type)".
  - `bad-host`: url `https://{{ entity.name }}.example/x` → `invalid-url` (existing "scheme and host must be literal").
  - `bad-exec`: executable `{{ entity.name }}` → `invalid-executable` (existing).
  - `bad-path`: file `path: "../../docs/{{ entity.name }}.md"` → `template-not-allowed` (existing).
  - `bad-glob`: glob `"{{ user.team }}*.md"` → `template-not-allowed` at `spec.source.glob`: "only `entity.*` and `annotations.*` can be used in a glob". Check glob syntax with `template::substitute(glob, "x")`.
  - `wrapper`: a container with child `ok-http`.
  - Dashboard `d`, placing `ok-http`, `wrapper` and `plain` (no templates). Gives warnings `entity-template-on-dashboard` at `spec.widgets[0].widget` and `[1].widget`: "widget `ok-http` uses `entity.*`/`annotations.*`, which only have values on entity pages". The container check walks children transitively, guarding against cycles.
  - The same dashboard sets placement input `x: "{{ entity.name }}"` on `plain` (declare input `x` on `plain`) → error `template-not-allowed`: "`entity.*` and `annotations.*` are only available inside widgets".
- [ ] **Step 6:** `cargo test -p pharos-manifest --test lint entity_templates` → FAIL (no snapshot / missing rules).
- [ ] **Step 7: Implement the rules.**
  - `Scope` gains `allow_entity: bool`: true for widget url, headers and args; false for dashboard inputs.
  - Glob gets its own check.
  - Field names are checked against `ENTITY_FIELDS`.
  - The dashboard warning uses `uses_entity` over the widgets map.
- [ ] **Step 8:** `INSTA_UPDATE=always cargo test -p pharos-manifest`, then review the new snapshot. It must contain exactly the diagnostics listed in Step 5, and other snapshots must be unchanged (`git diff --stat crates/pharos-manifest/tests/snapshots` shows only the new file).
- [ ] **Step 9:** Run `cargo test` (whole workspace) → PASS. The example lint stays clean.
- [ ] **Step 10: Commit** `feat(manifest): entity and annotations template namespaces with lint`, staging the files above by path.

### Task 2: EntityPage kind, discovery, lint, summary

**Files:**
- Modify: `crates/pharos-manifest/src/kinds.rs`, `load.rs` (`Repo.entity_pages`), `validate.rs`, `lib.rs` (`Summary.entity_pages`), `crates/pharos-cli/src/main.rs` (`render_text`)
- Create: fixture `crates/pharos-manifest/tests/fixtures/entity-pages/` + snapshot; a CLI test if `crates/pharos-cli/tests` covers `lint` text (follow its pattern)

**Interfaces:**
- Produces, all deriving serde and specta like the other kinds, with `deny_unknown_fields`:
  - `pub type EntityPage = Manifest<EntityPageSpec>`;
  - `EntityPageSpec { #[serde(rename = "for")] target: EntityPageTarget, sections: Vec<Section>, presets: Vec<Preset> }` (the lists default to empty);
  - `EntityPageTarget { kind: String, #[serde(rename = "type")] spec_type: Option<String> }`;
  - `Section { id, title, group: Option<String>, description: Option<String>, widget, width: u32 (default 12), when: Option<SectionWhen>, default: SectionDefault }`;
  - `SectionWhen { annotation: String }`;
  - `enum SectionDefault { On, #[default] Off }` (lowercase);
  - `Preset { id, title, description: Option<String>, sections: Vec<String> }`;
  - `PlatformSpec.entity_pages: String`, `#[serde(rename = "entityPages", default = "default_entity_pages_dir")]` = `"entity-pages/"`;
  - `Repo.entity_pages: Vec<Loaded<EntityPage>>` (top-level `*.yaml`/`*.yml`, sorted, `load_manifest(.., "EntityPage", ..)`);
  - `Summary.entity_pages: usize`.

- [ ] **Step 1: Failing test `entity_page_parses`** in kinds.rs. It parses the parent spec's example YAML (`default: on`, `width: 7`, `when`, 3 presets). Assertions:
  - `sections[0].default == SectionDefault::On`;
  - a section without `width` → 12, without `default` → `Off`;
  - an unknown key → error.
- [ ] **Step 2:** `cargo test -p pharos-manifest entity_page_parses` → FAIL. Then implement kinds.rs → PASS.
- [ ] **Step 3: Fixture `entity-pages`.** Pages and their expected diagnostics:
  - `good.yaml`: `for: {kind: Component}`, sections `a` (widget `w`, width 7, `when.annotation: x/y`, default on) and `b`; preset `p` → `[a]`. No diagnostics.
  - `typed.yaml`: `for: {kind: Component, type: service}`. No diagnostics; it coexists with `good`.
  - `dup-target.yaml`: `for: {kind: component}` (kind compared case-insensitively) → `duplicate-entity-page` at `spec.for`: "another entity page (`good.yaml`) is already for Component".
  - `bad.yaml`, one error each:
    - section id repeated → `duplicate-section` at `spec.sections[1].id`;
    - preset id repeated → `duplicate-preset`;
    - preset naming `zzz` → `unknown-section` at `spec.presets[0].sections[0]`;
    - section widget `nope` → `unknown-widget`;
    - width 0 and width 13 → `invalid-width` ("width must be 1 to 12");
    - `when: {annotation: ""}` → `empty-annotation`;
    - `for: {kind: Thing}` → `unknown-entity-kind` (catalog kinds via `EntityKind::ALL`, any case).
  - Page names unique and DNS labels: reuse `check_unique(.., "entity page")`; a second page `metadata.name: good` → `duplicate-name`.
  - `pharos.yaml` leaves `entityPages` at its default.
- [ ] **Step 4:** `cargo test -p pharos-manifest --test lint entity_pages` → FAIL. Implement loading and `validate_entity_pages(repo, &widgets, out)` → PASS after `INSTA_UPDATE=always` and review. Only the new snapshot is added.
- [ ] **Step 5: Summary and CLI.** `render_text` inserts `, N entity page(s)` after the catalog files only when `entity_pages > 0`.
  - Test: the `entity-pages` fixture's CLI text contains `4 entity pages` (or the fixture's count).
  - `cargo run -q -p pharos-cli -- lint examples/platform-repo` is still exactly `12 widgets, 3 dashboards, 11 catalog files: 0 errors, 0 warnings`.
  - JSON gains `summary.entity_pages`. Update any JSON snapshot it touches, after review.
- [ ] **Step 6:** `cargo test` → PASS.
- [ ] **Step 7: Commit** `feat(manifest): EntityPage kind with discovery and lint`.

### Task 3: Entity context at runtime and `run_widget_for_entity`

**Files:**
- Modify: `crates/pharos-engine/src/lib.rs` (`Values`, `run_leaf`, `run_widget_for_entity`), `crates/pharos-engine/src/run.rs` (glob value escaping), `crates/pharos-engine/src/catalog.rs` (`EntityContext`)
- Create: `crates/pharos-engine/tests/entity_templates.rs`

**Interfaces:**
- Consumes: Task 1's namespaces and `EntityOnly`.
- Produces:
  - `pub(crate) struct EntityContext { fields: BTreeMap<&'static str, String>, annotations: BTreeMap<String, String> }`, with `impl From<&EntityDetail>`. Absent optional fields are left out.
  - `Values.entity: Option<&EntityContext>`.
  - `fn run_leaf(&self, source: &Source, placement: &Placement, typed: &BTreeMap<String, String>, entity: Option<&EntityContext>) -> Result<WidgetData>`: everything `run_placement` did after `resolve_path`.
  - `pub fn run_widget_for_entity(&self, widget: &str, entity_ref: &str) -> Result<WidgetData>`:
    - bad ref → `BadRef`; unknown → `UnknownEntity`;
    - placement = `Placement { widget, x: 0, y: 0, w: GRID_COLUMNS, h: 1, inputs: empty }`, typed empty.
    - Doc comment: building block for T-036b's `run_entity_section`; never exposed over IPC directly.
  - `pub(crate) fn glob_value(v: &str) -> Result<String, &'static str>` in run.rs.

- [ ] **Step 1: Failing tests in `tests/entity_templates.rs`.**
  - **Fixture:** `Fixture::new()` plus `catalog/odd.yaml`, a Component `odd` (owner `payments-team`, lifecycle, type) with annotations:
    - `t/dots: ../x`, `t/query: a?b=c`, `t/pct: "%2F"`, `t/utf: é`;
    - `t/passwd: ../../etc/passwd`, `t/flag: --kubeconfig=/tmp/x`, `t/star: "*"`;
    - `t/tpl: "{{ secrets.GITLAB_TOKEN }}"`.

    Also `docs/odd.md` (text `odd docs`), `docs/other.md`, and the widgets below. Approve as the other fixture tests do.
  - `catalog_values_stay_in_their_url_part`: an http widget against `serve(..)` (copy the helper from `tests/http.rs` into this file). The url is `{origin}/p/{{ annotations.t/dots }}/{{ annotations.t/utf }}?q={{ annotations.t/query }}&r={{ annotations.t/pct }}&o={{ entity.owner }}`. The request line starts `GET /p/..%2Fx/%C3%A9?q=a%3Fb%3Dc&r=%252F&o=group%3Adefault%2Fpayments-team `.
  - `annotation_values_are_never_rendered`: url `{origin}/t/{{ annotations.t/tpl }}` → the path is `/t/%7B%7B%20secrets.GITLAB_TOKEN%20%7D%7D`, and the request contains no secret value.
  - `missing_annotation_is_missing_value`: `{{ annotations.t/none }}` → `EngineError::MissingValue("annotations.t/none")`, and no request is sent.
  - `glob_reads_only_the_entitys_file`: `path: ../../docs/`, `glob: "{{ entity.name }}.md"` → exactly one row, whose `value` is `odd docs`.
  - `glob_refuses_path_like_values`:
    - glob `{{ annotations.t/passwd }}` → `InvalidValue { key: "annotations.t/passwd", .. }`;
    - glob `{{ annotations.t/star }}.md` → `Ok` with zero rows (escaped, so it matches no file).
  - `entity_names_cannot_carry_paths`: a catalog file with `metadata.name: "../../etc/passwd"` is not indexed; `run_widget_for_entity("ok-glob", "component:default/../../etc/passwd")` → `BadRef` or `UnknownEntity`.
  - `catalog_value_cannot_start_an_arg`: `echo` with args `["{{ annotations.t/flag }}"]` → `InvalidValue` whose reason contains `can't start a command argument`. Args `["--x={{ annotations.t/flag }}", "{{ entity.name }}"]` → Ok, and the output row is `--x=--kubeconfig=/tmp/x odd`.
  - `dashboard_placement_of_entity_widget_is_entity_only`: a `local` dashboard placing the http widget; `run_placement` → `EntityOnly("annotations.t/dots")` (or the first ref in the url).
  - `run_widget_for_entity_rejects_containers_and_static`: a container → `NotALeaf`; a static markdown widget → `NoDataSource`; unknown widget → `UnknownWidget`; ref `nope` → `BadRef`; `component:default/ghost` → `UnknownEntity`.
  - `unapproved_entity_widget_needs_approval`: a new entity widget synced without approval (pattern from `tests/run.rs` `unapproved_engine`) → `NeedsApproval`.
- [ ] **Step 2:** `cargo test -p pharos-engine --test entity_templates` → FAIL (no `run_widget_for_entity`).
- [ ] **Step 3: Implement.**
  - `run_placement` = `resolve_path` + `run_leaf(.., None)`.
  - `Values::get` for entity/annotations: context `None` → `EntityOnly`; a missing or empty value → `MissingValue`; otherwise the same `escape` as user values (URL encoding and the dot-segment refusal when `encode`).
  - File branch: render `glob` with a resolver that allows only entity/annotations values passed through `glob_value`. Any other namespace, or a refusal, → `InvalidValue { key: ref_name, reason }`.
  - `render_arg` applies the leading-`-` rule from Global Constraints.
- [ ] **Step 4:** `cargo test -p pharos-engine --test entity_templates` → PASS. Then `cargo test -p pharos-engine` → PASS (placements unchanged).
- [ ] **Step 5: Unit test `glob_value_escapes_and_refuses`** in run.rs:
  - `"odd"` → `"odd"`;
  - `"a*b"` → `globset::escape("a*b")`;
  - `""`, `"."`, `".."`, `"a/b"`, `"a\\b"` → `Err`.

  Write it first, see it fail if `glob_value` is still missing, then implement.
- [ ] **Step 6:** Run all the gates from Global Constraints → all green, bindings unchanged.
- [ ] **Step 7: Commit** `feat(engine): entity context for widget runs (run_widget_for_entity)`.
