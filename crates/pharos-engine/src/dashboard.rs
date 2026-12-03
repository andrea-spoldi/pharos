//! Platform dashboards as the UI renders them: each placement with its widget and status.

use crate::settings::SetupState;
use pharos_manifest::{
    Capabilities, CapabilitySet, InputDef, InputType, Metadata, Namespace, Placement, Source,
    ViewType, Widget, template_refs,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// What a placement can show, decided here so the frontend never decides what runs.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum PlacementStatus {
    /// The dashboard names a widget that is not in the snapshot.
    Missing,
    /// Declares capabilities the user has not approved; `added` is all of them.
    NeedsApproval {
        added: Capabilities,
    },
    /// `user.*` inputs and secrets the placement or its source refers to, and the widget's own
    /// inputs that still need a value.
    NeedsSetup {
        inputs: Vec<String>,
        secrets: Vec<String>,
        /// The widget's own `spec.inputs` that have no value for this placement.
        placement_inputs: Vec<String>,
    },
    /// A part this version cannot run or render yet, e.g. `the kv view`.
    NotAvailable {
        feature: String,
    },
    /// No source; the view renders the manifest's own content.
    Static,
    Runnable,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct PlacementView {
    /// Row id of a user dashboard's placement at any depth, groups and their members
    /// included (what `remove_widget`/`rename_placement` take); `None` for platform
    /// placements and the children a composite widget expands into.
    pub id: Option<u32>,
    pub widget: String,
    /// True for a placement that holds children: a composite widget or a user group.
    pub container: bool,
    /// A user group's title; `None` for widget placements (the frontend uses the manifest title).
    pub title: Option<String>,
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    pub manifest: Option<Widget>,
    /// Manifest-style values for the widget's inputs: the dashboard YAML's, or for a user
    /// placement those Duplicate copied. May hold `{{ user.* }}` templates.
    pub inputs: BTreeMap<String, String>,
    /// Plain values the user typed for this placement; they win over `inputs`. Empty for
    /// platform placements and the children a composite widget expands into.
    pub typed_inputs: BTreeMap<String, String>,
    pub status: PlacementStatus,
    /// For runnable file widgets: what is read, relative to the repo root.
    pub reads: Option<String>,
    /// For container widgets: the child placements, expanded recursively. Empty for leaves.
    pub children: Vec<PlacementView>,
}

/// A top-level placement's new grid geometry, as sent by the dashboard editor.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PlacementGeometry {
    /// `PlacementView::id` of a top-level placement.
    pub placement_id: u32,
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

/// Where a dashboard comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum Origin {
    Platform,
    User,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct DashboardView {
    /// `p:<name>` for platform dashboards.
    pub id: String,
    pub origin: Origin,
    pub editable: bool,
    pub metadata: Metadata,
    pub placements: Vec<PlacementView>,
}

/// Precedence: missing, needs approval, needs setup, not available, static, runnable.
/// `needsSetup` lists only what `setup` doesn't provide yet. `typed` are the values the user
/// typed for this placement; `choices` gives an enum input's current choices.
pub(crate) fn placement_status(
    widget: Option<&Widget>,
    placement: &Placement,
    typed: &BTreeMap<String, String>,
    setup: &SetupState,
    pending: &CapabilitySet,
    choices: &dyn Fn(&InputDef) -> Vec<String>,
) -> PlacementStatus {
    let Some(widget) = widget else {
        return PlacementStatus::Missing;
    };
    if let Some(added) = pending
        .widgets
        .get(&widget.metadata.name)
        .filter(|c| !c.is_empty())
    {
        return PlacementStatus::NeedsApproval {
            added: added.clone(),
        };
    }
    let (mut inputs, mut secrets) = setup_refs(widget, placement, &setup.optional);
    inputs.retain(|k| !setup.inputs.contains(k));
    secrets.retain(|k| !setup.secrets.contains(k));
    let placement_inputs = missing_placement_inputs(widget, placement, typed, choices);
    if !inputs.is_empty() || !secrets.is_empty() || !placement_inputs.is_empty() {
        return PlacementStatus::NeedsSetup {
            inputs: inputs.into_iter().collect(),
            secrets: secrets.into_iter().collect(),
            placement_inputs,
        };
    }
    // Containers have no view; their status comes from `container_status`.
    let Some(view) = widget.spec.view.as_ref().map(|v| v.kind) else {
        return PlacementStatus::NotAvailable {
            feature: "a widget without a view".to_string(),
        };
    };
    let unavailable = match (&widget.spec.source, view) {
        (
            Some(_),
            ViewType::Table
            | ViewType::List
            | ViewType::Card
            | ViewType::Raw
            | ViewType::Kv
            | ViewType::Markdown,
        ) => None,
        (None, ViewType::Kv) => Some("a kv view without a data source".to_string()),
        (None, ViewType::Markdown) => return PlacementStatus::Static,
        (_, other) => Some(format!("the {} view", view_name(other))),
    };
    match unavailable {
        Some(feature) => PlacementStatus::NotAvailable { feature },
        None => PlacementStatus::Runnable,
    }
}

/// Status of a container placement from its (already expanded) children.
///
/// `Runnable` if any descendant leaf is runnable (a child container is itself `Runnable`
/// exactly then); otherwise the child status that wins by `placement_status` precedence
/// (missing, needs approval, needs setup, not available, static). `Missing` when the widget is
/// absent from the snapshot; a container with no children is `Static`.
pub(crate) fn container_status(widget_exists: bool, children: &[PlacementView]) -> PlacementStatus {
    if !widget_exists {
        return PlacementStatus::Missing;
    }
    if children
        .iter()
        .any(|c| c.status == PlacementStatus::Runnable)
    {
        return PlacementStatus::Runnable;
    }
    children
        .iter()
        .map(|c| &c.status)
        .min_by_key(|s| rank(s))
        .cloned()
        .unwrap_or(PlacementStatus::Static)
}

fn rank(status: &PlacementStatus) -> u8 {
    match status {
        PlacementStatus::Missing => 0,
        PlacementStatus::NeedsApproval { .. } => 1,
        PlacementStatus::NeedsSetup { .. } => 2,
        PlacementStatus::NotAvailable { .. } => 3,
        PlacementStatus::Static => 4,
        PlacementStatus::Runnable => 5,
    }
}

/// The widget's declared inputs with no usable value, sorted: no typed value (an enum one must
/// still be among the choices), no copied value and no default. An input marked
/// `required: false` that only command args use is left out: the arg is dropped (D-045).
fn missing_placement_inputs(
    widget: &Widget,
    placement: &Placement,
    typed: &BTreeMap<String, String>,
    choices: &dyn Fn(&InputDef) -> Vec<String>,
) -> Vec<String> {
    let outside_args = || -> BTreeSet<String> {
        let mut templates: Vec<&str> = placement.inputs.values().map(String::as_str).collect();
        if let Some(Source::Http { url, headers, .. }) = &widget.spec.source {
            templates.push(url);
            templates.extend(headers.values().map(String::as_str));
        }
        templates
            .into_iter()
            .flat_map(|t| template_refs(t).unwrap_or_default())
            .filter(|r| r.namespace == Namespace::Inputs)
            .map(|r| r.key)
            .collect()
    };
    let mut used_outside_args = None;
    let mut missing = Vec::new();
    for (key, def) in &widget.spec.inputs {
        if let Some(value) = typed.get(key) {
            if def.kind == InputType::Enum && !choices(def).contains(value) {
                missing.push(key.clone());
            }
            continue;
        }
        // An empty copied value counts as no value.
        let copied = placement
            .inputs
            .get(key)
            .is_some_and(|v| !v.trim().is_empty());
        if copied || def.default.is_some() {
            continue;
        }
        if def.is_optional()
            && !used_outside_args
                .get_or_insert_with(outside_args)
                .contains(key)
        {
            continue;
        }
        missing.push(key.clone());
    }
    missing
}

/// `user.*` keys and `secrets.*` names in the placement inputs and the templated source
/// fields. File paths are literal (D-010); a template that does not parse adds nothing,
/// because lint already refuses it. An `optional` user input used directly in a command arg
/// is not counted: that arg is dropped while the input has no value (D-045).
fn setup_refs(
    widget: &Widget,
    placement: &Placement,
    optional: &BTreeSet<String>,
) -> (BTreeSet<String>, BTreeSet<String>) {
    let mut templates: Vec<(&str, bool)> = placement
        .inputs
        .values()
        .map(|t| (t.as_str(), false))
        .collect();
    match &widget.spec.source {
        Some(Source::Http { url, headers, .. }) => {
            templates.push((url, false));
            templates.extend(headers.values().map(|h| (h.as_str(), false)));
        }
        Some(Source::Command { args, .. }) => {
            templates.extend(args.iter().map(|a| (a.as_str(), true)));
        }
        Some(Source::File { .. }) | None => {}
    }
    let (mut inputs, mut secrets) = (BTreeSet::new(), BTreeSet::new());
    for (r, in_arg) in templates.into_iter().flat_map(|(t, in_arg)| {
        template_refs(t)
            .unwrap_or_default()
            .into_iter()
            .map(move |r| (r, in_arg))
    }) {
        match r.namespace {
            Namespace::User if in_arg && optional.contains(&r.key) => false,
            Namespace::User => inputs.insert(r.key),
            Namespace::Secrets => secrets.insert(r.key),
            // Entity values come from the catalog, never from setup.
            Namespace::Inputs | Namespace::Env | Namespace::Entity | Namespace::Annotations => {
                false
            }
        };
    }
    (inputs, secrets)
}

fn view_name(view: ViewType) -> &'static str {
    match view {
        ViewType::Table => "table",
        ViewType::List => "list",
        ViewType::Card => "card",
        ViewType::Kv => "kv",
        ViewType::Raw => "raw",
        ViewType::Markdown => "markdown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn widget(spec: &str) -> Widget {
        serde_yaml_ng::from_str(&format!(
            "apiVersion: pharos.io/v1alpha1\nkind: Widget\nmetadata: {{ name: w }}\nspec:\n{spec}"
        ))
        .unwrap()
    }

    fn placement(inputs: &[(&str, &str)]) -> Placement {
        Placement {
            widget: "w".into(),
            x: 0,
            y: 0,
            w: 4,
            h: 2,
            inputs: inputs
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect::<BTreeMap<_, _>>(),
        }
    }

    fn status_of(
        widget: Option<&Widget>,
        placement: &Placement,
        setup: &SetupState,
        pending: &CapabilitySet,
    ) -> PlacementStatus {
        placement_status(widget, placement, &BTreeMap::new(), setup, pending, &|_| {
            Vec::new()
        })
    }

    fn not_available(feature: &str) -> PlacementStatus {
        PlacementStatus::NotAvailable {
            feature: feature.into(),
        }
    }

    const FILE_TABLE: &str = "  source: { type: file, path: data/ }\n  view: { type: table }\n";

    #[test]
    fn missing_widget_is_missing() {
        assert_eq!(
            status_of(
                None,
                &placement(&[]),
                &SetupState::default(),
                &CapabilitySet::default()
            ),
            PlacementStatus::Missing
        );
    }

    #[test]
    fn needs_approval_outranks_needs_setup() {
        let w = widget(concat!(
            "  source: { type: http, url: \"https://g.example/{{ user.team }}\" }\n",
            "  view: { type: table }\n",
        ));
        let mut pending = CapabilitySet::default();
        pending.widgets.insert(
            "w".into(),
            Capabilities {
                hosts: ["https://g.example".to_string()].into(),
                ..Default::default()
            },
        );
        let status = status_of(Some(&w), &placement(&[]), &SetupState::default(), &pending);
        assert!(
            matches!(&status, PlacementStatus::NeedsApproval { added } if added.hosts.contains("https://g.example")),
            "{status:?}"
        );
        assert_eq!(rank(&status), 1);
    }

    #[test]
    fn optional_input_needs_setup_only_outside_command_args() {
        let optional = SetupState {
            optional: ["profile".to_string()].into(),
            ..SetupState::default()
        };
        let cmd = widget(concat!(
            "  source: { type: command, executable: aws, args: [\"--profile={{ user.profile }}\"] }\n",
            "  view: { type: raw }\n",
        ));
        assert_eq!(
            status_of(
                Some(&cmd),
                &placement(&[]),
                &optional,
                &CapabilitySet::default()
            ),
            PlacementStatus::Runnable
        );
        let http = widget(concat!(
            "  source: { type: http, url: \"https://h.dev/{{ user.profile }}\" }\n",
            "  view: { type: raw }\n",
        ));
        assert!(matches!(
            status_of(
                Some(&http),
                &placement(&[]),
                &optional,
                &CapabilitySet::default()
            ),
            PlacementStatus::NeedsSetup { .. }
        ));
    }

    #[test]
    fn needs_setup_from_placement_and_source() {
        let w = widget(concat!(
            "  source:\n",
            "    type: http\n",
            "    url: \"https://g.example/{{ inputs.project }}\"\n",
            "    headers: { PRIVATE-TOKEN: \"{{ secrets.GITLAB_TOKEN }}\" }\n",
            "  view: { type: table }\n",
        ));
        let p = placement(&[("project", "acme%2F{{ user.team }}")]);
        assert_eq!(
            status_of(
                Some(&w),
                &p,
                &SetupState::default(),
                &CapabilitySet::default()
            ),
            PlacementStatus::NeedsSetup {
                inputs: vec!["team".into()],
                secrets: vec!["GITLAB_TOKEN".into()],
                placement_inputs: vec![],
            }
        );
    }

    #[test]
    fn dedupes_and_sorts_setup_refs() {
        let w = widget(FILE_TABLE);
        let p = placement(&[
            ("a", "{{ user.zed }}{{ user.team }}"),
            ("b", "{{ user.team }}"),
        ]);
        assert_eq!(
            status_of(
                Some(&w),
                &p,
                &SetupState::default(),
                &CapabilitySet::default()
            ),
            PlacementStatus::NeedsSetup {
                inputs: vec!["team".into(), "zed".into()],
                secrets: vec![],
                placement_inputs: vec![],
            }
        );
    }

    #[test]
    fn command_and_http_run() {
        let cmd =
            widget("  source: { type: command, executable: kubectl }\n  view: { type: raw }\n");
        let http = widget(
            "  source: { type: http, url: \"https://g.example/x\" }\n  view: { type: table }\n",
        );
        let p = placement(&[]);
        assert_eq!(
            status_of(
                Some(&cmd),
                &p,
                &SetupState::default(),
                &CapabilitySet::default()
            ),
            PlacementStatus::Runnable
        );
        assert_eq!(
            status_of(
                Some(&http),
                &p,
                &SetupState::default(),
                &CapabilitySet::default()
            ),
            PlacementStatus::Runnable
        );
    }

    #[test]
    fn markdown_with_source_is_runnable() {
        let kv = widget("  source: { type: file, path: data/ }\n  view: { type: kv }\n");
        assert_eq!(
            status_of(
                Some(&kv),
                &placement(&[]),
                &SetupState::default(),
                &CapabilitySet::default()
            ),
            PlacementStatus::Runnable
        );
        let md = widget("  source: { type: file, path: data/ }\n  view: { type: markdown }\n");
        assert_eq!(
            status_of(
                Some(&md),
                &placement(&[]),
                &SetupState::default(),
                &CapabilitySet::default()
            ),
            PlacementStatus::Runnable
        );
    }

    #[test]
    fn kv_without_source_is_not_available() {
        let kv = widget("  view: { type: kv }\n");
        assert_eq!(
            status_of(
                Some(&kv),
                &placement(&[]),
                &SetupState::default(),
                &CapabilitySet::default()
            ),
            not_available("a kv view without a data source")
        );
    }

    #[test]
    fn static_markdown_is_static_and_file_table_runs() {
        let md = widget("  view: { type: markdown, content: \"# Hi\" }\n");
        let table = widget("  view: { type: table }\n");
        let p = placement(&[]);
        assert_eq!(
            status_of(
                Some(&md),
                &p,
                &SetupState::default(),
                &CapabilitySet::default()
            ),
            PlacementStatus::Static
        );
        assert_eq!(
            status_of(
                Some(&table),
                &p,
                &SetupState::default(),
                &CapabilitySet::default()
            ),
            not_available("the table view")
        );
        assert_eq!(
            status_of(
                Some(&widget(FILE_TABLE)),
                &p,
                &SetupState::default(),
                &CapabilitySet::default()
            ),
            PlacementStatus::Runnable
        );
    }

    #[test]
    fn set_refs_are_not_needed() {
        let w = widget(concat!(
            "  source:\n",
            "    type: http\n",
            "    url: \"https://g.example/{{ inputs.project }}\"\n",
            "    headers: { PRIVATE-TOKEN: \"{{ secrets.GITLAB_TOKEN }}\" }\n",
            "  view: { type: table }\n",
        ));
        let p = placement(&[("project", "acme%2F{{ user.team }}")]);
        let all = SetupState {
            inputs: ["team".to_string()].into(),
            secrets: ["GITLAB_TOKEN".to_string()].into(),
            ..SetupState::default()
        };
        assert_eq!(
            status_of(Some(&w), &p, &all, &CapabilitySet::default()),
            PlacementStatus::Runnable
        );
        let team_only = SetupState {
            inputs: ["team".to_string()].into(),
            ..SetupState::default()
        };
        assert_eq!(
            status_of(Some(&w), &p, &team_only, &CapabilitySet::default()),
            PlacementStatus::NeedsSetup {
                inputs: vec![],
                secrets: vec!["GITLAB_TOKEN".into()],
                placement_inputs: vec![],
            }
        );
    }

    fn child(status: PlacementStatus) -> PlacementView {
        PlacementView {
            id: None,
            widget: "c".into(),
            container: false,
            title: None,
            x: 0,
            y: 0,
            w: 1,
            h: 1,
            manifest: None,
            inputs: BTreeMap::new(),
            typed_inputs: BTreeMap::new(),
            status,
            reads: None,
            children: vec![],
        }
    }

    #[test]
    fn container_status_precedence() {
        let setup = PlacementStatus::NeedsSetup {
            inputs: vec!["team".into()],
            secrets: vec![],
            placement_inputs: vec![],
        };
        let n_a = not_available("a kv view without a data source");
        let status = |exists, kids: Vec<PlacementStatus>| {
            let kids: Vec<_> = kids.into_iter().map(child).collect();
            container_status(exists, &kids)
        };
        let runnable = PlacementStatus::Runnable;
        assert_eq!(
            status(false, vec![runnable.clone()]),
            PlacementStatus::Missing
        );
        assert_eq!(
            status(true, vec![setup.clone(), runnable.clone()]),
            PlacementStatus::Runnable
        );
        assert_eq!(
            status(
                true,
                vec![PlacementStatus::Static, n_a.clone(), setup.clone()]
            ),
            setup
        );
        assert_eq!(
            status(true, vec![PlacementStatus::Static, n_a.clone()]),
            n_a
        );
        assert_eq!(
            status(true, vec![PlacementStatus::Missing, n_a]),
            PlacementStatus::Missing
        );
        assert_eq!(status(true, vec![]), PlacementStatus::Static);
    }

    fn input_status(
        inputs: &str,
        source: &str,
        copied: &[(&str, &str)],
        typed: &[(&str, &str)],
        choices: &[&str],
    ) -> PlacementStatus {
        let w = widget(&format!(
            "  inputs:\n{inputs}{source}  view: {{ type: raw }}\n"
        ));
        let typed: BTreeMap<String, String> = typed
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        let choices: Vec<String> = choices.iter().map(|c| c.to_string()).collect();
        placement_status(
            Some(&w),
            &placement(copied),
            &typed,
            &SetupState::default(),
            &CapabilitySet::default(),
            &|_| choices.clone(),
        )
    }

    fn needs(keys: &[&str]) -> PlacementStatus {
        PlacementStatus::NeedsSetup {
            inputs: vec![],
            secrets: vec![],
            placement_inputs: keys.iter().map(|k| k.to_string()).collect(),
        }
    }

    const CMD_ARG: &str =
        "  source: { type: command, executable: echo, args: [\"{{ inputs.ns }}\"] }\n";
    const HTTP_URL: &str = "  source: { type: http, url: \"https://h.dev/{{ inputs.ns }}\" }\n";

    #[test]
    fn missing_required_placement_input_needs_setup() {
        let inputs =
            "    zed: { type: string, required: true }\n    ns: { type: string, required: true }\n";
        assert_eq!(
            input_status(inputs, CMD_ARG, &[], &[], &[]),
            needs(&["ns", "zed"])
        );
    }

    #[test]
    fn input_without_required_needs_setup() {
        let inputs = "    ns: { type: string }\n";
        assert_eq!(input_status(inputs, CMD_ARG, &[], &[], &[]), needs(&["ns"]));
    }

    #[test]
    fn optional_input_in_url_needs_setup() {
        let inputs = "    ns: { type: string, required: false }\n";
        assert_eq!(
            input_status(inputs, HTTP_URL, &[], &[], &[]),
            needs(&["ns"])
        );
    }

    #[test]
    fn optional_input_only_in_args_does_not() {
        let inputs = "    ns: { type: string, required: false }\n";
        assert_eq!(
            input_status(inputs, CMD_ARG, &[], &[], &[]),
            PlacementStatus::Runnable
        );
    }

    #[test]
    fn typed_copied_or_default_satisfies() {
        let inputs = "    ns: { type: string, required: true }\n";
        assert_eq!(
            input_status(inputs, CMD_ARG, &[], &[("ns", "x")], &[]),
            PlacementStatus::Runnable
        );
        assert_eq!(
            input_status(inputs, CMD_ARG, &[("ns", "{{ user.t }}")], &[], &[]),
            needs_user("t")
        );
        let with_default = "    ns: { type: string, required: true, default: dflt }\n";
        assert_eq!(
            input_status(with_default, CMD_ARG, &[], &[], &[]),
            PlacementStatus::Runnable
        );
    }

    #[test]
    fn empty_copied_value_is_missing() {
        let inputs = "    ns: { type: string, required: true }\n";
        for copied in ["", "   "] {
            assert_eq!(
                input_status(inputs, CMD_ARG, &[("ns", copied)], &[], &[]),
                needs(&["ns"]),
                "{copied:?}"
            );
        }
    }

    fn needs_user(key: &str) -> PlacementStatus {
        PlacementStatus::NeedsSetup {
            inputs: vec![key.into()],
            secrets: vec![],
            placement_inputs: vec![],
        }
    }

    #[test]
    fn typed_enum_must_be_a_current_choice() {
        let inputs = "    ns: { type: enum, values: [a, b], required: true }\n";
        assert_eq!(
            input_status(inputs, CMD_ARG, &[], &[("ns", "a")], &["a", "b"]),
            PlacementStatus::Runnable
        );
        assert_eq!(
            input_status(inputs, CMD_ARG, &[], &[("ns", "gone")], &["a", "b"]),
            needs(&["ns"])
        );
    }
}
