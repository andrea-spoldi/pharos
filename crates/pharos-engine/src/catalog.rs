//! Read-only queries over the catalog index of the last applied sync (T-033b). Nothing
//! here reads the clone; the frontend only names entities.

use pharos_manifest::catalog::{EntityKind, EntityRef, parse_ref};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Which entities to list. Every set filter must match; empty strings count as unset.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(default)]
pub struct EntityFilter {
    /// Kind, any case (`Component`, `api`).
    pub kind: Option<String>,
    /// Owner reference; a bare name means a group (`payments-team`).
    pub owner: Option<String>,
    pub lifecycle: Option<String>,
    #[serde(rename = "type")]
    pub spec_type: Option<String>,
    /// One of the tags, any case.
    pub tag: Option<String>,
    /// Case-insensitive text in the name, title, description or a tag.
    pub query: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct EntitySummary {
    /// `kind:namespace/name`, lowercase.
    #[serde(rename = "ref")]
    pub entity_ref: String,
    pub kind: String,
    pub namespace: String,
    pub name: String,
    pub title: Option<String>,
    pub description: Option<String>,
    /// Owner reference.
    pub owner: Option<String>,
    /// System reference.
    pub system: Option<String>,
    pub lifecycle: Option<String>,
    #[serde(rename = "type")]
    pub spec_type: Option<String>,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct EntityLinkView {
    pub url: String,
    pub title: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct EntityRelation {
    /// camelCase, e.g. `ownedBy`.
    #[serde(rename = "type")]
    pub relation: String,
    pub target: String,
    pub target_kind: String,
    /// The target's title, else its name; `None` when it is not in the catalog.
    pub target_title: Option<String>,
    /// Whether the target is in the catalog.
    pub resolved: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct EntityDetail {
    pub summary: EntitySummary,
    /// Repo-relative file the entity came from.
    pub file: String,
    pub annotations: BTreeMap<String, String>,
    pub links: Vec<EntityLinkView>,
    /// The whole descriptor.
    #[cfg_attr(feature = "specta", specta(type = crate::run::JsonValue))]
    pub document: Value,
    /// Sorted by (type, target).
    pub relations: Vec<EntityRelation>,
}

const SUMMARY_COLUMNS: &str =
    "ref, kind, namespace, name, title, description, owner_ref, system_ref, lifecycle, type, tags";

fn summary(row: &rusqlite::Row) -> rusqlite::Result<EntitySummary> {
    let tags: String = row.get(10)?;
    Ok(EntitySummary {
        entity_ref: row.get(0)?,
        kind: row.get(1)?,
        namespace: row.get(2)?,
        name: row.get(3)?,
        title: row.get(4)?,
        description: row.get(5)?,
        owner: row.get(6)?,
        system: row.get(7)?,
        lifecycle: row.get(8)?,
        spec_type: row.get(9)?,
        tags: from_json(&tags),
    })
}

fn from_json<T: serde::de::DeserializeOwned>(json: &str) -> T {
    serde_json::from_str(json).expect("the catalog index holds valid JSON")
}

/// A filter value, or `None` when unset or empty.
fn set(v: &Option<String>) -> Option<&str> {
    v.as_deref().filter(|s| !s.is_empty())
}

/// Entities matching `filter`, sorted by reference. Filtering happens here, not in SQL, so
/// no filter text ever reaches a query.
pub(crate) fn list(
    conn: &Connection,
    source_id: i64,
    filter: &EntityFilter,
) -> rusqlite::Result<Vec<EntitySummary>> {
    // An owner that does not parse names no entity: it matches nothing.
    let owner = set(&filter.owner).map(|o| {
        parse_ref(o, Some(EntityKind::Group), "default")
            .ok()
            .map(|r| r.to_string())
    });
    let query = set(&filter.query).map(str::to_lowercase);
    let same = |want: Option<&str>, have: &Option<String>| {
        want.is_none_or(|w| have.as_deref().is_some_and(|h| h.eq_ignore_ascii_case(w)))
    };
    let mut stmt = conn.prepare(&format!(
        "SELECT {SUMMARY_COLUMNS} FROM catalog_entities WHERE source_id = ?1 ORDER BY ref"
    ))?;
    let rows = stmt.query_map([source_id], summary)?;
    let mut out = Vec::new();
    for e in rows {
        let e = e?;
        let keep = set(&filter.kind).is_none_or(|k| e.kind.eq_ignore_ascii_case(k))
            && owner
                .as_ref()
                .is_none_or(|o| o.is_some() && o.as_deref() == e.owner.as_deref())
            && same(set(&filter.lifecycle), &e.lifecycle)
            && same(set(&filter.spec_type), &e.spec_type)
            && set(&filter.tag).is_none_or(|t| e.tags.iter().any(|x| x.eq_ignore_ascii_case(t)))
            && query.as_deref().is_none_or(|q| {
                let has = |s: &str| s.to_lowercase().contains(q);
                has(&e.name)
                    || e.title.as_deref().is_some_and(has)
                    || e.description.as_deref().is_some_and(has)
                    || e.tags.iter().any(|t| has(t))
            });
        if keep {
            out.push(e);
        }
    }
    Ok(out)
}

/// One entity by its normalised reference, with relations; `None` when it is not indexed.
pub(crate) fn get(
    conn: &Connection,
    source_id: i64,
    entity_ref: &EntityRef,
) -> rusqlite::Result<Option<EntityDetail>> {
    let key = entity_ref.to_string();
    let found = conn
        .query_row(
            &format!(
                "SELECT {SUMMARY_COLUMNS}, file, annotations, links, document
                 FROM catalog_entities WHERE source_id = ?1 AND ref = ?2"
            ),
            params![source_id, key],
            |row| {
                let annotations: String = row.get(12)?;
                let links: String = row.get(13)?;
                let document: String = row.get(14)?;
                Ok(EntityDetail {
                    summary: summary(row)?,
                    file: row.get(11)?,
                    annotations: from_json(&annotations),
                    links: from_json(&links),
                    document: from_json(&document),
                    relations: Vec::new(),
                })
            },
        )
        .optional()?;
    let Some(mut detail) = found else {
        return Ok(None);
    };
    let mut stmt = conn.prepare(
        "SELECT r.type, r.target_ref, COALESCE(e.title, e.name), e.ref IS NOT NULL
         FROM catalog_relations r
         LEFT JOIN catalog_entities e ON e.source_id = r.source_id AND e.ref = r.target_ref
         WHERE r.source_id = ?1 AND r.source_ref = ?2
         ORDER BY r.type, r.target_ref",
    )?;
    detail.relations = stmt
        .query_map(params![source_id, key], |row| {
            let target: String = row.get(1)?;
            Ok(EntityRelation {
                relation: row.get(0)?,
                target_kind: target.split(':').next().unwrap_or_default().to_owned(),
                target,
                target_title: row.get(2)?,
                resolved: row.get(3)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Some(detail))
}

/// What `{{ entity.* }}` and `{{ annotations.* }}` resolve to while a widget runs for one
/// entity. Absent optional fields are left out (a reference to them has no value).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct EntityContext {
    pub fields: BTreeMap<&'static str, String>,
    pub annotations: BTreeMap<String, String>,
}

impl From<&EntityDetail> for EntityContext {
    fn from(detail: &EntityDetail) -> Self {
        let s = &detail.summary;
        let mut fields = BTreeMap::from([
            ("name", s.name.clone()),
            ("namespace", s.namespace.clone()),
            ("kind", s.kind.clone()),
            ("ref", s.entity_ref.clone()),
        ]);
        for (key, value) in [
            ("title", &s.title),
            ("owner", &s.owner),
            ("system", &s.system),
            ("lifecycle", &s.lifecycle),
            ("type", &s.spec_type),
        ] {
            if let Some(v) = value {
                fields.insert(key, v.clone());
            }
        }
        EntityContext {
            fields,
            annotations: detail.annotations.clone(),
        }
    }
}
