use pharos_manifest::{Capabilities, CapabilitySet, Diagnostic, Severity};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// Names added, removed or changed between the stored snapshot and the repo.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Changes {
    pub added: Vec<String>,
    pub removed: Vec<String>,
    pub changed: Vec<String>,
}

impl Changes {
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.removed.is_empty() && self.changed.is_empty()
    }
}

/// What a sync would do. Held by the engine between `plan_sync` and `apply_sync`,
/// so the frontend reviews it but can never supply or alter it.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct SyncPlan {
    pub from_commit: Option<String>,
    pub to_commit: String,
    pub platform_changed: bool,
    pub widgets: Changes,
    pub dashboards: Changes,
    /// `EntityPage` manifests by name.
    pub entity_pages: Changes,
    /// Catalog entities by reference (`kind:namespace/name`).
    pub catalog: Changes,
    pub diagnostics: Vec<Diagnostic>,
    pub capabilities: CapabilitySet,
    pub capability_hash: String,
    /// Per leaf widget: what it newly declares (neither approved nor already seen) and
    /// what it no longer declares.
    pub capability_changes: BTreeMap<String, CapabilityChange>,
    /// Some widget declares a capability that is neither approved nor already seen.
    pub needs_consent: bool,
    /// Widgets left out of `capability_changes` because only entity sections that are off
    /// use them (T-037c): a sync never approves them; turning a section on asks.
    pub skipped: Vec<String>,
}

impl SyncPlan {
    pub fn errors(&self) -> usize {
        self.diagnostics
            .iter()
            .filter(|d| d.severity == Severity::Error)
            .count()
    }

    pub fn is_up_to_date(&self) -> bool {
        self.from_commit.as_deref() == Some(self.to_commit.as_str())
            && !self.platform_changed
            && self.widgets.is_empty()
            && self.dashboards.is_empty()
            && self.entity_pages.is_empty()
            && self.catalog.is_empty()
            && !self.needs_consent
            // Applying records what skipped widgets now declare as seen (T-037c).
            && self.skipped.is_empty()
    }
}

/// What one leaf widget gains and loses against what the user approved.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct CapabilityChange {
    /// New to this widget: not approved and not already seen.
    pub added: Capabilities,
    /// Approved earlier, no longer declared.
    pub removed: Capabilities,
}

/// Per-leaf capability changes. Containers are never diffed; widgets absent from `new`
/// are omitted (they show as removed widgets).
pub(crate) fn capability_changes(
    approved: &CapabilitySet,
    seen: &CapabilitySet,
    new: &CapabilitySet,
    containers: &BTreeSet<String>,
) -> BTreeMap<String, CapabilityChange> {
    let none = Capabilities::default();
    let mut out = BTreeMap::new();
    for (name, now) in &new.widgets {
        if containers.contains(name) {
            continue;
        }
        let approved = approved.widgets.get(name).unwrap_or(&none);
        let seen = seen.widgets.get(name).unwrap_or(&none);
        let mut known = approved.clone();
        known.extend(seen.clone());
        let change = CapabilityChange {
            added: now.minus(&known),
            removed: approved.minus(now),
        };
        if !change.added.is_empty() || !change.removed.is_empty() {
            out.insert(name.clone(), change);
        }
    }
    out
}

/// Per widget, what was seen but is not approved: what blocks it until approved. Widgets
/// with nothing pending are omitted, and so are `containers`, which are never approved.
pub(crate) fn pending_approvals(
    seen: &CapabilitySet,
    approved: &CapabilitySet,
    containers: &BTreeSet<String>,
) -> CapabilitySet {
    let none = Capabilities::default();
    let mut out = CapabilitySet::default();
    for (name, caps) in &seen.widgets {
        if containers.contains(name) {
            continue;
        }
        let added = caps.minus(approved.widgets.get(name).unwrap_or(&none));
        if !added.is_empty() {
            out.widgets.insert(name.clone(), added);
        }
    }
    out
}

/// The approved set after a sync: each widget keeps only what `new` still declares, plus
/// its listed additions when `approve`. Widgets absent from `new` drop out.
pub(crate) fn merge_approval(
    approved: &CapabilitySet,
    new: &CapabilitySet,
    changes: &BTreeMap<String, CapabilityChange>,
    approve: bool,
) -> CapabilitySet {
    let none = Capabilities::default();
    let mut out = CapabilitySet::default();
    for (name, now) in &new.widgets {
        let mut caps = approved.widgets.get(name).unwrap_or(&none).intersect(now);
        if approve && let Some(change) = changes.get(name) {
            // Intersected with `new`: a stale change list never approves what is not declared.
            caps.extend(change.added.intersect(now));
        }
        if !caps.is_empty() {
            out.widgets.insert(name.clone(), caps);
        }
    }
    out
}

