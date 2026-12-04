//! Entity sections (T-036b): the page that matches an entity, what each section needs, and
//! `run_entity_section` refusing anything that is unknown, unavailable, off or unapproved.

mod common;

use common::Fixture;
use pharos_engine::{Engine, EngineError, EntitySectionView, PlacementStatus};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::thread;

const ODD: &str = "component:default/odd";

/// Answers one connection per canned response, in order, and records each request head.
struct Server {
    origin: String,
    requests: Arc<Mutex<Vec<String>>>,
}

fn serve(responses: usize) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let requests = Arc::new(Mutex::new(Vec::new()));
    let seen = requests.clone();
    thread::spawn(move || {
        for _ in 0..responses {
            let Ok((mut stream, _)) = listener.accept() else {
                return;
            };
            let mut head = Vec::new();
            let mut byte = [0u8; 1];
            while !head.ends_with(b"\r\n\r\n") && stream.read(&mut byte).unwrap_or(0) == 1 {
                head.push(byte[0]);
            }
            seen.lock()
                .unwrap()
                .push(String::from_utf8_lossy(&head).into_owned());
            let body = "[]";
            let _ = stream.write_all(
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .as_bytes(),
            );
        }
    });
    Server { origin, requests }
}

fn widget(f: &Fixture, name: &str, spec: &str) {
    f.write(
        &format!("widgets/{name}/widget.yaml"),
        &format!(
            "apiVersion: pharos.io/v1alpha1\nkind: Widget\nmetadata: {{ name: {name} }}\nspec:\n{spec}\n"
        ),
    );
}

/// The example repo, a `Service` component `odd`, a page for component/service and the
/// widgets its sections use. The http widgets call `origin`.
fn fixture(origin: &str) -> Fixture {
    let f = Fixture::new();
    f.write(
        "catalog/odd.yaml",
        r#"apiVersion: backstage.io/v1alpha1
kind: Component
metadata:
  name: odd
  annotations:
    t/id: "42"
    t/empty: ""
spec:
  type: Service
  lifecycle: production
  owner: payments-team
"#,
    );
    let http = |name: &str, path: &str| {
        widget(
            &f,
            name,
            &format!(
                "  source:\n    type: http\n    url: \"{origin}/{path}\"\n  view: {{ type: raw }}"
            ),
        )
    };
    http("sec-http", "{{ annotations.t/id }}");
    http("sec-off", "off");
    http("sec-empty", "empty");
    http("sec-src", "{{ annotations.t/nope }}");
    http("sec-field", "{{ entity.system }}");
    http("sec-title", "{{ entity.title }}");
    f.write(
        "catalog/blank.yaml",
        r#"apiVersion: backstage.io/v1alpha1
kind: Component
metadata:
  name: blank
  title: ""
spec:
  type: service
  lifecycle: production
  owner: payments-team
"#,
    );
    f.write(
        "entity-pages/component.yaml",
        r#"apiVersion: pharos.io/v1alpha1
kind: EntityPage
metadata: { name: component }
spec:
  for: { kind: component, type: SERVICE }
  sections:
    - { id: on-http, title: Http, widget: sec-http, width: 7, default: on }
    - { id: off-sec, title: Off, widget: sec-off }
    - { id: needs-empty, title: Empty, widget: sec-empty, default: on, when: { annotation: t/empty } }
    - { id: needs-src, title: Src, widget: sec-src, default: on }
    - { id: static-sec, title: Static, widget: welcome, default: on }
    - { id: needs-field, title: Field, widget: sec-field, default: on }
    - { id: needs-title, title: Title, widget: sec-title, default: on }
"#,
    );
    f.commit("sections");
    f
}

fn synced(f: &Fixture, approve: bool) -> Engine {
    let mut engine = Engine::open(&f.data).unwrap();
    engine.add_source(&f.url(), "main").unwrap();
    let plan = engine.plan_sync().unwrap();
    assert_eq!(plan.errors(), 0, "{:?}", plan.diagnostics);
    engine.apply_sync(approve).unwrap();
    engine
}

fn by_id<'a>(sections: &'a [EntitySectionView], id: &str) -> &'a EntitySectionView {
    sections.iter().find(|s| s.id == id).unwrap()
}

#[test]
fn sections_follow_the_template_with_derived_fields() {
    let server = serve(0);
    let f = fixture(&server.origin);
    let engine = synced(&f, true);
    let view = engine.entity_sections(ODD).unwrap();
    assert_eq!(view.page.as_deref(), Some("component"));
    let ids: Vec<_> = view.sections.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "on-http",
            "off-sec",
            "needs-empty",
            "needs-src",
            "static-sec",
            "needs-field",
            "needs-title"
        ]
    );
    let on = by_id(&view.sections, "on-http");
    assert!(on.enabled && on.default_on);
    assert!(on.missing_annotations.is_empty());
    assert!(on.needs.hosts.contains(&server.origin), "{:?}", on.needs);
    assert_eq!(on.placement.w, 7);
    assert_eq!(on.placement.status, PlacementStatus::Runnable);
    assert!(!by_id(&view.sections, "off-sec").enabled);
    assert_eq!(
        by_id(&view.sections, "needs-empty").missing_annotations,
        ["t/empty"]
    );
    assert_eq!(
        by_id(&view.sections, "needs-src").missing_annotations,
        ["t/nope"]
    );
    assert_eq!(
        by_id(&view.sections, "static-sec").placement.status,
        PlacementStatus::Static
    );
    assert!(server.requests.lock().unwrap().is_empty());
}

