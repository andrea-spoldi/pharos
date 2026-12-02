# Catalog model, lint and CLI (T-033a, D-047) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `pharos-manifest` reads Backstage catalog descriptors from the platform repo, normalises references, computes relations both ways, lints the catalog, and `pharos catalog ls/show` prints it. No database and no app changes.

**Architecture:** A new `catalog` module in `pharos-manifest`:
- `refs.rs`: entity references.
- `entity.rs`: parsing documents into `Entity`.
- `relations.rs`: computing relations.
- `lint.rs`: the catalog rules.

`load()` discovers catalog files under `spec.catalog.path` and fills `Repo.catalog`; `lint()` runs the catalog rules. The CLI gains a `catalog` subcommand that reads the same `Repo`.

**Tech Stack:** Rust (serde_yaml_ng multi-document, insta snapshots, clap).

**Spec:** `docs/superpowers/specs/2026-12-01-catalog-entity-pages-design.md`, section *T-032 — Catalog model, index, lint, CLI*. Here that is T-033a; the index and IPC are T-033b.

## Global Constraints

- `pharos-manifest` stays Tauri-free and gains no new dependencies (`serde_yaml_ng` already handles multi-document YAML).
- Format: `apiVersion: backstage.io/v1alpha1`, and also accept `backstage.io/v1beta1`.
  - Indexed kinds: `Component`, `API`, `System`, `Domain`, `Group`, `User`, `Resource`.
  - `Location` and `Template` produce a lint *warning*, "not supported, ignored".
  - A document with any other `apiVersion` is **skipped silently**, so plain data files that widgets read keep working.
- Discovery root: `spec.catalog.path` in `pharos.yaml`, default `catalog/`. Every `*.yaml` / `*.yml` under it is read, multi-document (`---`) included.
- Limits: 1 MB per file and 5,000 entities per repo. Going over either is a lint error; an oversize file is not parsed.
- Every new lint error or warning is a structured diagnostic (file, path, message) with a fixture test.
- Existing behaviour stays:
  - a document that isn't a mapping with `apiVersion`, `kind` and `metadata.name` is still `catalog-shape`;
  - the `catalog` fixture snapshot is unchanged except for any new findings;
  - `example_repo_is_clean` stays clean.
- Gates: `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (bindings must not drift: this task adds no `specta` types to IPC), `cargo run -p pharos-cli -- lint examples/platform-repo` clean.

## Review Focus

1. **Refs in other spellings:** mixed case (`Group:Default/Payments-Team`), an explicit namespace, or a `user:` owner all normalise and resolve. Test in Task 1 (`normalisation_table`).
2. **A file mixing Backstage and non-Backstage documents** indexes the Backstage ones and silently skips the rest. Test in Task 2 (`mixed_documents_in_one_file`).
3. **A catalog file symlinked out of the repo** is an error and is not read. A symlink inside the repo is fine. Test in Task 2 (`symlink_out_of_repo_is_an_error`, `symlink_inside_repo_is_read`).
4. **The same entity in two files:** the error names both files. Test in Task 3 (`duplicate_ref_names_both_files`).
5. **A ref that can't be parsed** (`dependsOn: [payments]` with no kind, or `owner: ""`) is an error, not a panic or a silent drop. Test in Task 1 (`invalid_refs`) and Task 3 (`depends_on_needs_a_kind`).

---

### Task 1: Entity references

**Files:**
- Create: `crates/pharos-manifest/src/catalog/mod.rs` (module root, re-exports), `crates/pharos-manifest/src/catalog/refs.rs`
- Modify: `crates/pharos-manifest/src/lib.rs` (`pub mod catalog;`)
- Test: unit tests in `refs.rs`

**Interfaces:**
- Produces:
  - `pub enum EntityKind { Component, Api, System, Domain, Group, User, Resource }`
    - `Display` / `FromStr` use lowercase (`"api"`), case-insensitive on input.
    - `EntityKind::from_kind_field(&str)` maps the document's `kind` (`"API"` → `Api`); `Location`, `Template` and unknown kinds give `None`.
  - `#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)] pub struct EntityRef { pub kind: EntityKind, pub namespace: String, pub name: String }`
    - `Display` prints `kind:namespace/name`, all lowercase.
    - `FromStr` parses that full form.
  - `pub enum RefError { Empty, MissingKind, UnknownKind(String), Malformed(String) }` (thiserror, human messages).
  - `pub fn parse_ref(raw: &str, default_kind: Option<EntityKind>, default_namespace: &str) -> Result<EntityRef, RefError>`
    - Accepts `[kind:][namespace/]name` and lowercases every part.
    - Namespace defaults to `default_namespace`. Kind defaults to `default_kind`, or gives `MissingKind` when that is `None`.
  - `pub fn field_default_kind(field: &str) -> Option<EntityKind>`, the per-field table:
    - `owner`→Group, `system`→System, `domain`→Domain;
    - `providesApis`/`consumesApis`→Api;
    - `memberOf`/`parent`/`children`→Group;
    - `subcomponentOf`→Component;
    - `dependsOn`→None.

