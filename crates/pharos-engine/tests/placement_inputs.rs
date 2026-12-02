//! Values typed into a user placement (`set_placement_inputs`): stored apart from the
//! template values Customize copies, validated against the widget's declared inputs, and
//! used at run time as plain user data (percent-encoded whole in URLs).

mod common;

use common::Fixture;
use pharos_engine::{DashboardView, Engine, EngineError, PlacementStatus};
use serde_json::json;
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::thread;

/// Answers one connection per canned response, in order, and records each request head.
struct Server {
    origin: String,
    requests: Arc<Mutex<Vec<String>>>,
}

fn serve(responses: Vec<String>) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let requests = Arc::new(Mutex::new(Vec::new()));
    let seen = requests.clone();
    thread::spawn(move || {
        for response in responses {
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
            let _ = stream.write_all(response.as_bytes());
        }
    });
    Server { origin, requests }
}

fn json_ok(body: &str) -> String {
    format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

/// The example repo plus an `echo-ns` widget (`ns` required, enum inputs `level` and
/// `squad`), an http widget calling `origin` when given, and a platform `local`
/// dashboard placing `echo-ns` with a copied-style template value.
fn engine(origin: Option<&str>) -> Engine {
    let f = Fixture::new();
    f.write(
        "widgets/echo-ns/widget.yaml",
        r#"apiVersion: pharos.io/v1alpha1
kind: Widget
metadata: { name: echo-ns, version: 0.1.0 }
spec:
  inputs:
    ns: { type: string, required: true }
    level: { type: enum, values: [low, high], required: false }
    squad: { type: enum, from: catalog/teams/, field: metadata.name, required: false }
  source:
    type: command
    executable: echo
    args: ["{{ inputs.ns }}"]
  view: { type: raw }
"#,
    );
    if let Some(origin) = origin {
        f.write(
            "widgets/local-api/widget.yaml",
            &format!(
                r#"apiVersion: pharos.io/v1alpha1
kind: Widget
metadata: {{ name: local-api, version: 0.1.0 }}
spec:
  inputs:
    project: {{ type: string, required: true }}
  source:
    type: http
    url: "{origin}/api/{{{{ inputs.project }}}}/pipelines"
  view:
    type: table
    columns: [ {{ field: id }} ]
"#
            ),
        );
    }
    if origin.is_some() {
        f.write(
            "dashboards/remote.yaml",
            r#"apiVersion: pharos.io/v1alpha1
kind: Dashboard
metadata: { name: remote }
spec:
  widgets:
    - { widget: local-api, x: 0, y: 0, w: 6, h: 2, inputs: { project: "{{ user.aws_profile }}" } }
"#,
        );
    }
    f.write(
        "dashboards/local.yaml",
        r#"apiVersion: pharos.io/v1alpha1
kind: Dashboard
metadata: { name: local }
spec:
  widgets:
    - { widget: echo-ns, x: 0, y: 0, w: 6, h: 2, inputs: { ns: "copied-{{ user.team }}" } }
"#,
    );
    f.commit("placement input widgets");
    let mut engine = f.synced_engine();
    engine.set_input("team", Some("payments-team")).unwrap();
    // The fixture's temp dir must outlive the engine's clone.
    std::mem::forget(f);
    engine
}

fn values(pairs: &[(&str, Option<&str>)]) -> BTreeMap<String, Option<String>> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.map(str::to_string)))
        .collect()
}

fn typed(view: &DashboardView, index: usize) -> BTreeMap<String, String> {
    view.placements[index].typed_inputs.clone()
}

/// A new user dashboard with `widget` placed `count` times; returns its id and the row ids.
fn user_dashboard(engine: &mut Engine, widget: &str, count: usize) -> (String, Vec<u32>) {
    let id = engine.create_dashboard("Mine").unwrap().id;
    let mut view = None;
    for _ in 0..count {
        view = Some(engine.add_widget(&id, widget, None).unwrap());
    }
    let ids = view
        .unwrap()
        .placements
        .iter()
        .map(|p| p.id.unwrap())
        .collect();
    (id, ids)
}

fn echoed(engine: &Engine, dashboard: &str, index: usize) -> serde_json::Value {
    engine.run_placement(dashboard, &[index]).unwrap().rows[0].clone()
}