#[test]
fn page_matching_ignores_case() {
    let server = serve(0);
    let f = fixture(&server.origin);
    let engine = synced(&f, true);
    assert_eq!(
        engine.entity_sections(ODD).unwrap().page.as_deref(),
        Some("component")
    );
    let api = engine.entity_sections("api:default/payments-api").unwrap();
    assert_eq!(api.page, None);
    assert!(api.sections.is_empty());
}

#[test]
fn unapproved_section_needs_approval_and_does_not_run() {
    let server = serve(1);
    let f = fixture(&server.origin);
    let engine = synced(&f, false);
    let view = engine.entity_sections(ODD).unwrap();
    assert!(matches!(
        by_id(&view.sections, "on-http").placement.status,
        PlacementStatus::NeedsApproval { .. }
    ));
    let err = engine.run_entity_section(ODD, "on-http").unwrap_err();
    assert!(matches!(err, EngineError::NeedsApproval(_)), "{err:?}");
    assert!(server.requests.lock().unwrap().is_empty());
}

#[test]
fn run_entity_section_runs_an_enabled_available_section() {
    let server = serve(1);
    let f = fixture(&server.origin);
    let mut engine = synced(&f, false);
    engine.approve_widget("sec-http").unwrap();
    engine.run_entity_section(ODD, "on-http").unwrap();
    let requests = server.requests.lock().unwrap();
    assert!(requests[0].starts_with("GET /42 "), "{requests:?}");
}

#[test]
fn run_entity_section_refuses_off_unavailable_and_unknown() {
    let server = serve(1);
    let f = fixture(&server.origin);
    let engine = synced(&f, true);
    let err = |r: &str, id: &str| engine.run_entity_section(r, id).unwrap_err();
    assert!(matches!(err(ODD, "off-sec"), EngineError::SectionOff(_)));
    match err(ODD, "needs-empty") {
        EngineError::SectionUnavailable {
            section,
            missing,
            fields,
        } => {
            assert_eq!(section, "needs-empty");
            assert_eq!(missing, ["t/empty"]);
            assert!(fields.is_empty());
        }
        other => panic!("{other:?}"),
    }
    assert!(matches!(
        err(ODD, "needs-src"),
        EngineError::SectionUnavailable { .. }
    ));
    assert!(matches!(err(ODD, "nope"), EngineError::UnknownSection(_)));
    assert!(matches!(
        err("api:default/payments-api", "on-http"),
        EngineError::UnknownSection(_)
    ));
    assert!(server.requests.lock().unwrap().is_empty());
}

#[test]
fn bad_or_unknown_ref_is_reported() {
    let server = serve(0);
    let f = fixture(&server.origin);
    let engine = synced(&f, true);
    assert!(matches!(
        engine.entity_sections("::"),
        Err(EngineError::BadRef(_))
    ));
    assert!(matches!(
        engine.entity_sections("component:default/ghost"),
        Err(EngineError::UnknownEntity(_))
    ));
    assert!(matches!(
        engine.run_entity_section("component:default/ghost", "on-http"),
        Err(EngineError::UnknownEntity(_))
    ));
}

#[test]
fn missing_entity_field_makes_a_section_unavailable() {
    let server = serve(1);
    let f = fixture(&server.origin);
    let engine = synced(&f, true);
    let view = engine.entity_sections(ODD).unwrap();
    let s = by_id(&view.sections, "needs-field");
    assert_eq!(s.missing_fields, ["system"]);
    assert!(s.missing_annotations.is_empty());
    assert!(by_id(&view.sections, "on-http").missing_fields.is_empty());
    match engine.run_entity_section(ODD, "needs-field").unwrap_err() {
        EngineError::SectionUnavailable {
            section,
            missing,
            fields,
        } => {
            assert_eq!(section, "needs-field");
            assert!(missing.is_empty());
            assert_eq!(fields, ["system"]);
        }
        other => panic!("{other:?}"),
    }
    assert!(server.requests.lock().unwrap().is_empty());
}

#[test]
fn empty_entity_field_counts_as_missing() {
    let server = serve(0);
    let f = fixture(&server.origin);
    let engine = synced(&f, true);
    let view = engine.entity_sections("component:default/blank").unwrap();
    assert_eq!(
        by_id(&view.sections, "needs-title").missing_fields,
        ["title"]
    );
}
