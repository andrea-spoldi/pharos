//! End-to-end sync against real git repos in temp dirs (an "origin" seeded from
//! examples/platform-repo, cloned by the engine like any remote).

mod common;

use common::{Fixture, git};
use pharos_engine::{Engine, EngineError, GitError, PlacementStatus};
use std::collections::BTreeSet;
use std::fs;

const STATUS_WIDGET: &str = "apiVersion: pharos.io/v1alpha1
kind: Widget
metadata: { name: status-page }
spec:
  source: { type: http, url: https://status.acme.dev/api/summary }
  view: { type: kv }
";

#[test]
fn first_sync_needs_consent_then_stores_snapshot() {
    let f = Fixture::new();
    let mut engine = Engine::open(&f.data).unwrap();
    assert!(Engine::git_version().unwrap().starts_with("git version"));
    let source = engine.add_source(&f.url(), "main").unwrap();
    assert_eq!(source.synced_commit, None);
    assert!(source.local_path.join("pharos.yaml").is_file());

    let plan = engine.plan_sync().unwrap();
    assert_eq!(plan.from_commit, None);
    assert_eq!(plan.to_commit, git(&f.origin, &["rev-parse", "HEAD"]));
    assert_eq!(
        plan.widgets.added,
        [
            "announcements",
            "aws-identity",
            "k8s-context",
            "my-merge-requests",
            "my-pipelines",
            "my-pull-requests",
            "my-workflow-runs",
            "on-call-overview",
            "pods",
            "service-catalog",
            "team-directory",
            "welcome"
        ]
    );
    assert_eq!(plan.dashboards.added, ["cluster", "home", "teams"]);
    assert!(plan.platform_changed);
    assert!(plan.needs_consent);
    assert_eq!(plan.errors(), 0);
    assert_eq!(plan.capabilities.widgets.len(), 11);
    // The container `on-call-overview` is never diffed.
    assert_eq!(
        plan.capability_changes.keys().collect::<Vec<_>>(),
        [
            "announcements",
            "aws-identity",
            "k8s-context",
            "my-merge-requests",
            "my-pipelines",
            "my-pull-requests",
            "my-workflow-runs",
            "pods",
            "service-catalog",
            "team-directory"
        ]
    );

    engine.apply_sync(true).unwrap();
    assert!(engine.pending_sync().is_none());

    let source = engine.source().unwrap().unwrap();
    assert_eq!(
        source.synced_commit,
        Some(git(&f.origin, &["rev-parse", "HEAD"]))
    );
    assert!(source.approved_capability_hash.is_some());
    let names: Vec<_> = engine
        .widgets()
        .unwrap()
        .into_iter()
        .map(|w| w.metadata.name)
        .collect();
    assert_eq!(
        names,
        [
            "announcements",
            "aws-identity",
            "k8s-context",
            "my-merge-requests",
            "my-pipelines",
            "my-pull-requests",
            "my-workflow-runs",
            "on-call-overview",
            "pods",
            "service-catalog",
            "team-directory",
            "welcome"
        ]
    );
    let templates: Vec<_> = engine
        .dashboard_templates()
        .unwrap()
        .into_iter()
        .map(|d| d.metadata.name)
        .collect();
    assert_eq!(templates, ["cluster", "home", "teams"]);

    // Nothing changed upstream: the next plan is a no-op.
    assert!(engine.plan_sync().unwrap().is_up_to_date());
}

#[test]
fn resync_reports_changelog_and_asks_consent_for_new_capabilities() {
    let f = Fixture::new();
    let mut engine = f.synced_engine();

    f.remove("widgets/welcome");
    f.write("widgets/status-page/widget.yaml", STATUS_WIDGET);
    let k8s = fs::read_to_string(f.origin.join("widgets/k8s-context/widget.yaml")).unwrap();
    f.write(
        "widgets/k8s-context/widget.yaml",
        &k8s.replace("refresh: 30s", "refresh: 1m"),
    );
    let home = fs::read_to_string(f.origin.join("dashboards/home.yaml")).unwrap();
    f.write(
        "dashboards/home.yaml",
        &home.replace("welcome", "status-page"),
    );
    f.commit("update");

    let plan = engine.plan_sync().unwrap();
    assert_eq!(plan.widgets.added, ["status-page"]);
    assert_eq!(plan.widgets.removed, ["welcome"]);
    assert_eq!(plan.widgets.changed, ["k8s-context"]);
    assert_eq!(plan.dashboards.changed, ["home"]);
    assert!(!plan.platform_changed);
    assert!(plan.needs_consent, "new host https://status.acme.dev");
    assert!(
        plan.capabilities.widgets["status-page"]
            .hosts
            .contains("https://status.acme.dev")
    );
    assert_eq!(
        plan.capability_changes.keys().collect::<Vec<_>>(),
        ["status-page"]
    );
    assert_eq!(
        plan.capability_changes["status-page"].added.hosts,
        BTreeSet::from(["https://status.acme.dev".to_string()])
    );

    engine.apply_sync(true).unwrap();
    assert!(engine.plan_sync().unwrap().is_up_to_date());
}

#[test]
fn unchanged_capabilities_apply_without_consent() {
    let f = Fixture::new();
    let mut engine = f.synced_engine();

    let k8s = fs::read_to_string(f.origin.join("widgets/k8s-context/widget.yaml")).unwrap();
    f.write(
        "widgets/k8s-context/widget.yaml",
        &k8s.replace("refresh: 30s", "refresh: 1m"),
    );
    f.commit("slower refresh");

    let plan = engine.plan_sync().unwrap();
    assert_eq!(plan.widgets.changed, ["k8s-context"]);
    assert!(!plan.needs_consent);
    engine.apply_sync(false).unwrap();
}

#[test]
fn rows_change_needs_no_consent() {
    let f = Fixture::new();
    let mut engine = f.synced_engine();

    let k8s = fs::read_to_string(f.origin.join("widgets/k8s-context/widget.yaml")).unwrap();
    f.write(
        "widgets/k8s-context/widget.yaml",
        &k8s.replace("rows: contexts", "rows: contexts.0"),
    );
    f.commit("select rows");

    let plan = engine.plan_sync().unwrap();
    assert_eq!(plan.widgets.changed, ["k8s-context"]);
    assert!(plan.capability_changes.is_empty());
    assert!(!plan.needs_consent);
    engine.apply_sync(false).unwrap();
}

fn status_widget(name: &str, host: &str) -> String {
    STATUS_WIDGET
        .replace("status-page", name)
        .replace("https://status.acme.dev", host)
}

fn hosts_of(engine: &Engine, widget: &str) -> BTreeSet<String> {
    engine
        .approved_capabilities()
        .unwrap()
        .widgets
        .get(widget)
        .map(|c| c.hosts.clone())
        .unwrap_or_default()
}

#[test]
fn declined_change_is_not_asked_again() {
    let f = Fixture::new();
    let mut engine = f.synced_engine();
    // service-catalog is the fifth placement on the platform home dashboard.
    let widget = "widgets/service-catalog/widget.yaml";
    let body = fs::read_to_string(f.origin.join(widget)).unwrap();
    f.write(
        widget,
        &body.replace(
            "  refresh: 5m",
            "  permissions: { hosts: [\"https://status.acme.dev\"] }\n  refresh: 5m",
        ),
    );
    f.commit("add host");
    assert!(engine.plan_sync().unwrap().needs_consent);
    engine.apply_sync(false).unwrap();
    assert!(hosts_of(&engine, "service-catalog").is_empty());

    let k8s = fs::read_to_string(f.origin.join("widgets/k8s-context/widget.yaml")).unwrap();
    f.write(
        "widgets/k8s-context/widget.yaml",
        &k8s.replace("refresh: 30s", "refresh: 1m"),
    );
    f.commit("unrelated");
    let plan = engine.plan_sync().unwrap();
    assert!(!plan.needs_consent);
    assert!(plan.capability_changes.is_empty());

    // Not asked again, but still blocked: declined is not approved.
    engine.apply_sync(false).unwrap();
    let home = engine.dashboards().unwrap().remove(0);
    assert_eq!(home.placements[4].widget, "service-catalog");
    assert!(
        matches!(
            home.placements[4].status,
            PlacementStatus::NeedsApproval { .. }
        ),
        "{:?}",
        home.placements[4].status
    );
    assert!(matches!(
        engine.run_placement("p:home", &[4]),
        Err(EngineError::NeedsApproval(name)) if name == "service-catalog"
    ));
}

#[test]
fn approve_and_apply_covers_only_what_was_shown() {
    let f = Fixture::new();
    let mut engine = f.synced_engine();
    f.write(
        "widgets/status-page/widget.yaml",
        &status_widget("status-page", "https://h2.acme.dev"),
    );
    f.commit("h2");
    engine.plan_sync().unwrap();
    engine.apply_sync(false).unwrap();

    // The same widget now declares h2 (kept, already seen) and h3 (added).
    let both = status_widget("status-page", "https://h2.acme.dev").replace(
        "  view:",
        "  permissions: { hosts: [\"https://h3.acme.dev\"] }\n  view:",
    );
    f.write("widgets/status-page/widget.yaml", &both);
    f.commit("h3");
    let plan = engine.plan_sync().unwrap();
    let change = &plan.capability_changes["status-page"];
    assert_eq!(
        change.added.hosts,
        BTreeSet::from(["https://h3.acme.dev".to_string()])
    );
    engine.apply_sync(true).unwrap();

    // Approval covers what the plan showed (h3), never the earlier unapproved h2.
    assert_eq!(
        hosts_of(&engine, "status-page"),
        BTreeSet::from(["https://h3.acme.dev".to_string()])
    );
}

#[test]
fn approving_one_widgets_addition_leaves_a_declined_widget_unapproved() {
    let f = Fixture::new();
    let mut engine = f.synced_engine();
    f.write(
        "widgets/status-page/widget.yaml",
        &status_widget("status-page", "https://h2.acme.dev"),
    );
    f.commit("h2");
    engine.plan_sync().unwrap();
    engine.apply_sync(false).unwrap();

    f.write(
        "widgets/status-two/widget.yaml",
        &status_widget("status-two", "https://h3.acme.dev"),
    );
    f.commit("h3");
    let plan = engine.plan_sync().unwrap();
    assert_eq!(
        plan.capability_changes.keys().collect::<Vec<_>>(),
        ["status-two"]
    );
    engine.apply_sync(true).unwrap();

    assert_eq!(
        hosts_of(&engine, "status-two"),
        BTreeSet::from(["https://h3.acme.dev".to_string()])
    );
    assert!(hosts_of(&engine, "status-page").is_empty());
}

#[test]
fn removal_only_needs_no_consent() {
    let f = Fixture::new();
    let mut engine = f.synced_engine();
    f.write("widgets/status-page/widget.yaml", STATUS_WIDGET);
    f.commit("add");
    engine.plan_sync().unwrap();
    engine.apply_sync(true).unwrap();
    assert_eq!(hosts_of(&engine, "status-page").len(), 1);

    f.write(
        "widgets/status-page/widget.yaml",
        &STATUS_WIDGET
            .replace(
                "source: { type: http, url: https://status.acme.dev/api/summary }",
                "view: { type: markdown, content: hi }",
            )
            .replace("  view: { type: kv }\n", ""),
    );
    f.commit("drop http");
    let plan = engine.plan_sync().unwrap();
    assert!(!plan.needs_consent);
    assert_eq!(
        plan.capability_changes["status-page"].removed.hosts,
        BTreeSet::from(["https://status.acme.dev".to_string()])
    );
    engine.apply_sync(false).unwrap();
    assert!(hosts_of(&engine, "status-page").is_empty());
}

#[test]
fn removed_widget_loses_its_approval() {
    let f = Fixture::new();
    let mut engine = f.synced_engine();
    f.write("widgets/status-page/widget.yaml", STATUS_WIDGET);
    f.commit("add");
    engine.plan_sync().unwrap();
    engine.apply_sync(true).unwrap();

    f.remove("widgets/status-page");
    f.commit("remove");
    engine.plan_sync().unwrap();
    engine.apply_sync(false).unwrap();
    assert!(
        !engine
            .approved_capabilities()
            .unwrap()
            .widgets
            .contains_key("status-page")
    );

    f.write("widgets/status-page/widget.yaml", STATUS_WIDGET);
    f.commit("re-add");
    let plan = engine.plan_sync().unwrap();
    assert!(plan.needs_consent);
    assert_eq!(
        plan.capability_changes["status-page"].added.hosts,
        BTreeSet::from(["https://status.acme.dev".to_string()])
    );
}

#[test]
fn lint_errors_block_apply_and_discard_restores_the_clone() {
    let f = Fixture::new();
    let mut engine = f.synced_engine();
    let good = engine.source().unwrap().unwrap().synced_commit.unwrap();

    f.write(
        "widgets/escape/widget.yaml",
        "apiVersion: pharos.io/v1alpha1\nkind: Widget\nmetadata: { name: escape }\nspec:\n  source: { type: file, path: ../../../etc }\n  view: { type: raw }\n",
    );
    f.commit("broken");

    let plan = engine.plan_sync().unwrap();
    assert_eq!(plan.errors(), 1);
    assert_eq!(plan.diagnostics[0].code, "path-escape");
    assert!(matches!(
        engine.apply_sync(true),
        Err(EngineError::LintErrors(1))
    ));

    engine.discard_sync().unwrap();
    let source = engine.source().unwrap().unwrap();
    assert_eq!(git(&source.local_path, &["rev-parse", "HEAD"]), good);
    assert!(!source.local_path.join("widgets/escape").exists());
    assert_eq!(engine.widgets().unwrap().len(), 12);
    assert!(matches!(
        engine.apply_sync(true),
        Err(EngineError::NoPendingSync)
    ));
}

#[test]
fn apply_refuses_a_plan_when_the_clone_moved() {
    let f = Fixture::new();
    let mut engine = f.synced_engine();
    f.write("widgets/status-page/widget.yaml", STATUS_WIDGET);
    f.commit("add");
    engine.plan_sync().unwrap();

    let clone = engine.source().unwrap().unwrap().local_path;
    git(&clone, &["reset", "--quiet", "--hard", "HEAD~1"]);
    assert!(matches!(
        engine.apply_sync(true),
        Err(EngineError::StalePlan)
    ));
}

#[test]
fn failed_clone_reports_git_error_and_stores_nothing() {
    let f = Fixture::new();
    let mut engine = Engine::open(&f.data).unwrap();

    let err = engine.add_source("/does/not/exist", "main").unwrap_err();
    let EngineError::Git(GitError::Failed { stderr, .. }) = err else {
        panic!("expected a git failure, got {err:?}");
    };
    assert!(stderr.contains("does not exist"), "{stderr}");
    assert_eq!(engine.source().unwrap(), None);

    let err = engine.add_source(&f.url(), "no-such-branch").unwrap_err();
    assert!(err.to_string().contains("no-such-branch"), "{err}");
    assert!(matches!(
        engine.add_source(&f.url(), "--upload-pack=x"),
        Err(EngineError::InvalidBranch(_))
    ));

    engine.add_source(&f.url(), "main").unwrap();
    assert!(matches!(
        engine.add_source(&f.url(), "main"),
        Err(EngineError::SourceExists)
    ));
}

#[test]
fn state_survives_reopen() {
    let f = Fixture::new();
    let source = f.synced_engine().source().unwrap();

    let engine = Engine::open(&f.data).unwrap();
    assert_eq!(engine.source().unwrap(), source);
    assert_eq!(engine.widgets().unwrap().len(), 12);
    assert!(engine.pending_sync().is_none());
}

const COMPONENT_PAGE: &str = "apiVersion: pharos.io/v1alpha1\nkind: EntityPage\nmetadata: { name: component }\nspec:\n  for: { kind: Component }\n  sections:\n    - { id: hello, title: Hello, widget: welcome, default: on }\n";

#[test]
fn entity_pages_are_stored_and_listed_in_the_plan() {
    let f = Fixture::new();
    f.write("entity-pages/component.yaml", COMPONENT_PAGE);
    f.commit("page");
    let mut engine = Engine::open(&f.data).unwrap();
    engine.add_source(&f.url(), "main").unwrap();
    let plan = engine.plan_sync().unwrap();
    assert_eq!(plan.entity_pages.added, ["component"]);
    assert_eq!(plan.errors(), 0);
    engine.apply_sync(true).unwrap();
    let pages = engine.entity_pages().unwrap();
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0].metadata.name, "component");
    assert_eq!(pages[0].spec.sections[0].title, "Hello");
}

#[test]
fn entity_page_only_change_is_not_up_to_date() {
    let f = Fixture::new();
    f.write("entity-pages/component.yaml", COMPONENT_PAGE);
    f.commit("page");
    let mut engine = f.synced_engine();

    f.write(
        "entity-pages/component.yaml",
        &COMPONENT_PAGE.replace("Hello", "Howdy"),
    );
    f.commit("retitle");
    let plan = engine.plan_sync().unwrap();
    assert!(!plan.is_up_to_date());
    assert_eq!(plan.entity_pages.changed, ["component"]);
    assert!(plan.widgets.is_empty() && plan.dashboards.is_empty());
    engine.apply_sync(false).unwrap();
    assert_eq!(
        engine.entity_pages().unwrap()[0].spec.sections[0].title,
        "Howdy"
    );

    f.delete("entity-pages/component.yaml");
    f.commit("drop page");
    let plan = engine.plan_sync().unwrap();
    assert_eq!(plan.entity_pages.removed, ["component"]);
    engine.apply_sync(false).unwrap();
    assert!(engine.entity_pages().unwrap().is_empty());
}
