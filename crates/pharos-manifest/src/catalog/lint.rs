//! Catalog lint: required fields, duplicates and references.

use super::entity::{Catalog, Entity};
use super::refs::EntityKind;
use crate::diagnostic::{Diagnostic, Sink};
use std::collections::{BTreeSet, HashMap};

/// More entities than this is a lint error.
pub const MAX_ENTITIES: usize = 5000;

/// Reference fields whose target must be in the catalog.
const STRUCTURAL: [&str; 6] = [
    "owner",
    "system",
    "domain",
    "memberOf",
    "parent",
    "subcomponentOf",
];
/// Reference fields that often point outside the catalog: a missing target is a warning.
const EXTERNAL: [&str; 3] = ["dependsOn", "providesApis", "consumesApis"];

/// Backstage's required `spec` fields per kind.
fn required(kind: EntityKind) -> &'static [&'static str] {
    match kind {
        EntityKind::Component => &["type", "lifecycle", "owner"],
        EntityKind::Api => &["type", "lifecycle", "owner", "definition"],
        EntityKind::System | EntityKind::Domain => &["owner"],
        EntityKind::Resource => &["type", "owner"],
        EntityKind::Group => &["type", "children"],
        EntityKind::User => &["memberOf"],
    }
}

pub(crate) fn lint_catalog(catalog: &Catalog, out: &mut Vec<Diagnostic>) {
    if catalog.entities.len() > MAX_ENTITIES {
        Sink {
            file: crate::load::PLATFORM_FILE,
            out,
        }
        .error(
            "catalog-too-many",
            "",
            format!(
                "the catalog has {} entities; at most {MAX_ENTITIES} are supported",
                catalog.entities.len()
            ),
        );
    }
    let known: BTreeSet<_> = catalog.entities.iter().map(|e| &e.entity_ref).collect();
    let mut first_file: HashMap<_, &str> = HashMap::new();
    for e in &catalog.entities {
        let mut sink = Sink { file: &e.file, out };
        if let Some(first) = first_file.get(&e.entity_ref) {
            sink.error(
                "catalog-duplicate",
                &format!("{}metadata.name", e.doc_path),
                format!("`{}` is also defined in {first}", e.entity_ref),
            );
            continue;
        }
        first_file.insert(&e.entity_ref, &e.file);
        lint_entity(e, &known, &mut sink);
    }
}

fn lint_entity(e: &Entity, known: &BTreeSet<&super::EntityRef>, sink: &mut Sink) {
    let spec = &e.document["spec"];
    for field in required(e.entity_ref.kind) {
        if spec[*field].is_null() {
            sink.error(
                "catalog-missing-field",
                &format!("{}spec.{field}", e.doc_path),
                format!(
                    "{} needs `spec.{field}`",
                    with_article(kind_name(e.entity_ref.kind))
                ),
            );
        }
    }
    for raw in &e.refs {
        let target = match raw.resolve(&e.entity_ref.namespace) {
            Ok(t) => t,
            Err(err) => {
                sink.error(
                    "catalog-invalid-ref",
                    &raw.path,
                    format!("`{}`: {err}", raw.raw),
                );
                continue;
            }
        };
        if known.contains(&target) {
            continue;
        }
        if STRUCTURAL.contains(&raw.field) {
            sink.error(
                "catalog-dangling-ref",
                &raw.path,
                format!("`{target}` is not in the catalog"),
            );
        } else if EXTERNAL.contains(&raw.field) {
            sink.warn(
                "catalog-external-ref",
                &raw.path,
                format!("`{target}` is not in the catalog"),
            );
        }
    }
}

fn with_article(kind: &str) -> String {
    let article = if kind.starts_with(['A', 'E', 'I', 'O', 'U']) {
        "an"
    } else {
        "a"
    };
    format!("{article} {kind}")
}

