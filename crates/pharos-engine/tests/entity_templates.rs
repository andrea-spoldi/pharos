//! Widgets run for one catalog entity (T-036a): `entity.*` and `annotations.*` values are
//! untrusted text. They stay inside the URL part, glob segment or argument they fill, and never
//! widen what the widget was approved to touch.

mod common;

use common::Fixture;
use pharos_engine::{Engine, EngineError};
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

fn http_widget(f: &Fixture, name: &str, url: &str) {
    widget(
        f,
        name,
        &format!("  source:\n    type: http\n    url: \"{url}\"\n  view: {{ type: raw }}"),
    );
}

fn glob_widget(f: &Fixture, name: &str, glob: &str) {
    widget(
        f,
        name,
        &format!(
            "  source:\n    type: file\n    path: ../../ent-docs/\n    glob: \"{glob}\"\n  view: {{ type: raw }}"
        ),
    );
}

fn echo_widget(f: &Fixture, name: &str, args: &str) {
    widget(
        f,
        name,
        &format!(
            "  source:\n    type: command\n    executable: echo\n    args: {args}\n  view: {{ type: raw }}"
        ),
    );
}

/// The example repo plus a component `odd` whose annotations hold awkward values.
fn fixture() -> Fixture {
    let f = Fixture::new();
    f.write(
        "catalog/odd.yaml",
        r#"apiVersion: backstage.io/v1alpha1
kind: Component
metadata:
  name: odd
  annotations:
    t/dots: ../x
    t/query: a?b=c
    t/pct: "%2F"
    t/utf: é
    t/passwd: ../../etc/passwd
    t/flag: --kubeconfig=/tmp/x
    t/star: "*"
    t/tpl: "{{ secrets.GITLAB_TOKEN }}"
spec:
  type: service
  lifecycle: production
  owner: payments-team
"#,
    );
    f.write("ent-docs/odd.md", "odd docs");
    f.write("ent-docs/other.md", "other docs");
    f
}

fn rows(data: &pharos_engine::WidgetData) -> Vec<serde_json::Value> {
    serde_json::to_value(&data.rows)
        .unwrap()
        .as_array()
        .unwrap()
        .clone()
}

fn request_line(server: &Server) -> String {
    let requests = server.requests.lock().unwrap();
    requests
        .first()
        .expect("one request")
        .lines()
        .next()
        .unwrap()
        .to_owned()
}

#[test]
fn catalog_values_stay_in_their_url_part() {
    let server = serve(1);
    let f = fixture();
    http_widget(
        &f,
        "ent-http",
        &format!(
            "{}/p/{{{{ annotations.t/dots }}}}/{{{{ annotations.t/utf }}}}?q={{{{ annotations.t/query }}}}&r={{{{ annotations.t/pct }}}}&o={{{{ entity.owner }}}}",
            server.origin
        ),
    );
    f.commit("entity widget");
    let engine = f.synced_engine();
    engine.run_widget_for_entity("ent-http", ODD).unwrap();
    let line = request_line(&server);
    assert!(
        line.starts_with(
            "GET /p/..%2Fx/%C3%A9?q=a%3Fb%3Dc&r=%252F&o=group%3Adefault%2Fpayments-team "
        ),
        "{line}"
    );
}

#[test]
fn annotation_values_are_never_rendered() {
    let server = serve(1);
    let f = fixture();
    http_widget(
        &f,
        "ent-tpl",
        &format!("{}/t/{{{{ annotations.t/tpl }}}}", server.origin),
    );
    f.commit("entity widget");
    let engine = f.synced_engine();
    engine.run_widget_for_entity("ent-tpl", ODD).unwrap();
    let line = request_line(&server);
    assert!(
        line.starts_with("GET /t/%7B%7B%20secrets.GITLAB_TOKEN%20%7D%7D "),
        "{line}"
    );
}

#[test]
fn missing_annotation_is_missing_value() {
    let server = serve(1);
    let f = fixture();
    http_widget(
        &f,
        "ent-none",
        &format!("{}/n/{{{{ annotations.t/none }}}}", server.origin),
    );
    f.commit("entity widget");
    let engine = f.synced_engine();
    let err = engine.run_widget_for_entity("ent-none", ODD).unwrap_err();
    assert!(
        matches!(&err, EngineError::MissingValue(k) if k == "annotations.t/none"),
        "{err:?}"
    );
    assert!(server.requests.lock().unwrap().is_empty());
}

#[test]
fn glob_reads_only_the_entitys_file() {
    let f = fixture();
    glob_widget(&f, "ent-docs", "{{ entity.name }}.md");
    f.commit("entity widget");
    let engine = f.synced_engine();
    let data = engine.run_widget_for_entity("ent-docs", ODD).unwrap();
    let rows = rows(&data);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0]["value"], "odd docs");
}

#[test]
fn glob_refuses_path_like_values() {
    let f = fixture();
    glob_widget(&f, "ent-passwd", "{{ annotations.t/passwd }}");
    glob_widget(&f, "ent-star", "{{ annotations.t/star }}.md");
    f.commit("entity widgets");
    let engine = f.synced_engine();
    let err = engine.run_widget_for_entity("ent-passwd", ODD).unwrap_err();
    assert!(
        matches!(&err, EngineError::InvalidValue { key, .. } if key == "annotations.t/passwd"),
        "{err:?}"
    );
    let data = engine.run_widget_for_entity("ent-star", ODD).unwrap();
    assert!(
        rows(&data).is_empty(),
        "`*` is escaped, so it matches no file"
    );
}