- [ ] **Step 1:** Write the failing tests:
  - `normalisation_table`: one row per field in the table, plus these cases:
    - `Group:Default/Payments-Team` → `group:default/payments-team`
    - `payments-team` for `owner` → `group:default/payments-team`
    - `user:jane` for `owner` → `user:default/jane`
    - `ops/db` for `system` → `system:ops/db`
    - `resource:postgres-payments` for `dependsOn` → `resource:default/postgres-payments`
  - `invalid_refs`:
    - `""` → `Empty`
    - `payments` for `dependsOn` → `MissingKind`
    - `widget:x` → `UnknownKind`
    - `a:b:c`, `a/b/c`, `group:` and `:x` → `Malformed`
  - `display_round_trips`: `parse(ref.to_string())` gives back the same ref.
- [ ] **Step 2:** Run `cargo test -p pharos-manifest catalog::refs`. Expect FAIL (compile).
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run the gates. Expect PASS.
- [ ] **Step 5:** Commit `feat(manifest): catalog entity references`.

### Task 2: Discovery, parsing and relations

**Files:**
- Create: `crates/pharos-manifest/src/catalog/entity.rs`, `crates/pharos-manifest/src/catalog/relations.rs`
- Modify:
  - `crates/pharos-manifest/src/kinds.rs`: `PlatformSpec.catalog: CatalogSettings { path: String }`, `#[serde(default)]`, path default `"catalog/"`, `deny_unknown_fields`.
  - `crates/pharos-manifest/src/load.rs`: discovery from `spec.catalog.path` via `discovery_root` (`CATALOG_DIR` stays as the default); `Repo.catalog: Catalog`; `check_catalog_entry` becomes per-document.
- Test: `crates/pharos-manifest/tests/catalog.rs` (tempdir repos, like `support_diags` in `tests/lint.rs`), unit tests in `relations.rs`

**Interfaces:**
- Consumes: Task 1's `EntityRef`, `parse_ref`, `field_default_kind`, `EntityKind`.
- Produces:
  - `pub struct EntityLink { pub url: String, pub title: Option<String> }`
  - `pub struct Entity` with these fields:
    - `pub entity_ref: EntityRef`
    - `pub file: String` (repo-relative)
    - `pub title: Option<String>`, `pub description: Option<String>`
    - `pub spec_type: Option<String>`, `pub lifecycle: Option<String>`
    - `pub tags: Vec<String>`, `pub annotations: BTreeMap<String, String>`, `pub links: Vec<EntityLink>`
    - `pub refs: Vec<(String /* field */, String /* raw */)>`: the raw values of `owner`, `system`, `domain`, `subcomponentOf`, `memberOf`, `parent`, `children`, `dependsOn`, `providesApis` and `consumesApis` as written
    - `pub document: serde_json::Value` (the whole document)
  - Accessors `owner() -> Option<EntityRef>` and `system() -> Option<EntityRef>`, using the field defaults.
  - `pub enum RelationType { OwnedBy, OwnerOf, PartOf, HasPart, DependsOn, DependencyOf, ProvidesApi, ApiProvidedBy, ConsumesApi, ApiConsumedBy, MemberOf, HasMember, ChildOf, ParentOf }`, serialised camelCase (`ownedBy`).
  - `pub struct Relation { pub source: EntityRef, pub kind: RelationType, pub target: EntityRef }`
  - `pub struct Catalog`:
    - `pub entities: Vec<Entity>` (sorted by ref)
    - `pub relations: Vec<Relation>` (deduplicated, sorted)
    - `pub fn get(&self, r: &EntityRef) -> Option<&Entity>`
    - `pub fn relations_of(&self, r: &EntityRef) -> Vec<&Relation>`: those whose `source` is `r`; both directions are stored, so this covers everything
  - `pub(crate) fn compute_relations(entities: &[Entity]) -> Vec<Relation>`. Each pair is emitted in both directions, including when the target isn't in the catalog:
    - `owner` → `OwnedBy` / `OwnerOf`
    - `system`, `domain`, `subcomponentOf` → `PartOf` / `HasPart`
    - `dependsOn` → `DependsOn` / `DependencyOf`
    - `providesApis` → `ProvidesApi` / `ApiProvidedBy`
    - `consumesApis` → `ConsumesApi` / `ApiConsumedBy`
    - `memberOf` → `MemberOf` / `HasMember`
    - Group `parent` → `ChildOf` / `ParentOf`; Group `children` → `ParentOf` / `ChildOf`
  - Refs that fail to parse are left out of the relations (Task 3 reports them).
