//! Personal views (T-037a): the user's team, which entities are theirs, and the section
//! choices layered per page, scope and entity.

mod common;

use common::Fixture;
use pharos_engine::{ChoiceTarget, Engine, EngineError, EntitySectionView};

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
  presets:
    - { id: dev, title: Developer, description: "Just A", sections: [a] }
    - { id: none, title: Ownership, sections: [] }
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

fn save(engine: &mut Engine, entity: &str, target: ChoiceTarget, pairs: &[(&str, bool)]) {
    engine
        .save_section_choices(
            entity,
            target,
            pairs.iter().map(|(k, v)| ((*k).to_owned(), *v)).collect(),
        )
        .unwrap();
}

fn enabled(engine: &Engine, entity: &str, id: &str) -> bool {
    by_id(&engine.entity_sections(entity).unwrap().sections, id).enabled
}

#[test]
fn save_all_turns_a_section_off_everywhere() {
    let f = fixture();
    let mut engine = with_team(&f);
    save(&mut engine, ODD, ChoiceTarget::All, &[("a", false)]);
    assert!(!enabled(&engine, ODD, "a"));
    assert!(!enabled(&engine, OTHER, "a"));
    let err = engine.run_entity_section(ODD, "a").unwrap_err();
    assert!(matches!(err, EngineError::SectionOff(_)), "{err:?}");
}

#[test]
fn mine_layer_refines_all() {
    let f = fixture();
    let mut engine = with_team(&f);
    save(&mut engine, ODD, ChoiceTarget::All, &[("b", false)]);
    save(&mut engine, ODD, ChoiceTarget::Mine, &[("b", true)]);
    assert!(enabled(&engine, ODD, "b"));
    assert!(!enabled(&engine, OTHER, "b"));
    save(&mut engine, OTHER, ChoiceTarget::Others, &[("a", false)]);
    assert!(!enabled(&engine, OTHER, "a"));
    assert!(enabled(&engine, ODD, "a"));
}

#[test]
fn saving_all_clears_mine_and_others() {
    let f = fixture();
    let mut engine = with_team(&f);
    save(&mut engine, ODD, ChoiceTarget::Mine, &[("b", true)]);
    save(&mut engine, OTHER, ChoiceTarget::Others, &[("b", true)]);
    save(&mut engine, ODD, ChoiceTarget::All, &[]);
    assert!(!enabled(&engine, ODD, "b"));
    assert!(!enabled(&engine, OTHER, "b"));
}

#[test]
fn entity_override_wins_and_empty_override_clears_it() {
    let f = fixture();
    let mut engine = with_team(&f);
    save(&mut engine, ODD, ChoiceTarget::All, &[("b", true)]);
    save(&mut engine, ODD, ChoiceTarget::Entity, &[("b", false)]);
    let view = engine.entity_sections(ODD).unwrap();
    assert!(view.has_override);
    assert!(!by_id(&view.sections, "b").enabled);
    assert!(enabled(&engine, OTHER, "b"));
    save(&mut engine, ODD, ChoiceTarget::Entity, &[]);
    let view = engine.entity_sections(ODD).unwrap();
    assert!(!view.has_override);
    assert!(by_id(&view.sections, "b").enabled);
}

#[test]
fn mine_without_team_is_refused() {
    let f = fixture();
    let mut engine = f.synced_engine();
    for target in [ChoiceTarget::Mine, ChoiceTarget::Others] {
        let err = engine
            .save_section_choices(ODD, target, [("a".to_owned(), false)].into())
            .unwrap_err();
        assert!(matches!(err, EngineError::NoTeam), "{err:?}");
    }
    assert!(enabled(&engine, ODD, "a"));
    // Setting a team later shows nothing was stored.
    engine.set_input("team", Some("payments-team")).unwrap();
    assert!(enabled(&engine, ODD, "a"));
}

