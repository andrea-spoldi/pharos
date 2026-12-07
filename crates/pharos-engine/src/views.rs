//! Personal views (T-037a): which sections a user has switched, per entity page and scope,
//! and per entity. Only switched sections are stored, so new ones follow their default.

use pharos_manifest::catalog::{EntityKind, parse_ref};
use rusqlite::{Connection, OptionalExtension, params};
use std::collections::{BTreeMap, BTreeSet};

/// `{section id: on}` for the sections the user switched.
pub(crate) type Choices = BTreeMap<String, bool>;

/// The stored layers that apply to one entity, narrowest first.
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct Layers {
    pub entity: Choices,
    /// Mine or others; `None` when there is no team.
    pub scope: Option<Choices>,
    pub all: Choices,
}

/// Whether section `id` is on: the entity's choice, else the scope's, else "all", else the
/// template default.
pub(crate) fn resolve(layers: &Layers, id: &str, default_on: bool) -> bool {
    layers
        .entity
        .get(id)
        .or_else(|| layers.scope.as_ref().and_then(|s| s.get(id)))
        .or_else(|| layers.all.get(id))
        .copied()
        .unwrap_or(default_on)
}

/// Whether an entity owned by `owner` belongs to `team` (a group name or ref, parsed like
/// the explorer's owner filter); `None` when `team` is not a valid reference.
pub(crate) fn is_mine(team: &str, owner: Option<&str>) -> Option<bool> {
    let team = parse_ref(team, Some(EntityKind::Group), "default").ok()?;
    Some(owner == Some(team.to_string().as_str()))
}

fn choices(json: Option<String>) -> Choices {
    json.map(|j| serde_json::from_str(&j).expect("stored choices are valid JSON"))
        .unwrap_or_default()
}

fn pref(conn: &Connection, source_id: i64, page: &str, scope: &str) -> rusqlite::Result<Choices> {
    conn.query_row(
        "SELECT enabled FROM entity_view_prefs WHERE source_id = ?1 AND page = ?2 AND scope = ?3",
        params![source_id, page, scope],
        |r| r.get(0),
    )
    .optional()
    .map(choices)
}

/// The layers for `entity_ref` on `page`; `mine` picks the scope (`None`: no team).
pub(crate) fn load_layers(
    conn: &Connection,
    source_id: i64,
    page: &str,
    entity_ref: &str,
    mine: Option<bool>,
) -> rusqlite::Result<Layers> {
    let entity = conn
        .query_row(
            "SELECT enabled FROM entity_view_overrides
             WHERE source_id = ?1 AND page = ?2 AND entity_ref = ?3",
            params![source_id, page, entity_ref],
            |r| r.get(0),
        )
        .optional()
        .map(choices)?;
    let scope = match mine {
        Some(true) => Some(pref(conn, source_id, page, "mine")?),
        Some(false) => Some(pref(conn, source_id, page, "others")?),
        None => None,
    };
    Ok(Layers {
        entity,
        scope,
        all: pref(conn, source_id, page, "all")?,
    })
}

/// Section ids seen when Customize was last opened for `page`; `None` if never.
pub(crate) fn seen(
    conn: &Connection,
    source_id: i64,
    page: &str,
) -> rusqlite::Result<Option<BTreeSet<String>>> {
    conn.query_row(
        "SELECT seen FROM entity_view_seen WHERE source_id = ?1 AND page = ?2",
        params![source_id, page],
        |r| r.get::<_, String>(0),
    )
    .optional()
    .map(|j| j.map(|j| serde_json::from_str(&j).expect("stored ids are valid JSON")))
}

