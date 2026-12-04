//! Personal views (T-037a): the user's team, which entities are theirs, and the section
//! choices layered per page, scope and entity.

mod common;

use common::Fixture;
use pharos_engine::{Engine, EntitySectionView};

const ODD: &str = "component:default/odd";
const OTHER: &str = "component:default/other";
const SITE: &str = "component:default/site";

fn entity(f: &Fixture, name: &str, spec_type: &str, owner: &str) {
    f.write(
        &format!("catalog/views-{name}.yaml"),
        &format!(
            "apiVersion: backstage.io/v1alpha1\nkind: Component\nmetadata:\n  name: {name}\nspec:\n  type: {spec_type}\n  lifecycle: production\n  owner: {owner}\n"
        ),
    );
}

/// The example repo plus two service components (one per team), a website, a page for
/// services and an untyped page for every other component. Sections use the static
/// `welcome` widget, so nothing here calls out.
fn fixture() -> Fixture {
    let f = Fixture::new();
    entity(&f, "odd", "service", "payments-team");
    entity(&f, "other", "service", "platform-team");
    entity(&f, "site", "website", "payments-team");
    f.write(
        "entity-pages/service.yaml",
        r#"apiVersion: pharos.io/v1alpha1
kind: EntityPage
metadata: { name: service }
spec:
  for: { kind: component, type: service }
  sections:
    - { id: a, title: A, widget: welcome, default: on }
    - { id: b, title: B, widget: welcome }
"#,
    );
    f.write(
        "entity-pages/any-component.yaml",
        r#"apiVersion: pharos.io/v1alpha1
kind: EntityPage
metadata: { name: any-component }
spec:
  for: { kind: component }
  sections:
    - { id: a, title: A, widget: welcome, default: on }
"#,
    );
    f.commit("views");
    f
}

fn by_id<'a>(sections: &'a [EntitySectionView], id: &str) -> &'a EntitySectionView {
    sections.iter().find(|s| s.id == id).unwrap()
}

fn with_team(f: &Fixture) -> Engine {
    let mut engine = f.synced_engine();
    engine.set_input("team", Some("payments-team")).unwrap();
    engine
}

#[test]
fn entity_sections_reports_team_and_mine() {
    let f = fixture();
    let engine = with_team(&f);
    let odd = engine.entity_sections(ODD).unwrap();
    assert_eq!(odd.team.as_deref(), Some("payments-team"));
    assert_eq!(odd.mine, Some(true));
    assert_eq!(engine.entity_sections(OTHER).unwrap().mine, Some(false));
}

#[test]
fn no_team_means_no_mine() {
    let f = fixture();
    let engine = f.synced_engine();
    let odd = engine.entity_sections(ODD).unwrap();
    assert_eq!(odd.team, None);
    assert_eq!(odd.mine, None);
}

#[test]
fn nothing_stored_follows_the_defaults() {
    let f = fixture();
    let engine = with_team(&f);
    let view = engine.entity_sections(ODD).unwrap();
    assert_eq!(view.page.as_deref(), Some("service"));
    assert!(!view.has_override);
    assert!(by_id(&view.sections, "a").enabled);
    assert!(!by_id(&view.sections, "b").enabled);
    assert!(view.sections.iter().all(|s| !s.new));
    assert_eq!(
        engine.entity_sections(SITE).unwrap().page.as_deref(),
        Some("any-component")
    );
}
