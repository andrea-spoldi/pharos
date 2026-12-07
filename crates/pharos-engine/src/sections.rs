//! Entity sections as the entity page shows them (T-036b). The engine decides everything:
//! the frontend names an entity and a section id, never a widget.

use crate::catalog::EntitySummary;
use crate::dashboard::PlacementView;
use pharos_manifest::{Capabilities, Section, Widget, needed_annotations, needed_fields};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct EntitySections {
    /// The `EntityPage` that matches the entity; `None` shows the baseline only.
    pub page: Option<String>,
    /// The user's team (the input `spec.catalog.team` names), when configured and set.
    pub team: Option<String>,
    /// Whether the entity's owner is that team; `None` without a (valid) team.
    pub mine: Option<bool>,
    /// The user saved choices for this entity alone ("Only this one").
    pub has_override: bool,
    /// In the template's order.
    pub sections: Vec<EntitySectionView>,
    /// The page's presets in the template's order; empty without a page (T-037d).
    pub presets: Vec<pharos_manifest::Preset>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct EntitySectionView {
    pub id: String,
    pub title: String,
    pub group: Option<String>,
    pub description: Option<String>,
    /// Columns out of 12.
    pub width: u32,
    /// `default: on` in the template.
    pub default_on: bool,
    /// Whether it runs for this entity: the user's choice for the entity, else for its scope
    /// (mine/others), else for all, else the template default (T-037a).
    pub enabled: bool,
    /// Added since the user last opened Customize for this page (never before the first time).
    pub new: bool,
    /// Annotations the section needs that the entity lacks or has empty; the section is
    /// available only when this is empty.
    pub missing_annotations: Vec<String>,
    /// `{{ entity.<field> }}` fields the widget uses that the entity lacks or has empty (only
    /// `title`, `owner`, `system`, `lifecycle` and `type` can be missing). Available only when
    /// this is empty too.
    pub missing_fields: Vec<String>,
    /// What the widget declares (hosts, executables, paths, secrets), derived from the
    /// stored snapshot.
    pub needs: Capabilities,
    /// The card: status, manifest and what it reads, as for a dashboard placement.
    pub placement: PlacementView,
}

/// The section's needed annotations that `annotations` lacks or holds empty, sorted.
pub(crate) fn missing_annotations(
    section: &Section,
    widget: Option<&Widget>,
    annotations: &BTreeMap<String, String>,
) -> Vec<String> {
    let needed = match widget {
        Some(w) => needed_annotations(section, &w.spec),
        None => section.when.iter().map(|w| w.annotation.clone()).collect(),
    };
    needed
        .into_iter()
        .filter(|k| annotations.get(k).is_none_or(|v| v.is_empty()))
        .collect()
}

/// The entity fields `widget`'s source uses that `summary` lacks or holds empty, sorted.
pub(crate) fn missing_fields(widget: Option<&Widget>, summary: &EntitySummary) -> Vec<String> {
    let Some(widget) = widget else {
        return Vec::new();
    };
    needed_fields(&widget.spec)
        .into_iter()
        .filter(|f| {
            let value = match f.as_str() {
                "title" => &summary.title,
                "owner" => &summary.owner,
                "system" => &summary.system,
                "lifecycle" => &summary.lifecycle,
                "type" => &summary.spec_type,
                // name, namespace, kind and ref are always present.
                _ => return false,
            };
            value.as_deref().is_none_or(str::is_empty)
        })
        .collect()
}
