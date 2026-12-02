//! `pharos catalog ls` and `pharos catalog show` against the backstage lint fixture.

use std::process::{Command, Output};

const FIXTURE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../pharos-manifest/tests/fixtures/backstage"
);

fn pharos(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_pharos"))
        .args(args)
        .output()
        .unwrap()
}

fn stdout(o: &Output) -> String {
    String::from_utf8(o.stdout.clone()).unwrap()
}

#[test]
fn ls_lists_all() {
    let out = pharos(&["catalog", "ls", FIXTURE]);
    assert!(out.status.success(), "{out:?}");
    insta::assert_snapshot!(stdout(&out));
}

#[test]
fn ls_filters_by_kind_and_owner() {
    let out = pharos(&[
        "catalog",
        "ls",
        FIXTURE,
        "--kind",
        "component",
        "--owner",
        "payments-team",
    ]);
    assert!(out.status.success(), "{out:?}");
    let text = stdout(&out);
    assert!(text.contains("component:default/payment-service"), "{text}");
    assert!(!text.contains("orphan"), "{text}");
    assert!(!text.contains("no-owner"), "{text}");
    assert!(text.ends_with("1 entity\n"), "{text}");
}

#[test]
fn ls_json() {
    let out = pharos(&[
        "catalog", "ls", FIXTURE, "--kind", "group", "--format", "json",
    ]);
    assert!(out.status.success(), "{out:?}");
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let refs: Vec<_> = v
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["ref"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(refs, ["group:default/payments-team"]);
    assert_eq!(v[0]["file"], "catalog/org.yaml");
}

#[test]
fn ls_lists_a_duplicate_ref_once() {
    let out = pharos(&["catalog", "ls", FIXTURE, "--kind", "component"]);
    let text = stdout(&out);
    assert_eq!(
        text.matches("component:default/payment-service").count(),
        1,
        "{text}"
    );
}

#[test]
fn show_prints_both_directions() {
    let out = pharos(&["catalog", "show", FIXTURE, "component:payment-service"]);
    assert!(out.status.success(), "{out:?}");
    insta::assert_snapshot!("show_component", stdout(&out));
    let group = stdout(&pharos(&[
        "catalog",
        "show",
        FIXTURE,
        "group:payments-team",
    ]));
    assert!(
        group.contains("ownerOf") && group.contains("component:default/payment-service"),
        "{group}"
    );
    assert!(
        group.contains("hasMember") && group.contains("user:default/jane"),
        "{group}"
    );
}

#[test]
fn show_json() {
    let out = pharos(&[
        "catalog",
        "show",
        FIXTURE,
        "component:payment-service",
        "--format",
        "json",
    ]);
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["file"], "catalog/components.yaml");
    assert_eq!(v["entity"]["metadata"]["name"], "payment-service");
    let ghost = v["relations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["target"] == "component:default/ghost")
        .unwrap();
    assert_eq!(ghost["type"], "dependsOn");
    assert_eq!(ghost["resolved"], false);
}

#[test]
fn show_unknown_ref_exits_1() {
    let out = pharos(&["catalog", "show", FIXTURE, "component:nope"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("no entity component:default/nope"));
}

#[test]
fn show_bad_ref_exits_2() {
    let out = pharos(&["catalog", "show", FIXTURE, "component:.."]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("is not a reference"));
}

#[test]
fn missing_repo_exits_1() {
    let out = pharos(&["catalog", "ls", "/definitely/not/here"]);
    assert_eq!(out.status.code(), Some(1));
}
