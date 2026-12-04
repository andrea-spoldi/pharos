//! T-037c: the sync plan leaves out widgets used only by entity sections that are off, so
//! approving a sync never approves them; they are asked about once a section is turned on.

mod common;

use common::Fixture;
use pharos_engine::{ChoiceTarget, Engine, PlacementStatus};

const ODD: &str = "component:default/odd";

fn http_widget(f: &Fixture, name: &str, host: &str) {
    f.write(
        &format!("widgets/{name}/widget.yaml"),
        &format!(
            "apiVersion: pharos.io/v1alpha1\nkind: Widget\nmetadata: {{ name: {name} }}\nspec:\n  source:\n    type: http\n    url: \"{host}/x\"\n  view: {{ type: raw }}\n"
        ),
    );
}

fn page(f: &Fixture, x_default: &str) {
    f.write(
        "entity-pages/service.yaml",
        &format!(
            "apiVersion: pharos.io/v1alpha1\nkind: EntityPage\nmetadata: {{ name: service }}\nspec:\n  for: {{ kind: component, type: service }}\n  sections:\n    - {{ id: x, title: X, widget: sec-http, default: {x_default} }}\n    - {{ id: a, title: A, widget: welcome, default: on }}\n"
        ),
    );
}

/// The example repo, a service `odd`, a widget `sec-http` only section `x` uses.
fn fixture(x_default: &str) -> Fixture {
    let f = Fixture::new();
    f.write(
        "catalog/odd.yaml",
        "apiVersion: backstage.io/v1alpha1\nkind: Component\nmetadata:\n  name: odd\nspec:\n  type: service\n  lifecycle: production\n  owner: payments-team\n",
    );
    http_widget(&f, "sec-http", "https://sec.example.test");
    page(&f, x_default);
    f.commit("sections");
    f
}

fn first_plan(f: &Fixture) -> Engine {
    let mut engine = Engine::open(&f.data).unwrap();
    engine.add_source(&f.url(), "main").unwrap();
    engine.plan_sync().unwrap();
    engine
}

fn replan(f: &Fixture, engine: &mut Engine, message: &str) {
    f.commit(message);
    engine.plan_sync().unwrap();
}

fn x_status(engine: &Engine) -> PlacementStatus {
    engine
        .entity_sections(ODD)
        .unwrap()
        .sections
        .into_iter()
        .find(|s| s.id == "x")
        .unwrap()
        .placement
        .status
}

#[test]
fn first_sync_skips_a_widget_only_off_sections_use() {
    let f = fixture("off");
    let engine = first_plan(&f);
    let plan = engine.pending_sync().unwrap();
    assert!(!plan.capability_changes.contains_key("sec-http"));
    assert_eq!(plan.skipped, ["sec-http"]);
    assert!(plan.needs_consent, "the example widgets still need consent");
}

#[test]
fn approve_and_apply_leaves_skipped_widgets_unapproved() {
    let f = fixture("off");
    let mut engine = first_plan(&f);
    engine.apply_sync(true).unwrap();
    assert!(
        !engine
            .approved_capabilities()
            .unwrap()
            .widgets
            .contains_key("sec-http")
    );
    engine
        .save_section_choices(ODD, ChoiceTarget::All, [("x".to_owned(), true)].into())
        .unwrap();
    assert!(matches!(
        x_status(&engine),
        PlacementStatus::NeedsApproval { .. }
    ));
    engine.approve_widget("sec-http").unwrap();
    assert_eq!(x_status(&engine), PlacementStatus::Runnable);
}

#[test]
fn skipped_widget_is_not_listed_again_until_it_changes() {
    let f = fixture("off");
    let mut engine = first_plan(&f);
    engine.apply_sync(true).unwrap();
    engine.plan_sync().unwrap();
    let plan = engine.pending_sync().unwrap();
    assert!(plan.skipped.is_empty());
    assert!(!plan.capability_changes.contains_key("sec-http"));
    engine.apply_sync(false).unwrap();
    http_widget(&f, "sec-http", "https://other.example.test");
    replan(&f, &mut engine, "new host");
    assert_eq!(engine.pending_sync().unwrap().skipped, ["sec-http"]);
}

#[test]
fn turned_on_section_is_asked_about() {
    let f = fixture("off");
    let mut engine = first_plan(&f);
    engine.apply_sync(true).unwrap();
    engine
        .save_section_choices(ODD, ChoiceTarget::Entity, [("x".to_owned(), true)].into())
        .unwrap();
    http_widget(&f, "sec-http", "https://other.example.test");
    replan(&f, &mut engine, "new host");
    let plan = engine.pending_sync().unwrap();
    assert!(plan.skipped.is_empty());
    assert!(
        plan.capability_changes["sec-http"]
            .added
            .hosts
            .contains("https://other.example.test")
    );
    assert!(plan.needs_consent);
}

#[test]
fn default_on_section_is_asked_about() {
    let f = fixture("on");
    let engine = first_plan(&f);
    let plan = engine.pending_sync().unwrap();
    assert!(plan.capability_changes.contains_key("sec-http"));
    assert!(plan.skipped.is_empty());
}

#[test]
fn widget_also_on_a_platform_dashboard_is_asked_about() {
    let f = fixture("off");
    f.write(
        "dashboards/sec.yaml",
        "apiVersion: pharos.io/v1alpha1\nkind: Dashboard\nmetadata: { name: sec }\nspec:\n  widgets:\n    - { widget: sec-http, x: 0, y: 0, w: 6, h: 2 }\n",
    );
    f.commit("dashboard");
    let engine = first_plan(&f);
    let plan = engine.pending_sync().unwrap();
    assert!(plan.capability_changes.contains_key("sec-http"));
    assert!(plan.skipped.is_empty());
}

#[test]
fn widget_also_on_a_user_dashboard_is_asked_about() {
    let f = fixture("off");
    let mut engine = first_plan(&f);
    engine.apply_sync(false).unwrap();
    let mine = engine.create_dashboard("Mine").unwrap();
    engine.add_widget(&mine.id, "sec-http", None).unwrap();
    http_widget(&f, "sec-http", "https://other.example.test");
    replan(&f, &mut engine, "new host");
    let plan = engine.pending_sync().unwrap();
    assert!(plan.capability_changes.contains_key("sec-http"));
    assert!(plan.skipped.is_empty());
}

#[test]
fn widget_in_a_container_is_asked_about() {
    let f = fixture("off");
    f.write(
        "widgets/sec-pair/widget.yaml",
        "apiVersion: pharos.io/v1alpha1\nkind: Widget\nmetadata: { name: sec-pair }\nspec:\n  widgets:\n    - { widget: sec-http, x: 0, y: 0, w: 6, h: 2 }\n    - { widget: welcome, x: 6, y: 0, w: 6, h: 2 }\n",
    );
    f.commit("container");
    let engine = first_plan(&f);
    let plan = engine.pending_sync().unwrap();
    assert!(plan.capability_changes.contains_key("sec-http"));
    assert!(plan.skipped.is_empty());
}
