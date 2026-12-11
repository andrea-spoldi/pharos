//! IPC surface over `pharos_engine::Engine`. Every command runs on a blocking thread:
//! the engine shells out to git and holds a SQLite connection, and the lock must never
//! be taken on the main thread.

use pharos_engine::{
    BundledPlatform, ChoiceTarget, CommandError as RunCommandError, DashboardView, Engine,
    EngineError, EntityDetail, EntityFilter, EntitySections, EntitySummary, FileError, GitError,
    HttpError, PlacementGeometry, Report, SettingsView, Source, StoredKind, SyncPlan, WidgetData,
    WidgetSummary,
};
use pharos_manifest::{Platform, Widget};
use serde::Serialize;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use tauri::State;
use tauri_plugin_opener::OpenerExt;

pub struct AppState {
    engine: Arc<Mutex<Engine>>,
}

impl AppState {
    pub fn new(engine: Engine) -> Self {
        Self {
            engine: Arc::new(Mutex::new(engine)),
        }
    }
}

/// What the UI branches on; `message` is for display only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum ErrorKind {
    GitMissing,
    Git,
    GitTimedOut,
    SourceExists,
    NoSource,
    /// `connect_bundled` on a build without a built-in repo.
    NoBundledPlatform,
    InvalidBranch,
    NoPendingSync,
    LintErrors,
    /// The widget has capabilities its approved set does not cover yet.
    NeedsApproval,
    StalePlan,
    UnknownWidget,
    /// A dashboard id that does not exist.
    UnknownDashboard,
    /// A platform dashboard cannot be edited, renamed or deleted.
    ReadOnly,
    /// Only a leaf widget can be placed on a dashboard, not a container.
    NotALeaf,
    /// Static widget, or a source type not supported yet.
    NotRunnable,
    /// The widget has no pending capabilities, so there is nothing to report.
    NothingToReport,
    /// An input or secret the widget needs is not set.
    NeedsSetup,
    /// Outside the repo or not approved, or the server refused the credentials.
    PermissionDenied,
    /// The widget's files or response could not be read or parsed.
    DataError,
    /// The widget's host could not be reached (DNS, connection, TLS, timeout).
    Network,
    /// A command source's program is not in the Settings search path.
    ExecutableNotFound,
    /// A command source exited non-zero or timed out; `message` quotes its stderr.
    CommandFailed,
    /// A setting the platform repo does not declare.
    Undeclared,
    InvalidValue,
    /// Nothing is applied yet, so there is no platform to configure.
    NoPlatform,
    /// The OS keyring refused the change.
    Keyring,
    /// Not an entity reference like `kind:namespace/name`.
    BadRef,
    /// No catalog entity with that reference in the last applied sync.
    UnknownEntity,
    /// The entity has no such link, or it is not an http(s) URL.
    BadLink,
    Internal,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct CommandError {
    pub kind: ErrorKind,
    pub message: String,
}