/// Widgets named by some section of `pages`, not in `used_elsewhere`, that no section that
/// is on uses. A section is on with `default: on` or when `on` holds `(page, section id)`.
pub(crate) fn section_only_off(
    pages: &[pharos_manifest::EntityPage],
    used_elsewhere: &BTreeSet<String>,
    on: &BTreeSet<(String, String)>,
) -> BTreeSet<String> {
    let mut used_by_on = BTreeSet::new();
    let mut in_sections = BTreeSet::new();
    for page in pages {
        for s in &page.spec.sections {
            in_sections.insert(s.widget.clone());
            let is_on = s.default == pharos_manifest::SectionDefault::On
                || on.contains(&(page.metadata.name.clone(), s.id.clone()));
            if is_on {
                used_by_on.insert(s.widget.clone());
            }
        }
    }
    in_sections
        .into_iter()
        .filter(|w| !used_elsewhere.contains(w) && !used_by_on.contains(w))
        .collect()
}

/// Stored manifests: name → JSON.
#[derive(Debug, Default)]
pub(crate) struct Snapshot {
    pub platform: Option<String>,
    pub widgets: BTreeMap<String, String>,
    pub dashboards: BTreeMap<String, String>,
    pub entity_pages: BTreeMap<String, String>,
}

/// A plan plus the manifests it would store: name → (repo-relative file, JSON).
#[derive(Debug)]
pub(crate) struct Pending {
    pub plan: SyncPlan,
    pub platform: Option<String>,
    pub widgets: BTreeMap<String, (String, String)>,
    pub dashboards: BTreeMap<String, (String, String)>,
    pub entity_pages: BTreeMap<String, (String, String)>,
    /// Empty when the repo does not load.
    pub catalog: pharos_manifest::catalog::Catalog,
}

pub(crate) fn diff(
    old: &BTreeMap<String, String>,
    new: &BTreeMap<String, (String, String)>,
) -> Changes {
    let mut changes = Changes::default();
    for (name, (_, manifest)) in new {
        match old.get(name) {
            None => changes.added.push(name.clone()),
            Some(prev) if prev != manifest => changes.changed.push(name.clone()),
            Some(_) => {}
        }
    }
    changes.removed = old
        .keys()
        .filter(|n| !new.contains_key(*n))
        .cloned()
        .collect();
    changes
}

#[cfg(test)]
mod tests {
    use super::*;
    use pharos_manifest::Capabilities;
    use std::collections::BTreeSet;

    fn set(entries: &[(&str, &[&str], &[&str])]) -> CapabilitySet {
        let strs = |v: &[&str]| v.iter().map(|s| s.to_string()).collect();
        CapabilitySet {
            widgets: entries
                .iter()
                .map(|(n, hosts, paths)| {
                    (
                        n.to_string(),
                        Capabilities {
                            hosts: strs(hosts),
                            paths: strs(paths),
                            ..Default::default()
                        },
                    )
                })
                .collect(),
        }
    }

