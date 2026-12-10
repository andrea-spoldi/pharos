//! The example repo's service entity page (T-038), synced as shipped.

mod common;

use common::Fixture;
use pharos_engine::Engine;
use std::collections::BTreeSet;

const PAYMENT: &str = "component:default/payment-service";
const NOTIFY: &str = "component:default/notification-service";
const SECTIONS: [&str; 7] = [
    "pipelines",
    "pods",
    "docs",
    "api",
    "logs",
    "incidents",
    "cost",
];

fn engine(f: &Fixture) -> Engine {
    let mut engine = f.synced_engine();
    engine.set_input("team", Some("payments-team")).unwrap();
    engine
}

#[test]
fn example_sync_skips_off_section_widgets() {
    let f = Fixture::full();
    let mut engine = Engine::open(&f.data).unwrap();
    engine.add_source(&f.url(), "main").unwrap();
    let plan = engine.plan_sync().unwrap();
    for w in ["entity-logs", "entity-incidents", "entity-cost"] {
        assert!(
            plan.skipped.iter().any(|s| s == w),
            "{w} not skipped: {:?}",
            plan.skipped
        );
        assert!(!plan.capability_changes.contains_key(w), "{w} asked about");
    }
    for w in [
        "entity-pipelines",
        "entity-pods",
        "entity-docs",
        "entity-apis",
    ] {
        assert!(!plan.skipped.iter().any(|s| s == w), "{w} skipped");
    }
}

#[test]
fn payment_service_gets_the_developer_view() {
    let f = Fixture::full();
    let engine = engine(&f);
    let view = engine.entity_sections(PAYMENT).unwrap();
    assert_eq!(view.page.as_deref(), Some("component"));
    assert_eq!(view.mine, Some(true));
    let ids: Vec<&str> = view.sections.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, SECTIONS);
    let cost = view.sections.iter().find(|s| s.id == "cost").unwrap();
    assert_eq!(cost.missing_annotations, ["acme.dev/cost-center"]);
    let on: BTreeSet<&str> = view
        .sections
        .iter()
        .filter(|s| s.enabled)
        .map(|s| s.id.as_str())
        .collect();
    let presets: Vec<&str> = view.presets.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(presets, ["ownership", "developer", "oncall"]);
    let developer: BTreeSet<&str> = view.presets[1]
        .sections
        .iter()
        .map(String::as_str)
        .collect();
    assert_eq!(on, developer);
}

#[test]
fn another_teams_service_is_not_mine() {
    let f = Fixture::full();
    let engine = engine(&f);
    let view = engine.entity_sections(NOTIFY).unwrap();
    assert_eq!(view.mine, Some(false));
    let ids: Vec<&str> = view.sections.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, SECTIONS);
}

#[test]
fn payment_service_docs_section_renders_its_page() {
    let f = Fixture::full();
    let engine = engine(&f);
    let data = engine.run_entity_section(PAYMENT, "docs").unwrap();
    let text = serde_json::to_string(&data.rows).unwrap();
    assert!(text.contains("# Payment Service"), "{text}");
}