impl From<EngineError> for CommandError {
    fn from(e: EngineError) -> Self {
        let kind = match &e {
            EngineError::Git(GitError::Missing) => ErrorKind::GitMissing,
            EngineError::Git(GitError::Failed { .. }) => ErrorKind::Git,
            EngineError::Git(GitError::TimedOut { .. }) => ErrorKind::GitTimedOut,
            EngineError::SourceExists => ErrorKind::SourceExists,
            EngineError::NoSource => ErrorKind::NoSource,
            EngineError::NoBundledPlatform => ErrorKind::NoBundledPlatform,
            EngineError::InvalidBranch(_) => ErrorKind::InvalidBranch,
            EngineError::NoPendingSync => ErrorKind::NoPendingSync,
            EngineError::LintErrors(_) => ErrorKind::LintErrors,
            EngineError::StalePlan => ErrorKind::StalePlan,
            EngineError::UnknownWidget(_) | EngineError::UnknownPlacement { .. } => {
                ErrorKind::UnknownWidget
            }
            EngineError::UnknownDashboard(..) => ErrorKind::UnknownDashboard,
            EngineError::ReadOnlyDashboard(..) => ErrorKind::ReadOnly,
            EngineError::NotALeaf(..) => ErrorKind::NotALeaf,
            EngineError::NoDataSource(_)
            | EngineError::NotAvailable(_)
            | EngineError::EntityOnly(_)
            | EngineError::UnknownSection(_)
            | EngineError::SectionUnavailable { .. }
            | EngineError::SectionOff(_)
            | EngineError::NoEntityPage(_)
            | EngineError::NoTeam => ErrorKind::NotRunnable,
            EngineError::NothingToReport(_) => ErrorKind::NothingToReport,
            EngineError::NeedsApproval(_) => ErrorKind::NeedsApproval,
            EngineError::NeedsSetup(_) | EngineError::MissingValue(_) => ErrorKind::NeedsSetup,
            EngineError::Http(e) if e.is_auth() => ErrorKind::PermissionDenied,
            EngineError::Http(HttpError::NotApproved(_)) => ErrorKind::PermissionDenied,
            EngineError::Http(HttpError::Request { .. }) => ErrorKind::Network,
            EngineError::Http(_) => ErrorKind::DataError,
            EngineError::File(FileError::Denied { .. } | FileError::NotApproved(_)) => {
                ErrorKind::PermissionDenied
            }
            EngineError::File(
                FileError::Glob(_)
                | FileError::Read { .. }
                | FileError::Parse { .. }
                | FileError::Rows(_),
            ) => ErrorKind::DataError,
            EngineError::Command(
                RunCommandError::NotApproved(_) | RunCommandError::InvalidExecutable(_),
            ) => ErrorKind::PermissionDenied,
            EngineError::Command(RunCommandError::NotFound { .. }) => ErrorKind::ExecutableNotFound,
            EngineError::Command(
                RunCommandError::Failed { .. } | RunCommandError::TimedOut { .. },
            ) => ErrorKind::CommandFailed,
            EngineError::Command(
                RunCommandError::TooLarge(_)
                | RunCommandError::Io { .. }
                | RunCommandError::Rows(_),
            ) => ErrorKind::DataError,
            EngineError::Db(_)
            | EngineError::Migration(_)
            | EngineError::Io(_)
            | EngineError::Template(_) => ErrorKind::Internal,
            EngineError::Undeclared(_) => ErrorKind::Undeclared,
            EngineError::InvalidValue { .. } => ErrorKind::InvalidValue,
            EngineError::NoPlatform => ErrorKind::NoPlatform,
            EngineError::Keyring { .. } => ErrorKind::Keyring,
            EngineError::BadRef(_) => ErrorKind::BadRef,
            EngineError::UnknownEntity(_) => ErrorKind::UnknownEntity,
            EngineError::UnknownLink { .. } | EngineError::UnsafeLink(_) => ErrorKind::BadLink,
        };
        Self {
            kind,
            message: e.to_string(),
        }
    }
}

type CmdResult<T> = Result<T, CommandError>;

fn internal(message: impl Into<String>) -> CommandError {
    CommandError {
        kind: ErrorKind::Internal,
        message: message.into(),
    }
}

