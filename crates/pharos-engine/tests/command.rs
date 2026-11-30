//! Command sources against the example repo: templated args, the Settings search path, and
//! the errors a widget shows (exit code + stderr, executable not found).

mod common;

use common::Fixture;
use pharos_engine::{CommandError, DEFAULT_SEARCH_PATH, Engine, EngineError};
use serde_json::json;

/// The example repo plus a `local` dashboard whose widgets run `echo` and `sh`.
fn engine() -> Engine {
    let f = Fixture::new();
    f.write(
        "widgets/echo/widget.yaml",
        r#"apiVersion: pharos.io/v1alpha1
kind: Widget
metadata: { name: echo, version: 0.1.0 }
spec:
  inputs:
    word: { type: string, default: hello }
  source:
    type: command
    executable: echo
    args: ["{{ inputs.word }}", "{{ user.team }}"]
  view: { type: raw }
"#,
    );
    f.write(
        "widgets/fails/widget.yaml",
        r#"apiVersion: pharos.io/v1alpha1
kind: Widget
metadata: { name: fails, version: 0.1.0 }
spec:
  source:
    type: command
    executable: sh
    args: [-c, "echo 'no context' >&2; exit 2"]
  view: { type: raw }
"#,
    );
    f.write(
        "dashboards/local.yaml",
        r#"apiVersion: pharos.io/v1alpha1
kind: Dashboard
metadata: { name: local }
spec:
  widgets:
    - { widget: echo, x: 0, y: 0, w: 6, h: 2, inputs: { word: "hi-{{ user.team }}" } }
    - { widget: echo, x: 6, y: 0, w: 6, h: 2 }
    - { widget: fails, x: 0, y: 2, w: 6, h: 2 }
"#,
    );
    f.commit("command widgets");
    let mut engine = f.synced_engine();
    engine.set_input("team", Some("payments-team")).unwrap();
    std::mem::forget(f);
    engine
}

#[test]
fn runs_with_args_rendered_per_placement() {
    let engine = engine();

    let data = engine.run_placement("p:local", &[0]).unwrap();
    assert_eq!(
        data.rows,
        vec![json!({ "value": "hi-payments-team payments-team" })]
    );

    let data = engine.run_placement("p:local", &[1]).unwrap();
    assert_eq!(data.rows, vec![json!({ "value": "hello payments-team" })]);
}

#[test]
fn reports_exit_code_and_stderr() {
    let engine = engine();

    let err = engine.run_placement("p:local", &[2]).unwrap_err();
    assert_eq!(
        err.to_string(),
        "`sh` exited with code 2: no context",
        "{err:?}"
    );
}

#[test]
fn looks_up_executables_in_the_search_path() {
    let mut engine = engine();
    let empty = tempfile::tempdir().unwrap();
    let dir = empty.path().to_string_lossy().into_owned();
    engine.set_search_path(std::slice::from_ref(&dir)).unwrap();

    let err = engine.run_placement("p:local", &[1]).unwrap_err();
    assert!(
        matches!(&err, EngineError::Command(CommandError::NotFound { executable, searched })
            if executable == "echo" && searched == std::slice::from_ref(&dir)),
        "{err:?}"
    );
}

#[test]
fn search_path_defaults_validates_and_resets() {
    let mut engine = engine();
    let default: Vec<String> = DEFAULT_SEARCH_PATH.iter().map(|d| d.to_string()).collect();
    assert_eq!(engine.search_path().unwrap(), default);

    engine
        .set_search_path(&[" /opt/tools/bin ".into(), String::new(), "~/bin".into()])
        .unwrap();
    assert_eq!(engine.search_path().unwrap(), ["/opt/tools/bin", "~/bin"]);

    assert!(matches!(
        engine.set_search_path(&["bin".into()]),
        Err(EngineError::InvalidValue { key, .. }) if key == "bin"
    ));
    assert_eq!(engine.search_path().unwrap(), ["/opt/tools/bin", "~/bin"]);

    engine.set_search_path(&[]).unwrap();
    assert_eq!(engine.search_path().unwrap(), default);
}

/// Widgets whose args reference optional values (D-045), on a `optional` dashboard.
fn optional_engine() -> Engine {
    let (f, engine) = optional_fixture();
    std::mem::forget(f);
    engine
}