#[test]
fn unknown_ids_are_dropped_on_save_and_ignored_on_read() {
    let f = fixture();
    let mut engine = with_team(&f);
    save(
        &mut engine,
        ODD,
        ChoiceTarget::All,
        &[("ghost", true), ("b", true)],
    );
    // `ghost` appears once the platform adds it: it must follow its default (off), since
    // the save dropped it.
    f.write(
        "entity-pages/service.yaml",
        r#"apiVersion: pharos.io/v1alpha1
kind: EntityPage
metadata: { name: service }
spec:
  for: { kind: component, type: service }
  sections:
    - { id: a, title: A, widget: welcome, default: on }
    - { id: ghost, title: Ghost, widget: welcome }
"#,
    );
    f.resync(&mut engine, "ghost replaces b");
    let view = engine.entity_sections(ODD).unwrap();
    assert!(!by_id(&view.sections, "ghost").enabled);
    assert!(view.sections.iter().all(|s| s.id != "b"));
}

#[test]
fn typed_page_choices_do_not_leak() {
    let f = fixture();
    let mut engine = with_team(&f);
    save(&mut engine, ODD, ChoiceTarget::All, &[("a", false)]);
    assert!(!enabled(&engine, ODD, "a"));
    assert!(enabled(&engine, SITE, "a"));
}

#[test]
fn new_flag_after_seen() {
    let f = fixture();
    let mut engine = with_team(&f);
    engine.mark_sections_seen(ODD).unwrap();
    assert!(
        engine
            .entity_sections(ODD)
            .unwrap()
            .sections
            .iter()
            .all(|s| !s.new)
    );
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
    - { id: c, title: C, widget: welcome, default: on }
"#,
    );
    f.resync(&mut engine, "add c");
    let view = engine.entity_sections(ODD).unwrap();
    let new: Vec<_> = view
        .sections
        .iter()
        .filter(|s| s.new)
        .map(|s| s.id.as_str())
        .collect();
    assert_eq!(new, ["c"]);
    assert!(by_id(&view.sections, "c").enabled);
    // Seen per page: the other page never opened Customize, so nothing is new there.
    assert!(
        engine
            .entity_sections(SITE)
            .unwrap()
            .sections
            .iter()
            .all(|s| !s.new)
    );
    engine.mark_sections_seen(ODD).unwrap();
    assert!(
        engine
            .entity_sections(ODD)
            .unwrap()
            .sections
            .iter()
            .all(|s| !s.new)
    );
}

#[test]
fn no_page_is_refused() {
    let f = fixture();
    let mut engine = with_team(&f);
    let api = "api:default/payments-api";
    let err = engine
        .save_section_choices(api, ChoiceTarget::All, [("a".to_owned(), false)].into())
        .unwrap_err();
    assert!(matches!(err, EngineError::NoEntityPage(_)), "{err:?}");
    let err = engine.mark_sections_seen(api).unwrap_err();
    assert!(matches!(err, EngineError::NoEntityPage(_)), "{err:?}");
}

#[test]
fn override_with_only_removed_sections_is_no_override() {
    let f = fixture();
    let mut engine = with_team(&f);
    save(&mut engine, ODD, ChoiceTarget::Entity, &[("b", true)]);
    assert!(engine.entity_sections(ODD).unwrap().has_override);
    f.write(
        "entity-pages/service.yaml",
        r#"apiVersion: pharos.io/v1alpha1
kind: EntityPage
metadata: { name: service }
spec:
  for: { kind: component, type: service }
  sections:
    - { id: a, title: A, widget: welcome, default: on }
"#,
    );
    f.resync(&mut engine, "drop b");
    assert!(!engine.entity_sections(ODD).unwrap().has_override);
}

#[test]
fn override_stays_with_its_page() {
    let f = fixture();
    let mut engine = with_team(&f);
    save(&mut engine, ODD, ChoiceTarget::Entity, &[("a", false)]);
    assert!(!enabled(&engine, ODD, "a"));
    // odd becomes a website, so the untyped page (which also has an `a`) applies.
    entity(&f, "odd", "website", "payments-team");
    f.resync(&mut engine, "odd is a website");
    let view = engine.entity_sections(ODD).unwrap();
    assert_eq!(view.page.as_deref(), Some("any-component"));
    assert!(!view.has_override);
    assert!(by_id(&view.sections, "a").enabled);
}