/// Runs `f` against the engine on a blocking thread.
async fn with_engine<T, F>(state: State<'_, AppState>, f: F) -> CmdResult<T>
where
    T: Send + 'static,
    F: FnOnce(&mut Engine) -> pharos_engine::Result<T> + Send + 'static,
{
    let engine = Arc::clone(&state.engine);
    tauri::async_runtime::spawn_blocking(move || {
        let mut engine = engine
            .lock()
            .map_err(|_| internal("engine lock poisoned"))?;
        f(&mut engine).map_err(CommandError::from)
    })
    .await
    .map_err(|e| internal(e.to_string()))?
}

#[tauri::command]
#[specta::specta]
pub async fn git_version() -> CmdResult<String> {
    tauri::async_runtime::spawn_blocking(Engine::git_version)
        .await
        .map_err(|e| internal(e.to_string()))?
        .map_err(CommandError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn get_source(state: State<'_, AppState>) -> CmdResult<Option<Source>> {
    with_engine(state, |e| e.source()).await
}

/// Onboarding: the user types the repo URL or local path. It reaches git only after `--`
/// and git is limited to `file`/`git`/`http(s)`/`ssh` transports (see engine `git.rs`).
#[tauri::command]
#[specta::specta]
pub async fn add_source(
    state: State<'_, AppState>,
    url: String,
    branch: String,
) -> CmdResult<Source> {
    let url = expand_home(url.trim(), std::env::var("HOME").ok().as_deref());
    with_engine(state, move |e| e.add_source(&url, branch.trim())).await
}

/// The branded build's platform repo, written by `build.rs` (`null` when unbranded).
const EMBEDDED_PLATFORM: &str = include_str!(concat!(env!("OUT_DIR"), "/bundled_platform.json"));

/// `build.rs` already validated it, so a parse failure here is a build bug.
fn embedded_platform(raw: &str) -> Option<BundledPlatform> {
    match raw.trim() {
        "null" => None,
        raw => {
            Some(BundledPlatform::parse(raw).expect("build.rs embeds a validated platform.json"))
        }
    }
}

/// What onboarding shows for a branded build; the URL is display-only and never sent back.
#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct BundledPlatformInfo {
    pub name: String,
    pub url: String,
    pub branch: String,
}

#[tauri::command]
#[specta::specta]
pub async fn bundled_platform(app: tauri::AppHandle) -> CmdResult<Option<BundledPlatformInfo>> {
    Ok(
        embedded_platform(EMBEDDED_PLATFORM).map(|p| BundledPlatformInfo {
            name: app
                .config()
                .product_name
                .clone()
                .unwrap_or_else(|| "Pharos".into()),
            url: p.url,
            branch: p.branch,
        }),
    )
}

/// Clones the built-in repo. Takes no arguments: the URL comes from the binary, never the UI.
#[tauri::command]
#[specta::specta]
pub async fn connect_bundled(state: State<'_, AppState>) -> CmdResult<Source> {
    let platform = embedded_platform(EMBEDDED_PLATFORM).ok_or(EngineError::NoBundledPlatform)?;
    let url = expand_home(&platform.url, std::env::var("HOME").ok().as_deref());
    with_engine(state, move |e| e.add_source(&url, &platform.branch)).await
}

/// git does not expand `~`, but it is how people type local paths.
fn expand_home(input: &str, home: Option<&str>) -> String {
    match (input.strip_prefix("~/"), home) {
        (Some(rest), Some(home)) => format!("{}/{rest}", home.trim_end_matches('/')),
        _ => input.to_owned(),
    }
}

#[tauri::command]
#[specta::specta]
pub async fn plan_sync(state: State<'_, AppState>) -> CmdResult<SyncPlan> {
    with_engine(state, |e| e.plan_sync().cloned()).await
}

#[tauri::command]
#[specta::specta]
pub async fn pending_sync(state: State<'_, AppState>) -> CmdResult<Option<SyncPlan>> {
    with_engine(state, |e| Ok(e.pending_sync().cloned())).await
}

/// `approve` approves exactly the additions the held plan lists, never a set supplied by
/// the frontend (D-014).
#[tauri::command]
#[specta::specta]
pub async fn apply_sync(state: State<'_, AppState>, approve: bool) -> CmdResult<()> {
    with_engine(state, move |e| e.apply_sync(approve)).await
}

/// Approves what the stored snapshot declares for the named leaf widget.
#[tauri::command]
#[specta::specta]
pub async fn approve_widget(state: State<'_, AppState>, name: String) -> CmdResult<()> {
    with_engine(state, move |e| e.approve_widget(&name)).await
}

/// What reporting a widget did: whether the browser was opened, and the text to copy otherwise.
#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ReportOutcome {
    pub opened: bool,
    pub text: String,
}

fn outcome(report: Report, open: impl FnOnce(&str) -> bool) -> ReportOutcome {
    ReportOutcome {
        text: format!("{}\n\n{}", report.title, report.body),
        opened: report.link.as_deref().is_some_and(open),
    }
}

/// Builds the report for the named widget's pending capabilities and opens the support link
/// from Rust; the frontend never sees or supplies a URL. Changes no state.
#[tauri::command]
#[specta::specta]
pub async fn report_widget(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    name: String,
) -> CmdResult<ReportOutcome> {
    let report = with_engine(state, move |e| e.report_widget(&name)).await?;
    Ok(outcome(report, |url| {
        match app.opener().open_url(url, None::<&str>) {
            Ok(()) => true,
            Err(e) => {
                eprintln!("report_widget: could not open the report link: {e}");
                false
            }
        }
    }))
}

#[tauri::command]
#[specta::specta]
pub async fn discard_sync(state: State<'_, AppState>) -> CmdResult<()> {
    with_engine(state, |e| e.discard_sync()).await
}

#[tauri::command]
#[specta::specta]
pub async fn list_widgets(state: State<'_, AppState>) -> CmdResult<Vec<Widget>> {
    with_engine(state, |e| e.widgets()).await
}

/// Catalog entities of the last applied sync matching `filter` (plain strings only),
/// sorted by reference. Reads the stored index, never the clone.
#[tauri::command]
#[specta::specta]
pub async fn list_entities(
    state: State<'_, AppState>,
    filter: EntityFilter,
) -> CmdResult<Vec<EntitySummary>> {
    with_engine(state, move |e| e.list_entities(&filter)).await
}

/// One catalog entity by `kind:namespace/name` or `kind:name`, with its relations.
#[tauri::command]
#[specta::specta]
pub async fn get_entity(state: State<'_, AppState>, entity_ref: String) -> CmdResult<EntityDetail> {
    with_engine(state, move |e| e.get_entity(&entity_ref)).await
}

/// The sections of the entity page that matches `entity_ref` (T-036b), each with its card
/// status. The frontend gets no widget it could run by name.
#[tauri::command]
#[specta::specta]
pub async fn entity_sections(
    state: State<'_, AppState>,
    entity_ref: String,
) -> CmdResult<EntitySections> {
    with_engine(state, move |e| e.entity_sections(&entity_ref)).await
}

/// Runs one section for one entity. The frontend names the entity and the section id only;
/// the widget, its source and its values come from the stored snapshot and catalog index.
#[tauri::command]
#[specta::specta]
pub async fn run_entity_section(
    state: State<'_, AppState>,
    entity_ref: String,
    section_id: String,
) -> CmdResult<WidgetData> {
    with_engine(state, move |e| {
        e.run_entity_section(&entity_ref, &section_id)
    })
    .await
}

/// Saves the user's section choices for one layer of `entity_ref`'s page (T-037a): all,
/// mine, others, or this entity alone. Only flags on section ids cross IPC; ids the stored
/// page doesn't declare are dropped.
#[tauri::command]
#[specta::specta]
pub async fn save_section_choices(
    state: State<'_, AppState>,
    entity_ref: String,
    target: ChoiceTarget,
    enabled: BTreeMap<String, bool>,
) -> CmdResult<()> {
    with_engine(state, move |e| {
        e.save_section_choices(&entity_ref, target, enabled)
    })
    .await
}

/// Turns one section on or off in one scope; the id must be one the stored page declares.
#[tauri::command]
#[specta::specta]
pub async fn set_section_choice(
    state: State<'_, AppState>,
    entity_ref: String,
    target: ChoiceTarget,
    section_id: String,
    on: bool,
) -> CmdResult<()> {
    with_engine(state, move |e| {
        e.set_section_choice(&entity_ref, target, &section_id, on)
    })
    .await
}

/// Marks the sections `entity_ref`'s page has now as seen (Customize opened).
#[tauri::command]
#[specta::specta]
pub async fn mark_sections_seen(state: State<'_, AppState>, entity_ref: String) -> CmdResult<()> {
    with_engine(state, move |e| e.mark_sections_seen(&entity_ref)).await
}

/// The user's team as a group ref, or null when unset or invalid. Takes nothing from the frontend.
#[tauri::command]
#[specta::specta]
pub async fn my_team(state: State<'_, AppState>) -> CmdResult<Option<String>> {
    with_engine(state, move |e| e.my_team()).await
}

/// Opens the `index`th link of a catalog entity in the browser, from Rust. The frontend
/// never sees or supplies a URL to open; the engine allows only http(s). `false` when the OS
/// refused to open it.
#[tauri::command]
#[specta::specta]
pub async fn open_entity_link(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    entity_ref: String,
    index: u32,
) -> CmdResult<bool> {
    let url = with_engine(state, move |e| e.entity_link(&entity_ref, index as usize)).await?;
    Ok(match app.opener().open_url(&url, None::<&str>) {
        Ok(()) => true,
        Err(e) => {
            eprintln!("open_entity_link: could not open the link: {e}");
            false
        }
    })
}

/// Platform dashboards of the last applied sync, with each placement's status.
#[tauri::command]
#[specta::specta]
pub async fn list_dashboards(state: State<'_, AppState>) -> CmdResult<Vec<DashboardView>> {
    with_engine(state, |e| e.dashboards()).await
}

/// `pharos.yaml` of the last applied sync; `None` before the first apply.
#[tauri::command]
#[specta::specta]
pub async fn get_platform(state: State<'_, AppState>) -> CmdResult<Option<Platform>> {
    with_engine(state, |e| e.platform()).await
}

/// Platform inputs and secrets (names and whether they are set, never values) and the repo.
#[tauri::command]
#[specta::specta]
pub async fn get_settings(state: State<'_, AppState>) -> CmdResult<SettingsView> {
    with_engine(state, |e| e.settings()).await
}

/// `None` or blank clears the input. The engine checks the key against `pharos.yaml`.
#[tauri::command]
#[specta::specta]
pub async fn set_input(
    state: State<'_, AppState>,
    key: String,
    value: Option<String>,
) -> CmdResult<()> {
    with_engine(state, move |e| e.set_input(&key, value.as_deref())).await
}

/// The only command that carries a secret value; it goes straight to the OS keyring and is
/// never logged or returned. The name must be declared in `pharos.yaml` (D-030).
#[tauri::command]
#[specta::specta]
pub async fn set_secret(state: State<'_, AppState>, name: String, value: String) -> CmdResult<()> {
    with_engine(state, move |e| e.set_secret(&name, &value)).await
}

#[tauri::command]
#[specta::specta]
pub async fn remove_secret(state: State<'_, AppState>, name: String) -> CmdResult<()> {
    with_engine(state, move |e| e.remove_secret(&name)).await
}

/// Removes a stored row the applied manifest no longer declares (Settings "No longer used").
#[tauri::command]
#[specta::specta]
pub async fn remove_stored(
    state: State<'_, AppState>,
    platform: String,
    kind: StoredKind,
    key: String,
) -> CmdResult<()> {
    with_engine(state, move |e| e.remove_stored(&platform, kind, &key)).await
}

/// Folders where command sources look up bare executable names (D-033).
#[tauri::command]
#[specta::specta]
pub async fn get_search_path(state: State<'_, AppState>) -> CmdResult<Vec<String>> {
    with_engine(state, |e| e.search_path()).await
}

/// Replaces the search path; an empty list restores the default. Only where an approved
/// executable is looked up changes: which executables may run still comes from consent.
#[tauri::command]
#[specta::specta]
pub async fn set_search_path(state: State<'_, AppState>, entries: Vec<String>) -> CmdResult<()> {
    with_engine(state, move |e| e.set_search_path(&entries)).await
}

/// Forgets the repo; with `forget`, also this platform's inputs and secrets.
#[tauri::command]
#[specta::specta]
pub async fn disconnect(state: State<'_, AppState>, forget: bool) -> CmdResult<()> {
    with_engine(state, move |e| e.disconnect(forget)).await
}

/// Widgets a user can place on a dashboard.
#[tauri::command]
#[specta::specta]
pub async fn list_catalog(state: State<'_, AppState>) -> CmdResult<Vec<WidgetSummary>> {
    with_engine(state, |e| e.catalog()).await
}

#[tauri::command]
#[specta::specta]
pub async fn create_dashboard(
    state: State<'_, AppState>,
    title: String,
) -> CmdResult<DashboardView> {
    with_engine(state, move |e| e.create_dashboard(&title)).await
}

#[tauri::command]
#[specta::specta]
pub async fn rename_dashboard(
    state: State<'_, AppState>,
    id: String,
    title: String,
) -> CmdResult<()> {
    with_engine(state, move |e| e.rename_dashboard(&id, &title)).await
}

#[tauri::command]
#[specta::specta]
pub async fn delete_dashboard(state: State<'_, AppState>, id: String) -> CmdResult<()> {
    with_engine(state, move |e| e.delete_dashboard(&id)).await
}

#[tauri::command]
#[specta::specta]
pub async fn add_widget(
    state: State<'_, AppState>,
    dashboard_id: String,
    widget: String,
    parent_id: Option<u32>,
) -> CmdResult<DashboardView> {
    with_engine(state, move |e| {
        e.add_widget(&dashboard_id, &widget, parent_id)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn create_group(
    state: State<'_, AppState>,
    dashboard_id: String,
    title: String,
    parent_id: Option<u32>,
) -> CmdResult<DashboardView> {
    with_engine(state, move |e| {
        e.create_group(&dashboard_id, &title, parent_id)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn rename_placement(
    state: State<'_, AppState>,
    dashboard_id: String,
    placement_id: u32,
    title: String,
) -> CmdResult<DashboardView> {
    with_engine(state, move |e| {
        e.rename_placement(&dashboard_id, placement_id, &title)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn set_placement_inputs(
    state: State<'_, AppState>,
    dashboard_id: String,
    placement_id: u32,
    values: BTreeMap<String, Option<String>>,
) -> CmdResult<DashboardView> {
    with_engine(state, move |e| {
        e.set_placement_inputs(&dashboard_id, placement_id, &values)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn set_layout(
    state: State<'_, AppState>,
    dashboard_id: String,
    placements: Vec<PlacementGeometry>,
) -> CmdResult<DashboardView> {
    with_engine(state, move |e| e.set_layout(&dashboard_id, &placements)).await
}

#[tauri::command]
#[specta::specta]
pub async fn duplicate_dashboard(
    state: State<'_, AppState>,
    platform_id: String,
) -> CmdResult<DashboardView> {
    with_engine(state, move |e| e.duplicate_dashboard(&platform_id)).await
}

#[tauri::command]
#[specta::specta]
pub async fn remove_widget(
    state: State<'_, AppState>,
    dashboard_id: String,
    placement_id: u32,
) -> CmdResult<DashboardView> {
    with_engine(state, move |e| e.remove_widget(&dashboard_id, placement_id)).await
}

#[tauri::command]
#[specta::specta]
pub async fn set_landing(
    state: State<'_, AppState>,
    dashboard_id: Option<String>,
) -> CmdResult<()> {
    with_engine(state, move |e| e.set_landing(dashboard_id.as_deref())).await
}

/// The frontend names the dashboard slot only (D-031): a dashboard id and child indices.
/// What is read or called, with which inputs and secrets, comes from the stored manifests
/// and the approved capabilities.
#[tauri::command]
#[specta::specta]
pub async fn run_placement(
    state: State<'_, AppState>,
    dashboard_id: String,
    path: Vec<u32>,
) -> CmdResult<WidgetData> {
    let path: Vec<usize> = path.into_iter().map(|i| i as usize).collect();
    with_engine(state, move |e| e.run_placement(&dashboard_id, &path)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_a_leading_tilde_only() {
        let home = Some("/Users/dev/");
        assert_eq!(expand_home("~/src/repo", home), "/Users/dev/src/repo");
        assert_eq!(
            expand_home("git@host:~/repo.git", home),
            "git@host:~/repo.git"
        );
        assert_eq!(expand_home("~other/repo", home), "~other/repo");
        assert_eq!(expand_home("~/src/repo", None), "~/src/repo");
    }

    #[test]
    fn embedded_null_is_none() {
        assert_eq!(embedded_platform("null"), None);
    }

    #[test]
    fn embedded_json_is_parsed() {
        let p = embedded_platform(r#"{"url":"/tmp/x","branch":"dev"}"#).expect("some");
        assert_eq!((p.url.as_str(), p.branch.as_str()), ("/tmp/x", "dev"));
    }

    #[test]
    fn plain_build_has_no_bundled_platform() {
        if option_env!("PHAROS_PLATFORM_CONFIG").is_none() {
            assert_eq!(embedded_platform(EMBEDDED_PLATFORM), None);
        }
    }

    fn report(link: Option<&str>) -> Report {
        Report {
            title: "T".into(),
            body: "B".into(),
            link: link.map(Into::into),
        }
    }

    #[test]
    fn outcome_opens_the_link_when_there_is_one() {
        let mut seen = None;
        let out = outcome(report(Some("https://x.test/new")), |url| {
            seen = Some(url.to_string());
            true
        });
        assert!(out.opened);
        assert_eq!(seen.as_deref(), Some("https://x.test/new"));
    }

    #[test]
    fn outcome_falls_back_when_opening_fails() {
        let out = outcome(report(Some("https://x.test/new")), |_| false);
        assert!(!out.opened);
        assert!(out.text.starts_with("T"));
    }

    #[test]
    fn outcome_without_link_never_opens() {
        let out = outcome(report(None), |_| panic!("must not open"));
        assert!(!out.opened);
        assert_eq!(out.text, "T\n\nB");
    }

    #[test]
    fn engine_errors_map_to_kinds() {
        let cases = [
            (EngineError::Git(GitError::Missing), ErrorKind::GitMissing),
            (EngineError::Undeclared("X".into()), ErrorKind::Undeclared),
            (
                EngineError::InvalidValue {
                    key: "team".into(),
                    reason: "empty".into(),
                },
                ErrorKind::InvalidValue,
            ),
            (EngineError::NoPlatform, ErrorKind::NoPlatform),
            (
                EngineError::Keyring {
                    name: "T".into(),
                    message: "locked".into(),
                },
                ErrorKind::Keyring,
            ),
            (EngineError::StalePlan, ErrorKind::StalePlan),
            (
                EngineError::NeedsApproval("w".into()),
                ErrorKind::NeedsApproval,
            ),
            (
                EngineError::NothingToReport("w".into()),
                ErrorKind::NothingToReport,
            ),
            (EngineError::LintErrors(2), ErrorKind::LintErrors),
            (
                EngineError::UnknownWidget("w".into()),
                ErrorKind::UnknownWidget,
            ),
            (
                EngineError::NoDataSource("w".into()),
                ErrorKind::NotRunnable,
            ),
            (
                EngineError::NotAvailable("the kv view".into()),
                ErrorKind::NotRunnable,
            ),
            (
                EngineError::EntityOnly("entity.name".into()),
                ErrorKind::NotRunnable,
            ),
            (
                EngineError::UnknownSection("s".into()),
                ErrorKind::NotRunnable,
            ),
            (
                EngineError::SectionUnavailable {
                    section: "s".into(),
                    missing: vec!["a/b".into()],
                    fields: vec!["system".into()],
                },
                ErrorKind::NotRunnable,
            ),
            (EngineError::SectionOff("s".into()), ErrorKind::NotRunnable),
            (
                EngineError::NoEntityPage("api:default/x".into()),
                ErrorKind::NotRunnable,
            ),
            (EngineError::NoTeam, ErrorKind::NotRunnable),
            (
                EngineError::Command(RunCommandError::NotApproved("sh".into())),
                ErrorKind::PermissionDenied,
            ),
            (
                EngineError::Command(RunCommandError::NotFound {
                    executable: "kubectl".into(),
                    searched: vec!["/usr/bin".into()],
                }),
                ErrorKind::ExecutableNotFound,
            ),
            (
                EngineError::Command(RunCommandError::Failed {
                    executable: "kubectl".into(),
                    code: Some(1),
                    stderr: "error: current-context is not set".into(),
                }),
                ErrorKind::CommandFailed,
            ),
            (
                EngineError::NeedsSetup("my-pipelines".into()),
                ErrorKind::NeedsSetup,
            ),
            (
                EngineError::Http(HttpError::Status {
                    origin: "https://gitlab.com".into(),
                    status: 401,
                    body: String::new(),
                }),
                ErrorKind::PermissionDenied,
            ),
            (
                EngineError::Http(HttpError::Status {
                    origin: "https://gitlab.com".into(),
                    status: 500,
                    body: String::new(),
                }),
                ErrorKind::DataError,
            ),
            (
                EngineError::Http(HttpError::Request {
                    origin: "https://gitlab.com".into(),
                    message: "timed out".into(),
                }),
                ErrorKind::Network,
            ),
            (
                EngineError::File(FileError::NotApproved("data".into())),
                ErrorKind::PermissionDenied,
            ),
            (
                EngineError::File(FileError::Denied {
                    path: "../../etc".into(),
                    reason: pharos_manifest::ConfineError::Escapes,
                }),
                ErrorKind::PermissionDenied,
            ),
            (
                EngineError::File(FileError::Glob("bad".into())),
                ErrorKind::DataError,
            ),
        ];
        for (err, kind) in cases {
            let message = err.to_string();
            assert_eq!(CommandError::from(err), CommandError { kind, message });
        }
    }
}
