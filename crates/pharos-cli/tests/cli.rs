use std::process::Command;

fn pharos(args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_pharos"))
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("pharos runs");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
    )
}

fn pharos_full(args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_pharos"))
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("pharos runs");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

const EXAMPLE: &str = "../../examples/platform-repo";

#[test]
fn catalog_show_takes_a_bare_name() {
    let (code, stdout, stderr) = pharos_full(&["catalog", "show", EXAMPLE, "payment-service"]);
    assert_eq!(code, 0, "{stderr}");
    assert!(
        stdout.starts_with("component:default/payment-service\n"),
        "{stdout}"
    );
}

#[test]
fn catalog_show_unknown_bare_name() {
    let (code, _, stderr) = pharos_full(&["catalog", "show", EXAMPLE, "nobody"]);
    assert_eq!(code, 1, "{stderr}");
    assert!(stderr.contains("no entity named `nobody`"), "{stderr}");
}

#[test]
fn catalog_show_ambiguous_bare_name() {
    let dir = tempfile::tempdir().unwrap();
    let write = |rel: &str, body: &str| {
        let p = dir.path().join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, body).unwrap();
    };
    write(
        "pharos.yaml",
        "apiVersion: pharos.io/v1alpha1\nkind: Platform\nmetadata: { name: t }\nspec: {}\n",
    );
    write(
        "catalog/p.yaml",
        "apiVersion: backstage.io/v1alpha1\nkind: System\nmetadata: { name: payments }\nspec: {}\n---\napiVersion: backstage.io/v1alpha1\nkind: Component\nmetadata: { name: payments }\nspec: {}\n",
    );
    let repo = dir.path().to_str().unwrap();
    let (code, _, stderr) = pharos_full(&["catalog", "show", repo, "payments"]);
    assert_eq!(code, 2, "{stderr}");
    assert!(
        stderr.contains("`payments` matches several entities: component:default/payments, system:default/payments"),
        "{stderr}"
    );
}

#[test]
fn lint_passes_on_example_repo() {
    let (code, stdout) = pharos(&["lint", "../../examples/platform-repo"]);
    assert_eq!(code, 0, "{stdout}");
    assert!(stdout.contains("0 errors, 0 warnings"), "{stdout}");
    assert!(
        stdout.contains("my-pipelines             host  https://gitlab.com"),
        "{stdout}"
    );
}

#[test]
fn lint_fails_on_broken_repo() {
    let (code, stdout) = pharos(&["lint", "../pharos-manifest/tests/fixtures/paths"]);
    assert_eq!(code, 1, "{stdout}");
    assert!(stdout.contains("[path-escape]"), "{stdout}");
    assert!(!stdout.contains("capabilities"), "{stdout}");
}

#[test]
fn lint_counts_entity_pages_only_when_present() {
    let (_, stdout) = pharos(&["lint", "../pharos-manifest/tests/fixtures/entity-pages"]);
    assert!(
        stdout.contains("7 widgets, 0 dashboards, 0 catalog files, 6 entity pages: 15 errors"),
        "{stdout}"
    );
    let (_, stdout) = pharos(&["lint", "--format", "json", "../../examples/platform-repo"]);
    let report: serde_json::Value = serde_json::from_str(&stdout).expect("valid json");
    assert_eq!(report["summary"]["entity_pages"], 1);
    let (_, stdout) = pharos(&["lint", "../../examples/platform-repo"]);
    assert!(
        stdout.contains(
            "19 widgets, 3 dashboards, 11 catalog files, 1 entity page: 0 errors, 0 warnings"
        ),
        "{stdout}"
    );
}

#[test]
fn lint_json_output() {
    let (code, stdout) = pharos(&[
        "lint",
        "--format",
        "json",
        "../pharos-manifest/tests/fixtures/dashboard",
    ]);
    assert_eq!(code, 1);
    let report: serde_json::Value = serde_json::from_str(&stdout).expect("valid json");
    assert_eq!(report["diagnostics"][0]["code"], "overlap");
    assert_eq!(report["diagnostics"][0]["path"], "spec.widgets[1]");
}
