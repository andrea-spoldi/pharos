use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const API_VERSION: &str = "pharos.io/v1alpha1";

/// Kubernetes-style envelope shared by every kind.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Manifest<S> {
    pub api_version: String,
    pub kind: String,
    pub metadata: Metadata,
    pub spec: S,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Metadata {
    pub name: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
}

pub type Platform = Manifest<PlatformSpec>;
pub type Widget = Manifest<WidgetSpec>;
pub type Dashboard = Manifest<DashboardSpec>;
pub type EntityPage = Manifest<EntityPageSpec>;

// ── Platform ────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct PlatformSpec {
    /// Asked once per user; available to widgets as `{{ user.<key> }}`.
    #[serde(default)]
    pub inputs: BTreeMap<String, InputDef>,
    #[serde(default)]
    pub secrets: Vec<SecretDef>,
    /// Widget discovery root, relative to the repo root.
    #[serde(default = "default_widgets_dir")]
    pub widgets: String,
    /// Dashboard discovery root, relative to the repo root.
    #[serde(default = "default_dashboards_dir")]
    pub dashboards: String,
    /// Where users report a widget's new permissions to the platform team.
    #[serde(default)]
    pub support: Option<Support>,
    /// The software catalog (Backstage descriptors).
    #[serde(default)]
    pub catalog: CatalogSettings,
    /// EntityPage discovery root, relative to the repo root.
    #[serde(rename = "entityPages", default = "default_entity_pages_dir")]
    pub entity_pages: String,
}

fn default_entity_pages_dir() -> String {
    "entity-pages/".into()
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct CatalogSettings {
    /// Catalog discovery root, relative to the repo root.
    #[serde(default = "default_catalog_dir")]
    pub path: String,
    /// `{{ user.<key> }}` naming the platform input that holds the user's team (a group).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team: Option<String>,
}

/// The input key `settings.team` points at, when it is exactly one `{{ user.<key> }}`.
pub fn team_input(settings: &CatalogSettings) -> Option<&str> {
    let team = settings.team.as_deref()?;
    let inner = team.trim().strip_prefix("{{")?.strip_suffix("}}")?;
    if inner.contains("{{") || inner.contains("}}") {
        return None;
    }
    let key = inner.trim().strip_prefix("user.")?;
    let [r] = crate::template::refs(team).ok()?.try_into().ok()?;
    (r.namespace == crate::template::Namespace::User && r.key == key).then_some(key)
}

impl Default for CatalogSettings {
    fn default() -> Self {
        CatalogSettings {
            path: default_catalog_dir(),
            team: None,
        }
    }
}

fn default_catalog_dir() -> String {
    "catalog/".into()
}

/// Contact channel for the platform team; reporting opens it, it never sends anything itself.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum Support {
    Github { repo: String },
    Gitlab { repo: String },
    Email { address: String },
}

fn default_widgets_dir() -> String {
    "widgets/".into()
}