#[test]
fn entity_names_cannot_carry_paths() {
    let f = fixture();
    f.write(
        "catalog/evil.yaml",
        "apiVersion: backstage.io/v1alpha1\nkind: Component\nmetadata: { name: \"../../etc/passwd\" }\nspec: { type: service, lifecycle: production, owner: payments-team }\n",
    );
    glob_widget(&f, "ent-docs", "{{ entity.name }}.md");
    f.commit("evil entity");
    let mut engine = Engine::open(&f.data).unwrap();
    engine.add_source(&f.url(), "main").unwrap();
    engine.plan_sync().unwrap();
    // The bad name is a lint error, so the sync can't be applied at all.
    assert!(engine.apply_sync(true).is_err());
    let f = fixture();
    glob_widget(&f, "ent-docs", "{{ entity.name }}.md");
    f.commit("entity widget");
    let engine = f.synced_engine();
    let err = engine
        .run_widget_for_entity("ent-docs", "component:default/../../etc/passwd")
        .unwrap_err();
    assert!(
        matches!(err, EngineError::BadRef(_) | EngineError::UnknownEntity(_)),
        "{err:?}"
    );
}

#[test]
fn catalog_value_cannot_start_an_arg() {
    let f = fixture();
    echo_widget(&f, "ent-flag", r#"["{{ annotations.t/flag }}"]"#);
    echo_widget(
        &f,
        "ent-ok",
        r#"["--x={{ annotations.t/flag }}", "{{ entity.name }}"]"#,
    );
    f.commit("entity widgets");
    let engine = f.synced_engine();
    let err = engine.run_widget_for_entity("ent-flag", ODD).unwrap_err();
    assert!(
        matches!(&err, EngineError::InvalidValue { reason, .. } if reason.contains("can't start a command argument")),
        "{err:?}"
    );
    let data = engine.run_widget_for_entity("ent-ok", ODD).unwrap();
    let rows = rows(&data);
    assert_eq!(
        rows[0]["value"].as_str().unwrap().trim(),
        "--x=--kubeconfig=/tmp/x odd"
    );
}

#[test]
fn catalog_value_cannot_start_an_arg_after_an_empty_value() {
    let f = fixture();
    widget(
        &f,
        "ent-prefix",
        "  inputs:\n    prefix: { type: string, default: \"\" }\n  source:\n    type: command\n    executable: echo\n    args: [\"{{ inputs.prefix }}{{ annotations.t/flag }}\"]\n  view: { type: raw }",
    );
    f.commit("entity widget");
    let engine = f.synced_engine();
    let err = engine.run_widget_for_entity("ent-prefix", ODD).unwrap_err();
    assert!(
        matches!(&err, EngineError::InvalidValue { key, reason } if key == "annotations.t/flag" && reason.contains("can't start a command argument")),
        "{err:?}"
    );
}

#[test]
fn dashboard_placement_of_entity_widget_is_entity_only() {
    let f = fixture();
    http_widget(
        &f,
        "ent-http",
        "https://gitlab.com/p/{{ annotations.t/dots }}",
    );
    f.write(
        "dashboards/local.yaml",
        "apiVersion: pharos.io/v1alpha1\nkind: Dashboard\nmetadata: { name: local }\nspec:\n  widgets:\n    - { widget: ent-http, x: 0, y: 0, w: 12, h: 4 }\n",
    );
    f.commit("entity widget on a dashboard");
    let engine = f.synced_engine();
    let err = engine.run_placement("p:local", &[0]).unwrap_err();
    assert!(
        matches!(&err, EngineError::EntityOnly(k) if k == "annotations.t/dots"),
        "{err:?}"
    );
}

#[test]
fn run_widget_for_entity_rejects_containers_and_static() {
    let f = fixture();
    http_widget(&f, "ent-http", "https://gitlab.com/p/{{ entity.name }}");
    widget(
        &f,
        "ent-box",
        "  widgets:\n    - { widget: ent-http, x: 0, y: 0, w: 6, h: 2 }",
    );
    widget(&f, "ent-static", "  view: { type: markdown, content: hi }");
    f.commit("entity widgets");
    let engine = f.synced_engine();
    let run = |w: &str, r: &str| engine.run_widget_for_entity(w, r).unwrap_err();
    assert!(matches!(run("ent-box", ODD), EngineError::NotALeaf(_)));
    assert!(matches!(
        run("ent-static", ODD),
        EngineError::NoDataSource(_)
    ));
    assert!(matches!(run("nope", ODD), EngineError::UnknownWidget(_)));
    assert!(matches!(run("ent-http", "nope"), EngineError::BadRef(_)));
    assert!(matches!(
        run("ent-http", "component:default/ghost"),
        EngineError::UnknownEntity(_)
    ));
}

#[test]
fn unapproved_entity_widget_needs_approval() {
    let f = fixture();
    http_widget(&f, "ent-new", "https://new.example/p/{{ entity.name }}");
    f.commit("entity widget");
    let mut engine = Engine::open(&f.data).unwrap();
    engine.add_source(&f.url(), "main").unwrap();
    engine.plan_sync().unwrap();
    engine.apply_sync(false).unwrap();
    let err = engine.run_widget_for_entity("ent-new", ODD).unwrap_err();
    assert!(matches!(err, EngineError::NeedsApproval(_)), "{err:?}");
}