/// `(page, section id)` for every section any stored choice turns on: any scope, any entity.
pub(crate) fn stored_on(
    conn: &Connection,
    source_id: i64,
) -> rusqlite::Result<BTreeSet<(String, String)>> {
    let mut out = BTreeSet::new();
    for table in ["entity_view_prefs", "entity_view_overrides"] {
        let mut stmt = conn.prepare(&format!(
            "SELECT page, enabled FROM {table} WHERE source_id = ?1"
        ))?;
        let rows = stmt.query_map([source_id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?;
        for row in rows {
            let (page, json) = row?;
            for (id, on) in choices(Some(json)) {
                if on {
                    out.insert((page.clone(), id));
                }
            }
        }
    }
    Ok(out)
}

/// Which layer a save replaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum ChoiceTarget {
    /// Every entity on the page; also clears Mine and Others.
    All,
    /// Entities the user's team owns.
    Mine,
    /// Entities other teams own.
    Others,
    /// This entity only; an empty map removes the exception.
    Entity,
}

/// Replaces the layer `target` names. `enabled` holds only ids the page declares.
pub(crate) fn save(
    conn: &mut Connection,
    source_id: i64,
    page: &str,
    entity_ref: &str,
    target: ChoiceTarget,
    enabled: &Choices,
) -> rusqlite::Result<()> {
    let json = serde_json::to_string(enabled).expect("choices serialize");
    let tx = conn.transaction()?;
    let put = |scope: &str| {
        tx.execute(
            "INSERT OR REPLACE INTO entity_view_prefs (source_id, page, scope, enabled)
             VALUES (?1, ?2, ?3, ?4)",
            params![source_id, page, scope, json],
        )
    };
    match target {
        ChoiceTarget::All => {
            tx.execute(
                "DELETE FROM entity_view_prefs WHERE source_id = ?1 AND page = ?2
                 AND scope IN ('mine', 'others')",
                params![source_id, page],
            )?;
            put("all")?;
        }
        ChoiceTarget::Mine => {
            put("mine")?;
        }
        ChoiceTarget::Others => {
            put("others")?;
        }
        ChoiceTarget::Entity if enabled.is_empty() => {
            tx.execute(
                "DELETE FROM entity_view_overrides
                 WHERE source_id = ?1 AND page = ?2 AND entity_ref = ?3",
                params![source_id, page, entity_ref],
            )?;
        }
        ChoiceTarget::Entity => {
            tx.execute(
                "INSERT OR REPLACE INTO entity_view_overrides (source_id, page, entity_ref, enabled)
                 VALUES (?1, ?2, ?3, ?4)",
                params![source_id, page, entity_ref, json],
            )?;
        }
    }
    tx.commit()
}

/// Sets one section in the layer `target` names, keeping the layer's other choices. For
/// `All` it also drops `id` from Mine and Others, so "all components" covers every one.
pub(crate) fn set_one(
    conn: &mut Connection,
    source_id: i64,
    page: &str,
    entity_ref: &str,
    target: ChoiceTarget,
    id: &str,
    on: bool,
) -> rusqlite::Result<()> {
    let tx = conn.transaction()?;
    let set_pref = |scope: &str, value: Option<bool>| -> rusqlite::Result<()> {
        let mut map = pref(&tx, source_id, page, scope)?;
        match value {
            Some(v) => {
                map.insert(id.to_owned(), v);
            }
            None if map.remove(id).is_none() => return Ok(()),
            None => {}
        }
        tx.execute(
            "INSERT OR REPLACE INTO entity_view_prefs (source_id, page, scope, enabled)
             VALUES (?1, ?2, ?3, ?4)",
            params![
                source_id,
                page,
                scope,
                serde_json::to_string(&map).expect("choices serialize")
            ],
        )?;
        Ok(())
    };
    match target {
        ChoiceTarget::All => {
            set_pref("mine", None)?;
            set_pref("others", None)?;
            set_pref("all", Some(on))?;
        }
        ChoiceTarget::Mine => set_pref("mine", Some(on))?,
        ChoiceTarget::Others => set_pref("others", Some(on))?,
        ChoiceTarget::Entity => {
            let mut map = tx
                .query_row(
                    "SELECT enabled FROM entity_view_overrides
                     WHERE source_id = ?1 AND page = ?2 AND entity_ref = ?3",
                    params![source_id, page, entity_ref],
                    |r| r.get(0),
                )
                .optional()
                .map(choices)?;
            map.insert(id.to_owned(), on);
            tx.execute(
                "INSERT OR REPLACE INTO entity_view_overrides (source_id, page, entity_ref, enabled)
                 VALUES (?1, ?2, ?3, ?4)",
                params![
                    source_id,
                    page,
                    entity_ref,
                    serde_json::to_string(&map).expect("choices serialize")
                ],
            )?;
        }
    }
    tx.commit()
}

/// Records `ids` as the sections seen on `page`.
pub(crate) fn mark_seen(
    conn: &Connection,
    source_id: i64,
    page: &str,
    ids: &BTreeSet<String>,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO entity_view_seen (source_id, page, seen) VALUES (?1, ?2, ?3)",
        params![
            source_id,
            page,
            serde_json::to_string(ids).expect("ids serialize")
        ],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(pairs: &[(&str, bool)]) -> Choices {
        pairs.iter().map(|(k, v)| ((*k).to_owned(), *v)).collect()
    }

    #[test]
    fn narrower_layers_win() {
        let layers = Layers {
            entity: map(&[("a", true)]),
            scope: Some(map(&[("a", false), ("b", true)])),
            all: map(&[("a", false), ("b", false), ("c", false)]),
        };
        assert!(resolve(&layers, "a", false));
        assert!(resolve(&layers, "b", false));
        assert!(!resolve(&layers, "c", true));
        assert!(resolve(&layers, "d", true));
        assert!(!resolve(&layers, "d", false));
    }

    #[test]
    fn no_scope_falls_through_to_all() {
        let layers = Layers {
            scope: None,
            all: map(&[("a", true)]),
            ..Layers::default()
        };
        assert!(resolve(&layers, "a", false));
    }

    #[test]
    fn mine_compares_the_parsed_team_with_the_owner() {
        let owner = |o| Some(o);
        assert_eq!(
            is_mine("payments-team", owner("group:default/payments-team")),
            Some(true)
        );
        assert_eq!(
            is_mine("payments-team", owner("group:default/other")),
            Some(false)
        );
        assert_eq!(is_mine("payments-team", None), Some(false));
        assert_eq!(is_mine("bad team", owner("group:default/bad team")), None);
    }
}