    fn hosts(of: &[&str]) -> BTreeSet<String> {
        of.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn changes_list_only_unseen_additions() {
        let approved = set(&[("a", &["h1"], &[])]);
        let seen = set(&[("a", &["h1", "h2"], &[])]);
        let new = set(&[("a", &["h1", "h2", "h3"], &[])]);
        let changes = capability_changes(&approved, &seen, &new, &BTreeSet::new());
        assert_eq!(changes["a"].added.hosts, hosts(&["h3"]));
        assert!(changes["a"].removed.is_empty());
    }

    #[test]
    fn removals_are_reported_without_additions() {
        let approved = set(&[("a", &["h1", "h2"], &[])]);
        let new = set(&[("a", &["h1"], &[])]);
        let changes =
            capability_changes(&approved, &CapabilitySet::default(), &new, &BTreeSet::new());
        assert!(changes["a"].added.is_empty());
        assert_eq!(changes["a"].removed.hosts, hosts(&["h2"]));
    }

    #[test]
    fn new_widget_is_all_added_and_containers_are_skipped() {
        let new = set(&[("leaf", &[], &["p"]), ("box", &[], &["p"])]);
        let containers = BTreeSet::from(["box".to_string()]);
        let empty = CapabilitySet::default();
        let changes = capability_changes(&empty, &empty, &new, &containers);
        assert_eq!(changes.keys().collect::<Vec<_>>(), ["leaf"]);
        assert_eq!(changes["leaf"].added.paths, hosts(&["p"]));
    }

    #[test]
    fn merge_without_approval_shrinks_but_never_grows() {
        let approved = set(&[("a", &["h1", "h2"], &[])]);
        let new = set(&[("a", &["h1", "h3"], &[])]);
        let changes =
            capability_changes(&approved, &CapabilitySet::default(), &new, &BTreeSet::new());
        assert_eq!(
            merge_approval(&approved, &new, &changes, false),
            set(&[("a", &["h1"], &[])])
        );
    }

    #[test]
    fn merge_with_approval_adds_only_the_listed_additions() {
        let approved = set(&[("a", &["h1"], &[])]);
        let seen = set(&[("a", &["h1", "h2"], &[])]);
        let new = set(&[("a", &["h1", "h2", "h3"], &[])]);
        let changes = capability_changes(&approved, &seen, &new, &BTreeSet::new());
        assert_eq!(
            merge_approval(&approved, &new, &changes, true),
            set(&[("a", &["h1", "h3"], &[])])
        );
    }

    #[test]
    fn merge_never_approves_what_new_does_not_declare() {
        let approved = CapabilitySet::default();
        let stale = set(&[("a", &["h1", "h2"], &[])]);
        let new = set(&[("a", &["h1"], &[])]);
        let changes = capability_changes(
            &approved,
            &CapabilitySet::default(),
            &stale,
            &BTreeSet::new(),
        );
        assert_eq!(
            merge_approval(&approved, &new, &changes, true),
            set(&[("a", &["h1"], &[])])
        );
    }

    #[test]
    fn diffs_by_name_and_content() {
        let old = BTreeMap::from([
            ("a".into(), "1".into()),
            ("b".into(), "1".into()),
            ("c".into(), "1".into()),
        ]);
        let new = BTreeMap::from([
            ("a".into(), ("f".into(), "1".into())),
            ("b".into(), ("f".into(), "2".into())),
            ("d".into(), ("f".into(), "1".into())),
        ]);
        assert_eq!(
            diff(&old, &new),
            Changes {
                added: vec!["d".into()],
                removed: vec!["c".into()],
                changed: vec!["b".into()],
            }
        );
    }

    fn page(name: &str, sections: &str) -> pharos_manifest::EntityPage {
        serde_yaml_ng::from_str(&format!(
            "apiVersion: pharos.io/v1alpha1\nkind: EntityPage\nmetadata: {{ name: {name} }}\nspec:\n  for: {{ kind: component }}\n  sections:\n{sections}"
        ))
        .unwrap()
    }

    fn names(of: &[&str]) -> BTreeSet<String> {
        of.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn section_only_off_widgets() {
        let pages = [page(
            "p",
            "    - { id: x, title: X, widget: off-w }\n    - { id: y, title: Y, widget: on-w, default: on }\n    - { id: z, title: Z, widget: chosen-w }\n    - { id: d, title: D, widget: dash-w }\n",
        )];
        let on = [("p".to_string(), "z".to_string())].into();
        assert_eq!(
            section_only_off(&pages, &names(&["dash-w"]), &on),
            names(&["off-w"])
        );
    }

    #[test]
    fn a_widget_any_on_section_uses_is_not_skipped() {
        let pages = [
            page("p", "    - { id: x, title: X, widget: w }\n"),
            page("q", "    - { id: x, title: X, widget: w, default: on }\n"),
        ];
        assert!(section_only_off(&pages, &BTreeSet::new(), &BTreeSet::new()).is_empty());
        // The same id on another page doesn't count.
        let pages = [page("p", "    - { id: x, title: X, widget: w }\n")];
        let on = [("q".to_string(), "x".to_string())].into();
        assert_eq!(
            section_only_off(&pages, &BTreeSet::new(), &on),
            names(&["w"])
        );
    }

    #[test]
    fn a_plan_that_skips_widgets_is_not_up_to_date() {
        let plan = SyncPlan {
            from_commit: Some("a".into()),
            to_commit: "a".into(),
            platform_changed: false,
            widgets: Changes::default(),
            dashboards: Changes::default(),
            entity_pages: Changes::default(),
            catalog: Changes::default(),
            diagnostics: Vec::new(),
            capabilities: CapabilitySet::default(),
            capability_hash: String::new(),
            capability_changes: BTreeMap::new(),
            needs_consent: false,
            skipped: Vec::new(),
        };
        assert!(plan.is_up_to_date());
        // Applying it records what the skipped widgets now declare as seen.
        let plan = SyncPlan {
            skipped: vec!["sec-http".into()],
            ..plan
        };
        assert!(!plan.is_up_to_date());
    }
}
