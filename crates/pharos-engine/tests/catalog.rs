//! The catalog index: stored with each applied sync, read without touching the clone (T-033b).

mod common;

use common::Fixture;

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