fn invalid_key(err: &EngineError) -> Option<&str> {
    match err {
        EngineError::InvalidValue { key, .. } => Some(key),
        _ => None,
    }
}

#[test]
fn set_then_run_uses_typed_value() {
    let mut engine = engine(None);
    let (id, rows) = user_dashboard(&mut engine, "echo-ns", 1);
    let err = engine.run_placement(&id, &[0]).unwrap_err();
    assert!(
        matches!(&err, EngineError::NeedsSetup(w) if w == "echo-ns"),
        "{err:?}"
    );

    let view = engine
        .set_placement_inputs(&id, rows[0], &values(&[("ns", Some("  kube-system "))]))
        .unwrap();
    assert_eq!(
        typed(&view, 0),
        BTreeMap::from([("ns".to_string(), "kube-system".to_string())])
    );
    assert!(view.placements[0].inputs.is_empty());
    assert_eq!(echoed(&engine, &id, 0), json!({ "value": "kube-system" }));
}

#[test]
fn placements_keep_separate_values() {
    let mut engine = engine(None);
    let (id, rows) = user_dashboard(&mut engine, "echo-ns", 2);
    engine
        .set_placement_inputs(&id, rows[0], &values(&[("ns", Some("alpha"))]))
        .unwrap();
    engine
        .set_placement_inputs(&id, rows[1], &values(&[("ns", Some("beta"))]))
        .unwrap();

    assert_eq!(echoed(&engine, &id, 0), json!({ "value": "alpha" }));
    assert_eq!(echoed(&engine, &id, 1), json!({ "value": "beta" }));
}