fn optional_fixture() -> (Fixture, Engine) {
    let f = Fixture::new();
    f.write(
        "pharos.yaml",
        r#"apiVersion: pharos.io/v1alpha1
kind: Platform
metadata: { name: acme-platform }
spec:
  inputs:
    team: { type: enum, from: catalog/teams/, field: metadata.name, required: true }
    aws_profile: { type: string, required: false, label: AWS profile }
    kube_context: { type: string, label: Kube context }
    cluster: { type: enum, values: [blue, green], required: false }
  secrets:
    - name: GITLAB_TOKEN
"#,
    );
    f.write(
        "widgets/profile/widget.yaml",
        r#"apiVersion: pharos.io/v1alpha1
kind: Widget
metadata: { name: profile, version: 0.1.0 }
spec:
  inputs:
    region: { type: string, required: false }
  source:
    type: command
    executable: echo
    args: [a, "--profile={{ user.aws_profile }}", "--region={{ inputs.region }}", b]
  view: { type: raw }
"#,
    );
    f.write(
        "widgets/literal/widget.yaml",
        r#"apiVersion: pharos.io/v1alpha1
kind: Widget
metadata: { name: literal, version: 0.1.0 }
spec:
  source:
    type: command
    executable: printf
    args: ["[%s]", a, "", b]
  view: { type: raw }
"#,
    );
    f.write(
        "widgets/needs-zone/widget.yaml",
        r#"apiVersion: pharos.io/v1alpha1
kind: Widget
metadata: { name: needs-zone, version: 0.1.0 }
spec:
  source:
    type: command
    executable: echo
    args: ["--team={{ user.team }}"]
  view: { type: raw }
"#,
    );
    f.write(
        "widgets/context/widget.yaml",
        r#"apiVersion: pharos.io/v1alpha1
kind: Widget
metadata: { name: context, version: 0.1.0 }
spec:
  source:
    type: command
    executable: echo
    args: ["--context={{ user.kube_context }}", "--cluster={{ user.cluster }}"]
  view: { type: raw }
"#,
    );
    f.write(
        "dashboards/optional.yaml",
        r#"apiVersion: pharos.io/v1alpha1
kind: Dashboard
metadata: { name: optional }
spec:
  widgets:
    - { widget: profile, x: 0, y: 0, w: 6, h: 2 }
    - { widget: literal, x: 6, y: 0, w: 6, h: 2 }
    - { widget: profile, x: 0, y: 2, w: 6, h: 2, inputs: { region: eu-west-1 } }
    - { widget: needs-zone, x: 6, y: 2, w: 6, h: 2 }
    - { widget: context, x: 0, y: 4, w: 6, h: 2 }
"#,
    );
    f.commit("optional args");
    let mut engine = f.synced_engine();
    engine.set_input("team", Some("payments-team")).unwrap();
    (f, engine)
}

fn printed(engine: &Engine, index: usize) -> serde_json::Value {
    engine.run_placement("p:optional", &[index]).unwrap().rows[0]["value"].clone()
}

#[test]
fn optional_user_arg_is_dropped() {
    assert_eq!(printed(&optional_engine(), 0), json!("a b"));
}

#[test]
fn optional_user_arg_is_passed_when_set() {
    let mut engine = optional_engine();
    engine.set_input("aws_profile", Some("dev")).unwrap();
    assert_eq!(printed(&engine, 0), json!("a --profile=dev b"));
}

#[test]
fn empty_optional_arg_is_dropped() {
    let mut engine = optional_engine();
    engine.set_input("aws_profile", Some("")).unwrap();
    assert_eq!(printed(&engine, 0), json!("a b"));
}

#[test]
fn optional_widget_input_arg_is_dropped_unless_placed() {
    let engine = optional_engine();
    assert_eq!(printed(&engine, 0), json!("a b"));
    assert_eq!(printed(&engine, 2), json!("a --region=eu-west-1 b"));
}

#[test]
fn literal_empty_arg_is_kept() {
    assert_eq!(printed(&optional_engine(), 1), json!("[a][][b]"));
}

#[test]
fn missing_required_arg_still_errors() {
    let mut engine = optional_engine();
    assert_eq!(printed(&engine, 3), json!("--team=payments-team"));
    engine.set_input("team", None).unwrap();
    let err = engine.run_placement("p:optional", &[3]).unwrap_err();
    assert!(
        matches!(
            &err,
            EngineError::NeedsSetup { .. } | EngineError::MissingValue(_)
        ),
        "{err:?}"
    );
}

#[test]
fn input_without_required_still_needs_setup() {
    // Leaving `required` out is not an opt-in to D-045: the arg must not silently vanish.
    let mut engine = optional_engine();
    let err = engine.run_placement("p:optional", &[4]).unwrap_err();
    assert!(matches!(&err, EngineError::NeedsSetup(_)), "{err:?}");
    engine.set_input("kube_context", Some("prod")).unwrap();
    assert_eq!(printed(&engine, 4), json!("--context=prod"));
}

#[test]
fn stale_optional_value_needs_setup_not_a_dropped_arg() {
    let (f, mut engine) = optional_fixture();
    engine.set_input("kube_context", Some("prod")).unwrap();
    engine.set_input("cluster", Some("blue")).unwrap();
    assert_eq!(printed(&engine, 4), json!("--context=prod --cluster=blue"));

    let platform = std::fs::read_to_string(f.origin.join("pharos.yaml")).unwrap();
    f.write(
        "pharos.yaml",
        &platform.replace("values: [blue, green]", "values: [green]"),
    );
    f.resync(&mut engine, "blue is gone");
    let err = engine.run_placement("p:optional", &[4]).unwrap_err();
    assert!(matches!(&err, EngineError::NeedsSetup(_)), "{err:?}");
}