- Loading rules:
  - Over 1 MB → `catalog-too-large` (error), and the file is skipped.
  - A file whose canonical path is outside the repo root → `catalog-symlink-escape` (error), not read. This folds in T-015.
  - Each document: Backstage `apiVersion` + supported kind → `Entity`; Backstage + `Location` or `Template` → `catalog-unsupported-kind` (warning); other `apiVersion` → skipped; missing envelope → `catalog-shape`, as today.
  - `metadata.namespace` defaults to `default`.

- [ ] **Step 1:** Write the failing tests in `tests/catalog.rs`:
  - `reads_backstage_documents`: a Component with `metadata.links`, `tags`, `annotations` and `spec.type`/`lifecycle`/`owner` → one entity with those fields and ref `component:default/payment-service`.
  - `multi_document_file`: three documents separated by `---` → three entities, all with the same `file`.
  - `mixed_documents_in_one_file`: a Backstage document plus a `catalog.acme.dev/v1` document → one entity and no diagnostics.
  - `custom_catalog_path`: `spec.catalog.path: services/` discovers there, and `catalog/` is then ignored.
  - `location_and_template_warn`.
  - `oversize_file_is_an_error_and_skipped` (1 MB + 1 byte).
  - `symlink_out_of_repo_is_an_error`: a file symlinked to a temp file outside the repo → `catalog-symlink-escape`, and its contents never appear.
  - `symlink_inside_repo_is_read`.
  - Relations (unit tests in `relations.rs`):
    - `relations_both_ways`: owner, system, dependsOn and providesApis each produce both directions.
    - `group_parent_and_children`.
    - `dangling_target_still_related`.
    - `duplicates_removed`.
- [ ] **Step 2:** Run `cargo test -p pharos-manifest --test catalog`. Expect FAIL.
- [ ] **Step 3:** Implement. Parse multi-document YAML with `serde_yaml_ng::Deserializer::from_str(text)`, iterating over the documents.
- [ ] **Step 4:** Run the gates. The `catalog` fixture snapshot must be unchanged and `example_repo_is_clean` still clean. Expect PASS.
- [ ] **Step 5:** Commit `feat(manifest): read Backstage catalog descriptors and relations`.

### Task 3: Catalog lint

**Files:**
- Create: `crates/pharos-manifest/src/catalog/lint.rs`
- Modify: `crates/pharos-manifest/src/validate.rs` (call the catalog rules from `validate`), `crates/pharos-manifest/tests/lint.rs` (register the fixture)
- Create fixture: `crates/pharos-manifest/tests/fixtures/backstage/` (a `pharos.yaml` plus `catalog/*.yaml` with one of each mistake) and its insta snapshot

