//! Entities parsed from catalog documents.

use super::refs::{EntityKind, EntityRef, field_default_kind, is_valid_name, parse_ref};
use super::relations::{Relation, compute_relations};
use crate::diagnostic::{Diagnostic, Sink};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// Backstage descriptor versions Pharos reads; other `apiVersion`s are left to widgets.
pub const API_VERSIONS: [&str; 2] = ["backstage.io/v1alpha1", "backstage.io/v1beta1"];
/// Larger catalog files are refused unread.
pub const MAX_FILE_BYTES: u64 = 1024 * 1024;

/// Relation fields holding one reference.
const SINGLE_REF_FIELDS: [&str; 5] = ["owner", "system", "domain", "subcomponentOf", "parent"];
/// Relation fields holding a list of references.
const LIST_REF_FIELDS: [&str; 5] = [
    "memberOf",
    "children",
    "dependsOn",
    "providesApis",
    "consumesApis",
];

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct EntityLink {
    pub url: String,
    pub title: Option<String>,
}

/// A reference as written in a relation field, before normalisation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawRef {
    /// The spec field, e.g. `dependsOn`.
    pub field: &'static str,
    /// Where it sits in the document, e.g. `spec.dependsOn[1]`.
    pub path: String,
    pub raw: String,
}

impl RawRef {
    /// The normalised reference, using the field's default kind.
    pub fn resolve(&self, namespace: &str) -> Result<EntityRef, super::RefError> {
        parse_ref(&self.raw, field_default_kind(self.field), namespace)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entity {
    pub entity_ref: EntityRef,
    /// Repo-relative file the document came from.
    pub file: String,
    /// Path prefix of this document in its file: `""` alone, `"[2]."` in a multi-document file.
    pub doc_path: String,
    pub title: Option<String>,
    pub description: Option<String>,
    pub spec_type: Option<String>,
    pub lifecycle: Option<String>,
    pub tags: Vec<String>,
    pub annotations: BTreeMap<String, String>,
    pub links: Vec<EntityLink>,
    pub refs: Vec<RawRef>,
    /// The whole document.
    pub document: Value,
}

impl Entity {
    fn first(&self, field: &str) -> Option<EntityRef> {
        self.refs
            .iter()
            .find(|r| r.field == field)
            .and_then(|r| r.resolve(&self.entity_ref.namespace).ok())
    }

    pub fn owner(&self) -> Option<EntityRef> {
        self.first("owner")
    }

    pub fn system(&self) -> Option<EntityRef> {
        self.first("system")
    }
}

/// Every entity in the repo with its relations (both directions stored).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Catalog {
    /// Sorted by reference, then file; a duplicate reference appears once per file.
    pub entities: Vec<Entity>,
    /// Sorted and without duplicates.
    pub relations: Vec<Relation>,
}

impl Catalog {
    pub(crate) fn new(mut entities: Vec<Entity>) -> Catalog {
        entities.sort_by(|a, b| {
            a.entity_ref
                .cmp(&b.entity_ref)
                .then_with(|| a.file.cmp(&b.file))
        });
        let relations = compute_relations(&entities);
        Catalog {
            entities,
            relations,
        }
    }

    /// The first entity with this reference.
    pub fn get(&self, r: &EntityRef) -> Option<&Entity> {
        self.entities.iter().find(|e| &e.entity_ref == r)
    }

    /// Entities with this name (case-insensitive), of any kind or namespace, once per
    /// reference, in catalog order.
    pub fn named(&self, name: &str) -> Vec<&Entity> {
        let name = name.to_ascii_lowercase();
        let mut found: Vec<&Entity> = Vec::new();
        for e in &self.entities {
            if e.entity_ref.name == name
                && found.last().is_none_or(|l| l.entity_ref != e.entity_ref)
            {
                found.push(e);
            }
        }
        found
    }