fn set_one(engine: &mut Engine, entity: &str, target: ChoiceTarget, id: &str, on: bool) {
    engine.set_section_choice(entity, target, id, on).unwrap();
}

#[test]
fn set_one_keeps_other_choices() {
    let f = fixture();
    let mut engine = with_team(&f);
    save(&mut engine, ODD, ChoiceTarget::All, &[("a", false)]);
    set_one(&mut engine, ODD, ChoiceTarget::All, "b", true);
    assert!(!enabled(&engine, ODD, "a"));
    assert!(enabled(&engine, ODD, "b"));
}

#[test]
fn set_one_under_all_clears_that_id_from_team_scopes() {
    let f = fixture();
    let mut engine = with_team(&f);
    save(&mut engine, ODD, ChoiceTarget::Mine, &[("b", false)]);
    save(&mut engine, OTHER, ChoiceTarget::Others, &[("b", false)]);
    set_one(&mut engine, ODD, ChoiceTarget::All, "b", true);
    assert!(enabled(&engine, ODD, "b"));
    assert!(enabled(&engine, OTHER, "b"));
}

#[test]
fn set_one_under_all_keeps_other_team_choices() {
    let f = fixture();
    let mut engine = with_team(&f);
    save(&mut engine, ODD, ChoiceTarget::Mine, &[("a", false)]);
    set_one(&mut engine, ODD, ChoiceTarget::All, "b", true);
    assert!(!enabled(&engine, ODD, "a"));
    assert!(enabled(&engine, ODD, "b"));
}

#[test]
fn set_one_entity_creates_the_exception() {
    let f = fixture();
    let mut engine = with_team(&f);
    set_one(&mut engine, ODD, ChoiceTarget::Entity, "b", true);
    let odd = engine.entity_sections(ODD).unwrap();
    assert!(odd.has_override);
    assert!(by_id(&odd.sections, "b").enabled);
    assert!(!enabled(&engine, OTHER, "b"));
    assert!(!engine.entity_sections(OTHER).unwrap().has_override);
}

#[test]
fn set_one_refuses_unknown_ids_and_missing_team() {
    let f = fixture();
    let mut engine = with_team(&f);
    let err = engine
        .set_section_choice(ODD, ChoiceTarget::All, "ghost", true)
        .unwrap_err();
    assert!(matches!(err, EngineError::UnknownSection(_)), "{err:?}");
    let bare = fixture();
    let mut no_team = bare.synced_engine();
    let err = no_team
        .set_section_choice(ODD, ChoiceTarget::Mine, "b", true)
        .unwrap_err();
    assert!(matches!(err, EngineError::NoTeam), "{err:?}");
}

#[test]
fn entity_sections_lists_presets_in_template_order() {
    let f = fixture();
    let engine = with_team(&f);
    let view = engine.entity_sections(ODD).unwrap();
    let ids: Vec<&str> = view.presets.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["dev", "none"]);
    assert_eq!(view.presets[0].sections, ["a"]);
    assert_eq!(view.presets[0].description.as_deref(), Some("Just A"));
    assert_eq!(view.presets[1].description, None);
}

#[test]
fn no_page_means_no_presets() {
    let f = fixture();
    let engine = with_team(&f);
    let group = engine
        .entity_sections("group:default/payments-team")
        .unwrap();
    assert!(group.page.is_none());
    assert!(group.presets.is_empty());
    // The untyped page declares none.
    assert!(engine.entity_sections(SITE).unwrap().presets.is_empty());
}

#[test]
fn my_team_is_the_normalised_group_ref() {
    let f = fixture();
    let engine = with_team(&f);
    assert_eq!(
        engine.my_team().unwrap().as_deref(),
        Some("group:default/payments-team")
    );
    // The palette marks "yours" by plain string equality with the owner.
    let odd = engine
        .list_entities(&Default::default())
        .unwrap()
        .into_iter()
        .find(|e| e.entity_ref == ODD)
        .unwrap();
    assert_eq!(odd.owner.as_deref(), Some("group:default/payments-team"));
}

#[test]
fn my_team_is_none_without_a_team() {
    let f = fixture();
    assert_eq!(f.synced_engine().my_team().unwrap(), None);
}