**Interfaces:**
- Consumes: Task 2's `Catalog`, `Entity.refs`, `Entity.file`.
- Produces: `pub(crate) fn lint_catalog(catalog: &Catalog, out: &mut Vec<Diagnostic>)`. Every diagnostic is on the entity's file, with a path such as `spec.owner` or `spec.dependsOn[1]`:
  - `catalog-missing-field` (error), required fields per kind:
    - Component: `spec.type`, `spec.lifecycle`, `spec.owner`
    - API: `spec.type`, `spec.lifecycle`, `spec.owner`, `spec.definition`
    - System: `spec.owner`
    - Domain: `spec.owner`
    - Resource: `spec.type`, `spec.owner`
    - Group: `spec.type`, `spec.children` (may be an empty list)
    - User: `spec.memberOf` (may be an empty list)
  - `catalog-duplicate` (error) on the second occurrence: "`<ref>` is also defined in `<first file>`".
  - `catalog-invalid-ref` (error): any ref that fails to parse, with the `RefError` message.
  - `catalog-dangling-ref` (error) for `owner`, `system`, `domain`, `memberOf`, `parent` and `subcomponentOf` when the target isn't in the catalog: "`<ref>` is not in the catalog".
  - `catalog-external-ref` (warning) for the same condition on `dependsOn`, `providesApis` and `consumesApis`.
  - `catalog-too-many` (error), once, on `pharos.yaml`, when there are more than 5,000 entities.
  - `children` is not checked for dangling refs (a group's children may live in another repo). That's my call: the spec lists `parent` but not `children`.

- [ ] **Step 1:** Write the fixture and the failing tests:
  - `lint.rs` `fixture!` entry `backstage => "backstage"`. Its snapshot must show one of each code, and a clean entity that produces nothing.
  - Unit tests in `catalog/lint.rs`:
    - `duplicate_ref_names_both_files`
    - `depends_on_needs_a_kind`
    - `too_many_entities` (5,001 generated in memory)
    - `dangling_owner_is_an_error_external_dependency_a_warning`
- [ ] **Step 2:** Run `cargo test -p pharos-manifest`. Expect FAIL.
- [ ] **Step 3:** Implement, then `INSTA_UPDATE=always cargo test -p pharos-manifest` and review the new snapshot. Only the new `lint__backstage.snap` should be added.
- [ ] **Step 4:** Run the gates. Expect PASS.
- [ ] **Step 5:** Commit `feat(manifest): catalog lint rules`.

### Task 4: `pharos catalog ls / show`

**Files:**
- Modify: `crates/pharos-cli/src/main.rs` (a `Catalog` subcommand with `Ls` and `Show`; `Lint` unchanged), `crates/pharos-cli/Cargo.toml` (dev-dependencies `insta` and `tempfile`)
- Test: `crates/pharos-cli/tests/catalog.rs` (runs `env!("CARGO_BIN_EXE_pharos")` on the `backstage` fixture from Task 3; insta snapshots)

**Interfaces:**
- Consumes: `pharos_manifest::load`, `Repo.catalog`, `Catalog::get`/`relations_of`, `parse_ref`.
- Produces:
  - **`pharos catalog ls [PATH] [--kind K] [--owner REF] [--format text|json]`**
    - `--owner` goes through `parse_ref` with default kind Group.
    - Text output is one line per entity, `<ref>  <type or ->  <lifecycle or ->  <owner ref or ->`, columns padded, sorted by ref, then a count line `N entities`.
    - JSON is an array of `{ ref, kind, title, type, lifecycle, owner, file }`.
    - Exit 0. A path that isn't a repo exits 1, printing the `repo-not-found` diagnostic.
  - **`pharos catalog show [PATH] REF [--format text|json]`**
    - `REF` is parsed with no default kind, so it needs `kind:`; default namespace `default`.
    - Text output:
      - the ref, title, file, type, lifecycle, owner, system, tags and links;
      - then `Relations:`, one line per relation sorted by type, `  <type>  <target ref>`, with `(not in catalog)` after targets that are missing.
    - JSON: `{ entity: <document>, file, relations: [{ type, target, resolved }] }`.
    - An unknown ref exits 1 with `no entity <ref>`; an unparseable ref exits 2 with the `RefError` message.
  - The catalog commands print entities even when the repo has lint errors; checking is `pharos lint`'s job.

- [ ] **Step 1:** Write the failing tests:
  - `ls_lists_all` (snapshot)
  - `ls_filters_by_kind_and_owner` (`--kind component --owner payments-team`)
  - `ls_json` (parse, then assert the refs)
  - `show_prints_both_directions`: a group shows `ownerOf`, and a component shows `ownedBy` and `dependsOn` with `(not in catalog)` on the dangling one
  - `show_unknown_ref_exits_1`
  - `show_bad_ref_exits_2`
- [ ] **Step 2:** Run `cargo test -p pharos-cli`. Expect FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run the gates. Expect PASS.
- [ ] **Step 5:** Commit `feat(cli): pharos catalog ls and show`.

### Task 5: Docs and decision

**Files:**
- Modify:
  - `docs/restart-plan.md`:
    - `2: remove "catalog entity pages" from the non-goals line.
    - Decision row D5: append "Reversed by D-047 (2026-12-01): Backstage descriptors with relations; entity pages arrive in slices 15–16".
  - `SESSIONS.md`: add D-047 (text below) to `decisions`, and record T-015 as done with T-033a.
  - `README.md`: a new subsection "5.12 The catalog", covering:
    - the Backstage format with a short Component example;
    - `spec.catalog.path`;
    - that other `apiVersion`s are left alone for widgets;
    - the lint codes and which are errors and which warnings;
    - `pharos catalog ls/show` examples;
    - the 1 MB / 5,000 limits.
- D-047 text: "Catalog (T-033a/b): reverses D5. Backstage descriptor format (backstage.io/v1alpha1|v1beta1; Component, API, System, Domain, Group, User, Resource), refs normalised to kind:namespace/name with Backstage per-field default kinds, relations computed both ways; lint checks required fields, duplicates and references (structural ones are errors, dependsOn/providesApis/consumesApis warnings), refuses catalog files symlinked out of the repo, limits 1 MB per file and 5,000 entities. Other apiVersions under the catalog path are left to widgets. Catalog files come from the platform repo; collecting them from service repos is a CI job, not a Pharos feature. The SQLite index rebuilt on every applied sync is T-033b."

- [ ] **Step 1:** Write the docs. Check that the README example lints clean in a scratch copy of the example repo.
- [ ] **Step 2:** Run the gates.
- [ ] **Step 3:** Commit `docs: catalog format, D-047 reverses D5`.