    /// Relations whose source is `r`; both directions are stored, so this is all of them.
    pub fn relations_of(&self, r: &EntityRef) -> Vec<&Relation> {
        self.relations
            .iter()
            .filter(|rel| &rel.source == r)
            .collect()
    }
}

/// Reads one catalog file into `entities`. Files linking out of the repo and files over
/// `MAX_FILE_BYTES` are reported and not read.
pub(crate) fn read_file(
    root: &Path,
    path: &Path,
    file: &str,
    out: &mut Vec<Diagnostic>,
    entities: &mut Vec<Entity>,
) {
    let mut sink = Sink { file, out };
    match fs::canonicalize(path) {
        Ok(real) if real.starts_with(root) => {}
        Ok(_) => {
            sink.error(
                "catalog-symlink-escape",
                "",
                "links to a file outside the repository; it is not read",
            );
            return;
        }
        Err(e) => {
            sink.error("read-failed", "", e.to_string());
            return;
        }
    }
    match fs::metadata(path) {
        Ok(meta) if meta.len() > MAX_FILE_BYTES => {
            // Only Backstage descriptors are limited: a large data file that widgets read is
            // left alone, as every non-Backstage file under the catalog path is.
            if holds_descriptors(path) {
                sink.error(
                    "catalog-too-large",
                    "",
                    format!("{} bytes; catalog files may be at most 1 MB", meta.len()),
                );
            }
            return;
        }
        Ok(_) => {}
        Err(e) => {
            sink.error("read-failed", "", e.to_string());
            return;
        }
    }
    let Some(text) = crate::load::read(path, &mut sink) else {
        return;
    };

    let mut docs = Vec::new();
    for de in serde_yaml_ng::Deserializer::from_str(&text) {
        match <serde_yaml_ng::Value as serde::Deserialize>::deserialize(de) {
            Ok(serde_yaml_ng::Value::Null) => {}
            Ok(v) => docs.push(v),
            Err(e) => {
                crate::load::report(&mut sink, "invalid-yaml", "", e);
                return;
            }
        }
    }
    if docs.is_empty() {
        sink.error(
            "catalog-shape",
            "",
            "catalog entries must be a mapping with apiVersion, kind and metadata.name",
        );
        return;
    }
    let multi = docs.len() > 1;
    for (i, doc) in docs.iter().enumerate() {
        let prefix = if multi {
            format!("[{i}].")
        } else {
            String::new()
        };
        if let Some(e) = read_document(doc, file, &prefix, &mut sink) {
            entities.push(e);
        }
    }
}

/// Whether an oversize file's first 64 KB mention a Backstage `apiVersion`; the rest is not read.
fn holds_descriptors(path: &Path) -> bool {
    use std::io::Read;
    let mut head = Vec::new();
    let read = fs::File::open(path).and_then(|f| f.take(64 * 1024).read_to_end(&mut head));
    read.is_ok() && {
        let head = String::from_utf8_lossy(&head);
        API_VERSIONS.iter().any(|v| head.contains(v))
    }
}

fn read_document(
    doc: &serde_yaml_ng::Value,
    file: &str,
    prefix: &str,
    sink: &mut Sink,
) -> Option<Entity> {
    let at = |p: &str| format!("{prefix}{p}");
    if !doc.is_mapping() {
        sink.error(
            "catalog-shape",
            prefix.trim_end_matches('.'),
            "catalog entries must be a mapping with apiVersion, kind and metadata.name",
        );
        return None;
    }
    let mut ok = true;
    for key in ["apiVersion", "kind"] {
        if doc
            .get(key)
            .and_then(serde_yaml_ng::Value::as_str)
            .is_none()
        {
            sink.error("catalog-shape", &at(key), "missing or not a string");
            ok = false;
        }
    }
    let name = doc
        .get("metadata")
        .and_then(|m| m.get("name"))
        .and_then(serde_yaml_ng::Value::as_str);
    if name.is_none() {
        sink.error(
            "catalog-shape",
            &at("metadata.name"),
            "missing or not a string",
        );
        ok = false;
    }
    if !ok {
        return None;
    }
    let api_version = doc
        .get("apiVersion")
        .and_then(serde_yaml_ng::Value::as_str)?;
    if !API_VERSIONS.contains(&api_version) {
        return None;
    }
    let kind_field = doc.get("kind").and_then(serde_yaml_ng::Value::as_str)?;
    let Some(kind) = EntityKind::from_kind_field(kind_field) else {
        sink.warn(
            "catalog-unsupported-kind",
            &at("kind"),
            format!("`{kind_field}` is not supported by Pharos and is ignored"),
        );
        return None;
    };

    let json: Value = serde_json::to_value(doc).unwrap_or(Value::Null);
    let meta = &json["metadata"];
    let text = |v: &Value| v.as_str().map(str::to_owned);
    let namespace = text(&meta["namespace"]).unwrap_or_else(|| "default".into());
    let mut named_ok = true;
    for (field, value) in [("name", name?), ("namespace", namespace.as_str())] {
        if !is_valid_name(value) {
            sink.error(
                "catalog-invalid-name",
                &at(&format!("metadata.{field}")),
                format!(
                    "`{value}` is not a valid {field}: letters and digits joined by single `-`, `_` or `.`, at most 63 characters"
                ),
            );
            named_ok = false;
        }
    }
    if !named_ok {
        return None;
    }
    let entity_ref = match parse_ref(&format!("{kind}:{namespace}/{}", name?), None, "default") {
        Ok(r) => r,
        Err(e) => {
            sink.error("catalog-invalid-ref", &at("metadata.name"), e.to_string());
            return None;
        }
    };
    let spec = &json["spec"];
    let mut refs = Vec::new();
    for field in SINGLE_REF_FIELDS.into_iter().chain(LIST_REF_FIELDS) {
        match &spec[field] {
            Value::Null => {}
            Value::Array(items) => refs.extend(items.iter().enumerate().map(|(i, v)| RawRef {
                field,
                path: at(&format!("spec.{field}[{i}]")),
                raw: v.as_str().map_or_else(|| v.to_string(), str::to_owned),
            })),
            v => refs.push(RawRef {
                field,
                path: at(&format!("spec.{field}")),
                raw: v.as_str().map_or_else(|| v.to_string(), str::to_owned),
            }),
        }
    }
    Some(Entity {
        entity_ref,
        file: file.to_string(),
        doc_path: prefix.to_string(),
        title: text(&meta["title"]),
        description: text(&meta["description"]),
        spec_type: text(&spec["type"]),
        lifecycle: text(&spec["lifecycle"]),
        tags: meta["tags"]
            .as_array()
            .map(|t| {
                t.iter()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default(),
        annotations: meta["annotations"]
            .as_object()
            .map(|o| {
                o.iter()
                    .map(|(k, v)| {
                        (
                            k.clone(),
                            v.as_str().map_or_else(|| v.to_string(), str::to_owned),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default(),
        links: meta["links"]
            .as_array()
            .map(|l| {
                l.iter()
                    .filter_map(|v| {
                        Some(EntityLink {
                            url: v["url"].as_str()?.to_owned(),
                            title: text(&v["title"]),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default(),
        refs,
        document: json,
    })
}

/// A minimal entity for unit tests: `refs` are `(field, raw)` pairs.
#[cfg(test)]
pub(crate) fn test_entity(r: &str, refs: &[(&str, &str)]) -> Entity {
    let fields: Vec<&'static str> = SINGLE_REF_FIELDS
        .into_iter()
        .chain(LIST_REF_FIELDS)
        .collect();
    Entity {
        entity_ref: r.parse().unwrap(),
        file: "catalog/test.yaml".into(),
        doc_path: String::new(),
        title: None,
        description: None,
        spec_type: None,
        lifecycle: None,
        tags: vec![],
        annotations: BTreeMap::new(),
        links: vec![],
        refs: refs
            .iter()
            .map(|(f, raw)| RawRef {
                field: fields
                    .iter()
                    .copied()
                    .find(|x| x == f)
                    .expect("known field"),
                path: format!("spec.{f}"),
                raw: (*raw).to_string(),
            })
            .collect(),
        document: Value::Null,
    }
}