fn default_dashboards_dir() -> String {
    "dashboards/".into()
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct InputDef {
    #[serde(rename = "type")]
    pub kind: InputType,
    /// Absent means "not required" for setup, but only an explicit `false` marks the input
    /// optional for D-045 (a command arg using it is dropped while it has no value).
    #[serde(default)]
    pub required: Option<bool>,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub default: Option<String>,
    /// Static choices for `type: enum`.
    #[serde(default)]
    pub values: Vec<String>,
    /// Catalog directory feeding the choices for `type: enum` (with `field`).
    #[serde(default)]
    pub from: Option<String>,
    #[serde(default)]
    pub field: Option<String>,
}

impl InputDef {
    /// `required: true`: setup asks for it before the widget runs.
    pub fn is_required(&self) -> bool {
        self.required == Some(true)
    }

    /// `required: false` written out: a command arg using it may be dropped (D-045).
    pub fn is_optional(&self) -> bool {
        self.required == Some(false)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum InputType {
    String,
    Enum,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct SecretDef {
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
}

// ── Widget ──────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct WidgetSpec {
    /// Absent for static (view-only) widgets.
    #[serde(default)]
    pub source: Option<Source>,
    #[serde(default)]
    pub refresh: Option<String>,
    /// Per-placement inputs; available as `{{ inputs.<key> }}`.
    #[serde(default)]
    pub inputs: BTreeMap<String, InputDef>,
    /// Leaf widgets render a view; containers have none.
    #[serde(default)]
    pub view: Option<View>,
    /// Container widgets compose child widgets (by name) on a grid.
    #[serde(default)]
    pub widgets: Vec<Placement>,
    /// Only widens what is derived from `source`.
    #[serde(default)]
    pub permissions: Permissions,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum Source {
    File {
        /// Relative to the widget directory; must stay inside the repo.
        path: String,
        #[serde(default)]
        glob: Option<String>,
        /// Dot path to the value whose items become rows (e.g. `items`); an object or scalar gives one row.
        #[serde(default)]
        rows: Option<String>,
    },
    Command {
        executable: String,
        #[serde(default)]
        args: Vec<String>,
        #[serde(default)]
        timeout: Option<String>,
        /// Dot path to the value whose items become rows (e.g. `items`); an object or scalar gives one row.
        #[serde(default)]
        rows: Option<String>,
    },
    Http {
        url: String,
        #[serde(default)]
        method: HttpMethod,
        #[serde(default)]
        headers: BTreeMap<String, String>,
        /// Dot path to the value whose items become rows (e.g. `items`); an object or scalar gives one row.
        #[serde(default)]
        rows: Option<String>,
    },
}

impl Source {
    /// The optional row selector. Pure data: never changes derived capabilities.
    pub fn rows(&self) -> Option<&str> {
        match self {
            Source::File { rows, .. }
            | Source::Command { rows, .. }
            | Source::Http { rows, .. } => rows.as_deref(),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "UPPERCASE")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum HttpMethod {
    #[default]
    Get,
    Post,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct View {
    #[serde(rename = "type")]
    pub kind: ViewType,
    #[serde(default)]
    pub columns: Vec<Column>,
    /// Static markdown body for `type: markdown` widgets without a source.
    #[serde(default)]
    pub content: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum ViewType {
    Table,
    List,
    Card,
    Kv,
    Raw,
    Markdown,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Column {
    /// Dot path into each row, e.g. `metadata.name`.
    pub field: String,
    #[serde(default)]
    pub label: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Permissions {
    /// Extra origins, e.g. `https://gitlab.acme`.
    #[serde(default)]
    pub hosts: Vec<String>,
}

// ── Dashboard ───────────────────────────────────────────────────────────────

/// Dashboards lay widgets out on a grid this many columns wide.
pub const GRID_COLUMNS: u32 = 12;

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct DashboardSpec {
    #[serde(default)]
    pub widgets: Vec<Placement>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Placement {
    pub widget: String,
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    #[serde(default)]
    pub inputs: BTreeMap<String, String>,
}

// ── EntityPage ──────────────────────────────────────────────────────────────

/// Optional sections for the entity pages of one catalog kind (and type).
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct EntityPageSpec {
    #[serde(rename = "for")]
    pub target: EntityPageTarget,
    #[serde(default)]
    pub sections: Vec<Section>,
    #[serde(default)]
    pub presets: Vec<Preset>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct EntityPageTarget {
    /// Catalog kind, any case (`Component`).
    pub kind: String,
    /// `spec.type`; a page with a type wins over one without.
    #[serde(rename = "type", default)]
    pub spec_type: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Section {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub group: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    /// An ordinary Widget manifest, by name.
    pub widget: String,
    /// Columns out of 12.
    #[serde(default = "default_section_width")]
    pub width: u32,
    /// Shown only when the entity has this annotation.
    #[serde(default)]
    pub when: Option<SectionWhen>,
    #[serde(default)]
    pub default: SectionDefault,
}

fn default_section_width() -> u32 {
    GRID_COLUMNS
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct SectionWhen {
    pub annotation: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum SectionDefault {
    On,
    #[default]
    Off,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Preset {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub sections: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(yaml: &str) -> Result<Source, serde_yaml_ng::Error> {
        serde_yaml_ng::from_str(yaml)
    }

    const PAGE: &str = r#"apiVersion: pharos.io/v1alpha1
kind: EntityPage
metadata: { name: component }
spec:
  for: { kind: Component }
  sections:
    - id: pipelines
      title: CI/CD
      group: Delivery
      description: Recent pipelines on the default branch.
      widget: entity-pipelines
      width: 7
      when: { annotation: gitlab.com/project-id }
      default: on
    - { id: docs, title: Docs, widget: entity-docs }
  presets:
    - { id: ownership, title: Ownership, description: "Baseline only", sections: [] }
    - { id: developer, title: Developer, sections: [pipelines, docs] }
    - { id: oncall, title: On-call, sections: [docs] }
"#;

    #[test]
    fn entity_page_parses() {
        let page: EntityPage = serde_yaml_ng::from_str(PAGE).unwrap();
        let s = &page.spec.sections;
        assert_eq!(page.spec.target.kind, "Component");
        assert_eq!(page.spec.target.spec_type, None);
        assert_eq!(s[0].default, SectionDefault::On);
        assert_eq!(s[0].width, 7);
        assert_eq!(
            s[0].when.as_ref().map(|w| w.annotation.as_str()),
            Some("gitlab.com/project-id")
        );
        assert_eq!(s[1].width, 12);
        assert_eq!(s[1].default, SectionDefault::Off);
        assert_eq!(page.spec.presets.len(), 3);
        assert_eq!(page.spec.presets[1].sections, ["pipelines", "docs"]);
        let bogus = PAGE.replace(
            "width: 7",
            "width: 7
      bogus: 1",
        );
        assert!(serde_yaml_ng::from_str::<EntityPage>(&bogus).is_err());
    }

    #[test]
    fn source_rows_parses_for_each_type() {
        for base in [
            "type: file\npath: data/",
            "type: command\nexecutable: kubectl",
            "type: http\nurl: https://x.example/api",
        ] {
            let with = parse(&format!("{base}\nrows: items")).unwrap();
            assert_eq!(with.rows(), Some("items"), "{base}");
            let without = parse(base).unwrap();
            assert_eq!(without.rows(), None, "{base}");
            assert!(parse(&format!("{base}\nbogus: 1")).is_err(), "{base}");
        }
    }
}
