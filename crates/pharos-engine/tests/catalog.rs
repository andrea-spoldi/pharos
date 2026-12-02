//! The catalog index: stored with each applied sync, read without touching the clone (T-033b).

mod common;

use common::Fixture;
use pharos_engine::{EngineError, EntityFilter};

fn db(f: &Fixture) -> rusqlite::Connection {
    rusqlite::Connection::open(f.data.join("pharos.db")).unwrap()
}

fn stored_refs(f: &Fixture) -> Vec<String> {
    let conn = db(f);
    let mut stmt = conn
        .prepare("SELECT ref FROM catalog_entities ORDER BY ref")
        .unwrap();
    stmt.query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

fn stored_relations(f: &Fixture) -> Vec<(String, String, String)> {
    let conn = db(f);
    let mut stmt = conn
        .prepare("SELECT source_ref, type, target_ref FROM catalog_relations ORDER BY 1, 2, 3")
        .unwrap();
    stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

const LEDGER_V2: &str = "apiVersion: backstage.io/v1alpha1
kind: Component
metadata:
  name: ledger
  title: Ledger
  description: Double-entry ledger behind settlements and refunds
spec:
  type: service
  lifecycle: experimental
  owner: payments-team
  system: payments
  dependsOn: [resource:postgres-payments]
";

const AUDIT: &str = "apiVersion: backstage.io/v1alpha1
kind: Component
metadata:
  name: audit
  description: Audit trail
spec:
  type: service
  lifecycle: production
  owner: payments-team
  system: payments
";

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

#[test]
fn first_apply_indexes_the_example_catalog() {
    let f = Fixture::new();
    let _engine = f.synced_engine();
    let refs = stored_refs(&f);
    assert_eq!(refs.len(), 14, "{refs:#?}");
    assert!(refs.contains(&"component:default/payment-service".to_string()));
    let rels = stored_relations(&f);
    let owned = (
        "component:default/payment-service".to_string(),
        "ownedBy".to_string(),
        "group:default/payments-team".to_string(),
    );
    let owner_of = (
        "group:default/payments-team".to_string(),
        "ownerOf".to_string(),
        "component:default/payment-service".to_string(),
    );
    assert!(rels.contains(&owned), "{rels:#?}");
    assert!(rels.contains(&owner_of), "{rels:#?}");
}

#[test]
fn plan_reports_catalog_changes() {
    let f = Fixture::new();
    let mut engine = f.synced_engine();
    f.write("catalog/services/ledger.yaml", LEDGER_V2);
    f.delete("catalog/services/notification-service.yaml");
    f.write("catalog/services/audit.yaml", AUDIT);
    f.commit("catalog edits");
    let plan = engine.plan_sync().unwrap();
    assert_eq!(plan.errors(), 0, "{:#?}", plan.diagnostics);
    assert_eq!(plan.catalog.added, s(&["component:default/audit"]));
    assert_eq!(plan.catalog.changed, s(&["component:default/ledger"]));
    assert_eq!(
        plan.catalog.removed,
        s(&["component:default/notification-service"])
    );
    assert!(plan.widgets.is_empty() && plan.dashboards.is_empty());
}

#[test]
fn catalog_only_change_is_not_up_to_date() {
    let f = Fixture::new();
    let mut engine = f.synced_engine();
    f.write("catalog/services/ledger.yaml", LEDGER_V2);
    f.commit("ledger");
    let plan = engine.plan_sync().unwrap();
    assert_eq!(plan.catalog.changed, s(&["component:default/ledger"]));
    assert!(!plan.is_up_to_date());
    engine.apply_sync(true).unwrap();
    assert!(engine.plan_sync().unwrap().is_up_to_date());
}

#[test]
fn discarded_plan_keeps_the_old_index() {
    let f = Fixture::new();
    let mut engine = f.synced_engine();
    let before = stored_refs(&f);
    f.delete("catalog/services/notification-service.yaml");
    f.write("catalog/services/audit.yaml", AUDIT);
    f.commit("edits");
    assert!(!engine.plan_sync().unwrap().catalog.is_empty());
    assert_eq!(stored_refs(&f), before, "planning alone stores nothing");
    engine.discard_sync().unwrap();
    assert_eq!(stored_refs(&f), before);
}

#[test]
fn removed_entity_leaves_no_relations() {
    let f = Fixture::new();
    let mut engine = f.synced_engine();
    let gone = "component:default/notification-service";
    assert!(
        stored_relations(&f)
            .iter()
            .any(|(a, _, b)| a == gone || b == gone)
    );
    f.delete("catalog/services/notification-service.yaml");
    f.resync(&mut engine, "remove notification-service");
    assert!(!stored_refs(&f).contains(&gone.to_string()));
    let left: Vec<_> = stored_relations(&f)
        .into_iter()
        .filter(|(a, _, b)| a == gone || b == gone)
        .collect();
    assert!(left.is_empty(), "{left:#?}");
}

#[test]
fn disconnect_clears_the_index() {
    let f = Fixture::new();
    let mut engine = f.synced_engine();
    assert!(!stored_refs(&f).is_empty());
    engine.disconnect(false).unwrap();
    assert!(stored_refs(&f).is_empty());
    assert!(stored_relations(&f).is_empty());
    engine.add_source(&f.url(), "main").unwrap();
    assert!(stored_refs(&f).is_empty(), "nothing before the first apply");
}

fn listed(engine: &pharos_engine::Engine, filter: EntityFilter) -> Vec<String> {
    engine
        .list_entities(&filter)
        .unwrap()
        .into_iter()
        .map(|e| e.entity_ref)
        .collect()
}

#[test]
fn list_entities_filters() {
    let f = Fixture::new();
    let engine = f.synced_engine();
    let all = listed(&engine, EntityFilter::default());
    assert_eq!(all.len(), 14);
    let mut sorted = all.clone();
    sorted.sort();
    assert_eq!(all, sorted);

    let by = |filter: EntityFilter| listed(&engine, filter);
    assert_eq!(
        by(EntityFilter {
            kind: Some("Component".into()),
            ..Default::default()
        }),
        s(&[
            "component:default/ledger",
            "component:default/notification-service",
            "component:default/payment-service",
        ])
    );
    assert_eq!(
        by(EntityFilter {
            owner: Some("payments-team".into()),
            ..Default::default()
        }),
        s(&[
            "api:default/payments-api",
            "component:default/ledger",
            "component:default/payment-service",
            "resource:default/postgres-payments",
            "system:default/payments",
        ])
    );
    assert_eq!(
        by(EntityFilter {
            lifecycle: Some("experimental".into()),
            ..Default::default()
        }),
        s(&["component:default/ledger"])
    );
    assert_eq!(
        by(EntityFilter {
            tag: Some("Java".into()),
            ..Default::default()
        }),
        s(&["component:default/payment-service"])
    );
    assert_eq!(
        by(EntityFilter {
            query: Some("sepa".into()),
            ..Default::default()
        }),
        s(&[
            "component:default/payment-service",
            "group:default/payments-team",
        ])
    );
    assert_eq!(
        by(EntityFilter {
            query: Some("customer's".into()),
            ..Default::default()
        }),
        s(&["system:default/messaging"]),
        "a quote is plain text"
    );
    for literal in ["%", "_"] {
        assert!(
            by(EntityFilter {
                query: Some(literal.into()),
                ..Default::default()
            })
            .is_empty(),
            "{literal} is matched literally"
        );
    }
    assert!(
        by(EntityFilter {
            owner: Some("../x".into()),
            ..Default::default()
        })
        .is_empty(),
        "an unparsable owner matches nothing"
    );
    assert_eq!(
        by(EntityFilter {
            kind: Some(String::new()),
            ..Default::default()
        })
        .len(),
        14,
        "empty strings are unset"
    );
}

#[test]
fn get_entity_details_and_relations() {
    let f = Fixture::new();
    let engine = f.synced_engine();
    let e = engine.get_entity("component:payment-service").unwrap();
    assert_eq!(e.summary.entity_ref, "component:default/payment-service");
    assert_eq!(
        e.summary.owner.as_deref(),
        Some("group:default/payments-team")
    );
    assert_eq!(e.summary.tags, s(&["java", "payments"]));
    assert_eq!(e.file, "catalog/services/payment-service.yaml");
    assert_eq!(e.annotations.len(), 5);
    assert_eq!(e.links.len(), 2);
    assert_eq!(e.document["spec"]["type"], "service");
    let db = e
        .relations
        .iter()
        .find(|r| r.relation == "dependsOn" && r.target == "resource:default/postgres-payments")
        .expect("dependsOn postgres-payments");
    assert!(db.resolved);
    assert_eq!(db.target_kind, "resource");
    let mut keys: Vec<_> = e
        .relations
        .iter()
        .map(|r| (r.relation.clone(), r.target.clone()))
        .collect();
    let unsorted = keys.clone();
    keys.sort();
    assert_eq!(unsorted, keys, "sorted by (type, target)");
}

#[test]
fn unresolved_relation_reads_as_such() {
    let f = Fixture::new();
    let mut engine = f.synced_engine();
    let path = "catalog/services/payment-service.yaml";
    let body = std::fs::read_to_string(f.origin.join(path))
        .unwrap()
        .replace(
            "dependsOn: [resource:postgres-payments]",
            "dependsOn: [resource:postgres-payments, component:ghost]",
        );
    f.write(path, &body);
    f.resync(&mut engine, "ghost dependency");
    let e = engine
        .get_entity("component:default/payment-service")
        .unwrap();
    let ghost = e
        .relations
        .iter()
        .find(|r| r.target == "component:default/ghost")
        .expect("ghost relation");
    assert!(!ghost.resolved);
    assert_eq!(ghost.target_title, None);
    assert_eq!(ghost.target_kind, "component");
}

#[test]
fn get_entity_rejects_bad_refs() {
    let f = Fixture::new();
    let engine = f.synced_engine();
    for bad in ["", "payment-service", "component:../x", "component:a/b/c"] {
        assert!(
            matches!(engine.get_entity(bad), Err(EngineError::BadRef(_))),
            "{bad}: {:?}",
            engine.get_entity(bad).map(|e| e.summary.entity_ref)
        );
    }
    assert!(matches!(
        engine.get_entity("component:nobody"),
        Err(EngineError::UnknownEntity(_))
    ));
}

#[test]
fn nothing_listed_before_the_first_apply() {
    let f = Fixture::new();
    let mut engine = pharos_engine::Engine::open(&f.data).unwrap();
    assert!(listed(&engine, EntityFilter::default()).is_empty());
    engine.add_source(&f.url(), "main").unwrap();
    engine.plan_sync().unwrap();
    assert!(listed(&engine, EntityFilter::default()).is_empty());
}

#[test]
fn entity_link_returns_http_links() {
    let f = Fixture::new();
    let engine = f.synced_engine();
    assert_eq!(
        engine.entity_link("component:payment-service", 0).unwrap(),
        "https://gitlab.com/example/payment-service"
    );
}

#[test]
fn entity_link_refuses_other_schemes() {
    let f = Fixture::new();
    let mut engine = f.synced_engine();
    // Rebuild: metadata first (with links), then spec.
    let (meta, spec) = LEDGER_V2.split_once("spec:\n").unwrap();
    let links = "  links:\n    - url: HTTPS://ok.example\n    - url: \" javascript:alert(1)\"\n    - url: javascript:alert(1)\n    - url: file:///etc/passwd\n    - url: data:text/html,x\n";
    f.write(
        "catalog/services/ledger.yaml",
        &format!("{meta}{links}spec:\n{spec}"),
    );
    f.resync(&mut engine, "ledger links");
    assert_eq!(
        engine.entity_link("component:ledger", 0).unwrap(),
        "HTTPS://ok.example"
    );
    for i in 1..=4 {
        assert!(
            matches!(
                engine.entity_link("component:ledger", i),
                Err(EngineError::UnsafeLink(_))
            ),
            "link {i}: {:?}",
            engine.entity_link("component:ledger", i)
        );
    }
}

#[test]
fn entity_link_unknown_index_and_bad_ref() {
    let f = Fixture::new();
    let engine = f.synced_engine();
    assert!(matches!(
        engine.entity_link("component:payment-service", 2),
        Err(EngineError::UnknownLink { .. })
    ));
    assert!(matches!(
        engine.entity_link("payment-service", 0),
        Err(EngineError::BadRef(_))
    ));
    assert!(matches!(
        engine.entity_link("component:nobody", 0),
        Err(EngineError::UnknownEntity(_))
    ));
}