/// The kind as Backstage spells it in documents.
fn kind_name(kind: EntityKind) -> &'static str {
    match kind {
        EntityKind::Component => "Component",
        EntityKind::Api => "API",
        EntityKind::System => "System",
        EntityKind::Domain => "Domain",
        EntityKind::Group => "Group",
        EntityKind::User => "User",
        EntityKind::Resource => "Resource",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::entity::test_entity;
    use crate::diagnostic::Severity;

    fn complete(mut e: Entity) -> Entity {
        e.document = serde_json::json!({ "spec": { "type": "service", "lifecycle": "production", "owner": "x", "definition": "x", "children": [], "memberOf": [] } });
        e
    }

    fn run(entities: Vec<Entity>) -> Vec<Diagnostic> {
        let mut out = Vec::new();
        lint_catalog(&Catalog::new(entities), &mut out);
        out
    }

    #[test]
    fn duplicate_ref_names_both_files() {
        let mut a = complete(test_entity("group:x", &[]));
        a.file = "catalog/a.yaml".into();
        let mut b = complete(test_entity("group:x", &[]));
        b.file = "catalog/b.yaml".into();
        let out = run(vec![b, a]);
        let dup: Vec<_> = out
            .iter()
            .filter(|d| d.code == "catalog-duplicate")
            .collect();
        assert_eq!(dup.len(), 1, "{out:#?}");
        assert_eq!(dup[0].file, "catalog/b.yaml");
        assert!(
            dup[0].message.contains("catalog/a.yaml"),
            "{}",
            dup[0].message
        );
        assert_eq!(dup[0].path.as_deref(), Some("metadata.name"));
    }

    #[test]
    fn depends_on_needs_a_kind() {
        let out = run(vec![complete(test_entity(
            "component:a",
            &[("dependsOn", "payments")],
        ))]);
        let found: Vec<_> = out
            .iter()
            .map(|d| (d.code, d.severity, d.path.clone()))
            .collect();
        assert_eq!(
            found,
            [(
                "catalog-invalid-ref",
                Severity::Error,
                Some("spec.dependsOn".to_string())
            )]
        );
    }

    #[test]
    fn dangling_owner_is_an_error_external_dependency_a_warning() {
        let out = run(vec![
            complete(test_entity("group:x", &[])),
            complete(test_entity(
                "component:a",
                &[
                    ("owner", "nobody"),
                    ("dependsOn", "component:ghost"),
                    ("children", "elsewhere"),
                ],
            )),
        ]);
        let found: Vec<_> = out
            .iter()
            .map(|d| (d.code, d.severity, d.path.clone()))
            .collect();
        assert_eq!(
            found,
            [
                (
                    "catalog-dangling-ref",
                    Severity::Error,
                    Some("spec.owner".to_string())
                ),
                (
                    "catalog-external-ref",
                    Severity::Warning,
                    Some("spec.dependsOn".to_string())
                ),
            ]
        );
        assert!(
            out[0].message.contains("group:default/nobody"),
            "{}",
            out[0].message
        );
    }

    #[test]
    fn too_many_entities() {
        let entities: Vec<_> = (0..=MAX_ENTITIES)
            .map(|i| complete(test_entity(&format!("group:g{i}"), &[])))
            .collect();
        let out = run(entities);
        let too: Vec<_> = out
            .iter()
            .filter(|d| d.code == "catalog-too-many")
            .collect();
        assert_eq!(too.len(), 1);
        assert_eq!(too[0].file, "pharos.yaml");
        assert!(run(vec![complete(test_entity("group:g", &[]))]).is_empty());
    }

    #[test]
    fn missing_required_fields_per_kind() {
        let mut api = test_entity("api:a", &[]);
        api.document = serde_json::json!({ "spec": { "type": "openapi", "owner": "x" } });
        let out = run(vec![api]);
        let paths: Vec<_> = out
            .iter()
            .map(|d| (d.code, d.path.clone().unwrap()))
            .collect();
        assert_eq!(
            paths,
            [
                ("catalog-missing-field", "spec.lifecycle".to_string()),
                ("catalog-missing-field", "spec.definition".to_string()),
            ]
        );
    }
}