#[test]
fn typed_value_is_encoded_whole_in_urls() {
    let server = serve(vec![json_ok(r#"[{"id": 1}]"#)]);
    let mut engine = engine(Some(&server.origin));
    let (id, rows) = user_dashboard(&mut engine, "local-api", 1);
    engine
        .set_placement_inputs(&id, rows[0], &values(&[("project", Some("acme/backend"))]))
        .unwrap();

    let data = engine.run_placement(&id, &[0]).unwrap();
    assert_eq!(data.rows, vec![json!({ "id": 1 })]);
    let requests = server.requests.lock().unwrap();
    assert!(
        requests[0].starts_with("GET /api/acme%2Fbackend/pipelines "),
        "{}",
        requests[0]
    );
}

#[test]
fn dot_segment_typed_value_refused() {
    let mut engine = engine(None);
    let (id, rows) = user_dashboard(&mut engine, "echo-ns", 1);
    for value in [".", "..", "  .. "] {
        let err = engine
            .set_placement_inputs(&id, rows[0], &values(&[("ns", Some(value))]))
            .unwrap_err();
        assert_eq!(invalid_key(&err), Some("ns"), "{value:?}: {err:?}");
    }
    let view = engine
        .dashboards()
        .unwrap()
        .into_iter()
        .find(|d| d.id == id)
        .unwrap();
    assert!(typed(&view, 0).is_empty());
}

#[test]
fn dot_segment_user_value_fails_before_sending() {
    let server = serve(vec![json_ok(r#"[{"id": 1}]"#)]);
    let mut engine = engine(Some(&server.origin));
    engine.set_input("aws_profile", Some("..")).unwrap();

    let err = engine.run_placement("p:remote", &[0]).unwrap_err();
    assert_eq!(invalid_key(&err), Some("user.aws_profile"), "{err:?}");
    assert!(server.requests.lock().unwrap().is_empty());
}

#[test]
fn dots_and_delimiters_inside_a_value_stay_one_segment() {
    let server = serve(vec![json_ok("[]"), json_ok("[]")]);
    let mut engine = engine(Some(&server.origin));
    let (id, rows) = user_dashboard(&mut engine, "local-api", 1);
    for value in ["../x", "a?b#c"] {
        engine
            .set_placement_inputs(&id, rows[0], &values(&[("project", Some(value))]))
            .unwrap();
        engine.run_placement(&id, &[0]).unwrap();
    }
    let requests = server.requests.lock().unwrap();
    assert!(
        requests[0].starts_with("GET /api/..%2Fx/pipelines "),
        "{}",
        requests[0]
    );
    assert!(
        requests[1].starts_with("GET /api/a%3Fb%23c/pipelines "),
        "{}",
        requests[1]
    );
}

#[test]
fn copied_template_still_renders() {
    let mut engine = engine(None);
    let view = engine.customize_dashboard("p:local").unwrap();
    assert_eq!(
        view.placements[0].inputs,
        BTreeMap::from([("ns".to_string(), "copied-{{ user.team }}".to_string())])
    );
    assert!(typed(&view, 0).is_empty());
    assert_eq!(
        echoed(&engine, &view.id, 0),
        json!({ "value": "copied-payments-team" })
    );
}

#[test]
fn typed_overrides_copied_then_clear_falls_back() {
    let mut engine = engine(None);
    let view = engine.customize_dashboard("p:local").unwrap();
    let row = view.placements[0].id.unwrap();

    let view = engine
        .set_placement_inputs(&view.id, row, &values(&[("ns", Some("mine"))]))
        .unwrap();
    assert_eq!(
        view.placements[0].inputs["ns"], "copied-{{ user.team }}",
        "the copied value is kept"
    );
    assert_eq!(echoed(&engine, &view.id, 0), json!({ "value": "mine" }));

    let view = engine
        .set_placement_inputs(&view.id, row, &values(&[("ns", None)]))
        .unwrap();
    assert!(typed(&view, 0).is_empty());
    assert_eq!(
        echoed(&engine, &view.id, 0),
        json!({ "value": "copied-payments-team" })
    );
}

#[test]
fn template_value_refused() {
    let mut engine = engine(None);
    let (id, rows) = user_dashboard(&mut engine, "echo-ns", 1);
    for value in ["{{ user.team }}", "a }} b", "x{{"] {
        let err = engine
            .set_placement_inputs(&id, rows[0], &values(&[("ns", Some(value))]))
            .unwrap_err();
        assert_eq!(invalid_key(&err), Some("ns"), "{value}: {err:?}");
    }
}

#[test]
fn unknown_key_refused() {
    let mut engine = engine(None);
    let (id, rows) = user_dashboard(&mut engine, "echo-ns", 1);
    let err = engine
        .set_placement_inputs(
            &id,
            rows[0],
            &values(&[("ns", Some("kept-out")), ("nope", Some("x"))]),
        )
        .unwrap_err();
    assert!(
        matches!(&err, EngineError::Undeclared(k) if k == "nope"),
        "{err:?}"
    );
    // All-or-nothing: the valid key was not written either.
    let view = engine
        .dashboards()
        .unwrap()
        .into_iter()
        .find(|d| d.id == id)
        .unwrap();
    assert!(typed(&view, 0).is_empty());
}

#[test]
fn enum_outside_choices_refused() {
    let mut engine = engine(None);
    let (id, rows) = user_dashboard(&mut engine, "echo-ns", 1);
    for (key, bad) in [("level", "medium"), ("squad", "nope-team")] {
        let err = engine
            .set_placement_inputs(&id, rows[0], &values(&[(key, Some(bad))]))
            .unwrap_err();
        assert_eq!(invalid_key(&err), Some(key), "{err:?}");
    }
    let view = engine
        .set_placement_inputs(
            &id,
            rows[0],
            &values(&[("level", Some("high")), ("squad", Some("payments-team"))]),
        )
        .unwrap();
    assert_eq!(typed(&view, 0)["level"], "high");
    assert_eq!(typed(&view, 0)["squad"], "payments-team");
}

#[test]
fn too_long_refused() {
    let mut engine = engine(None);
    let (id, rows) = user_dashboard(&mut engine, "echo-ns", 1);
    let long = "x".repeat(1025);
    let err = engine
        .set_placement_inputs(&id, rows[0], &values(&[("ns", Some(&long))]))
        .unwrap_err();
    assert_eq!(invalid_key(&err), Some("ns"), "{err:?}");

    let max = "x".repeat(1024);
    let view = engine
        .set_placement_inputs(&id, rows[0], &values(&[("ns", Some(&max))]))
        .unwrap();
    assert_eq!(typed(&view, 0)["ns"], max);
}

#[test]
fn platform_dashboard_refused() {
    let mut engine = engine(None);
    let err = engine
        .set_placement_inputs("p:local", 0, &values(&[("ns", Some("x"))]))
        .unwrap_err();
    assert!(matches!(&err, EngineError::ReadOnlyDashboard(_)), "{err:?}");
}

#[test]
fn group_refused() {
    let mut engine = engine(None);
    let id = engine.create_dashboard("Mine").unwrap().id;
    let group = engine.create_group(&id, "Infra", None).unwrap().placements[0]
        .id
        .unwrap();
    let err = engine
        .set_placement_inputs(&id, group, &values(&[("ns", Some("x"))]))
        .unwrap_err();
    assert_eq!(invalid_key(&err), Some("placement"), "{err:?}");

    let composite = engine
        .add_widget(&id, "on-call-overview", None)
        .unwrap()
        .placements[1]
        .id
        .unwrap();
    let err = engine
        .set_placement_inputs(&id, composite, &BTreeMap::new())
        .unwrap_err();
    assert_eq!(invalid_key(&err), Some("placement"), "{err:?}");
}

#[test]
fn absent_keys_untouched_and_empty_removes() {
    let mut engine = engine(None);
    let (id, rows) = user_dashboard(&mut engine, "echo-ns", 1);
    engine
        .set_placement_inputs(
            &id,
            rows[0],
            &values(&[("ns", Some("kube-system")), ("level", Some("low"))]),
        )
        .unwrap();

    let view = engine
        .set_placement_inputs(&id, rows[0], &values(&[("level", Some("   "))]))
        .unwrap();
    assert_eq!(
        typed(&view, 0),
        BTreeMap::from([("ns".to_string(), "kube-system".to_string())])
    );

    let view = engine
        .set_placement_inputs(&id, rows[0], &values(&[("ns", None)]))
        .unwrap();
    assert!(typed(&view, 0).is_empty());
}

fn placement_status(view: &DashboardView, index: usize) -> &PlacementStatus {
    &view.placements[index].status
}

#[test]
fn missing_required_input_shows_needs_setup_until_typed() {
    let mut engine = engine(None);
    let (id, rows) = user_dashboard(&mut engine, "echo-ns", 1);
    let view = engine
        .dashboards()
        .unwrap()
        .into_iter()
        .find(|d| d.id == id)
        .unwrap();
    assert_eq!(
        placement_status(&view, 0),
        &PlacementStatus::NeedsSetup {
            inputs: vec![],
            secrets: vec![],
            placement_inputs: vec!["ns".into()],
        }
    );
    let view = engine
        .set_placement_inputs(&id, rows[0], &values(&[("ns", Some("kube-system"))]))
        .unwrap();
    assert_eq!(placement_status(&view, 0), &PlacementStatus::Runnable);
}

#[test]
fn stale_typed_enum_needs_setup_and_refuses_to_run() {
    let f = Fixture::new();
    f.write(
        "widgets/pick-team/widget.yaml",
        r#"apiVersion: pharos.io/v1alpha1
kind: Widget
metadata: { name: pick-team, version: 0.1.0 }
spec:
  inputs:
    squad: { type: enum, from: catalog/teams/, field: metadata.name, required: true }
  source:
    type: command
    executable: echo
    args: ["{{ inputs.squad }}"]
  view: { type: raw }
"#,
    );
    f.commit("pick-team");
    let mut engine = f.synced_engine();
    let (id, rows) = user_dashboard(&mut engine, "pick-team", 1);
    let view = engine
        .set_placement_inputs(&id, rows[0], &values(&[("squad", Some("payments-team"))]))
        .unwrap();
    assert_eq!(placement_status(&view, 0), &PlacementStatus::Runnable);
    assert_eq!(echoed(&engine, &id, 0), json!({ "value": "payments-team" }));

    // Out of the team list but still in the catalog, so owner refs elsewhere stay valid.
    f.write(
        "catalog/archived/payments-team.yaml",
        &std::fs::read_to_string(f.origin.join("catalog/teams/payments-team.yaml")).unwrap(),
    );
    f.delete("catalog/teams/payments-team.yaml");
    f.resync(&mut engine, "drop team");
    let view = engine
        .dashboards()
        .unwrap()
        .into_iter()
        .find(|d| d.id == id)
        .unwrap();
    assert_eq!(
        placement_status(&view, 0),
        &PlacementStatus::NeedsSetup {
            inputs: vec![],
            secrets: vec![],
            placement_inputs: vec!["squad".into()],
        }
    );
    let err = engine.run_placement(&id, &[0]).unwrap_err();
    assert!(
        matches!(&err, EngineError::NeedsSetup(w) if w == "pick-team"),
        "{err:?}"
    );
}
