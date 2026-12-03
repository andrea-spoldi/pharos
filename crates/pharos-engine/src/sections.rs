//! Entity sections as the entity page shows them (T-036b). The engine decides everything:
//! the frontend names an entity and a section id, never a widget.

use crate::dashboard::PlacementView;
use pharos_manifest::{Capabilities, Section, Widget, needed_annotations};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct EntitySections {
    /// The `EntityPage` that matches the entity; `None` shows the baseline only.
    pub page: Option<String>,
    /// In the template's order.
    pub sections: Vec<EntitySectionView>,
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
    /// Whether it runs for this entity: the template default until preferences exist (T-037a).
    pub enabled: bool,
    /// Annotations the section needs that the entity lacks or has empty; the section is
    /// available only when this is empty.
    pub missing_annotations: Vec<String>,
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
