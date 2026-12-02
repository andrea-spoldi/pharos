//! Reading Backstage catalog descriptors from a platform repo (T-033a).

use pharos_manifest::catalog::{EntityKind, EntityRef};
use pharos_manifest::{Diagnostic, load};
use std::fs;
use std::path::Path;

const PLATFORM: &str =
    "apiVersion: pharos.io/v1alpha1\nkind: Platform\nmetadata: { name: t }\nspec: {}\n";

fn repo(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("pharos.yaml"), PLATFORM).unwrap();
    for (rel, body) in files {
        let path = dir.path().join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, body).unwrap();
    }
    dir
}

fn loaded(dir: &Path) -> (pharos_manifest::catalog::Catalog, Vec<Diagnostic>) {
    let (repo, diags) = load(dir);
    (repo.expect("repo loads").catalog, diags)
}

fn codes(diags: &[Diagnostic]) -> Vec<(&'static str, String)> {
    diags.iter().map(|d| (d.code, d.file.clone())).collect()
}

fn r(s: &str) -> EntityRef {
    s.parse().unwrap()
}

const COMPONENT: &str = r#"apiVersion: backstage.io/v1alpha1
kind: Component
metadata:
  name: payment-service
  title: Payment Service
  description: Handles card and SEPA payments
  tags: [java, payments]
  annotations:
    slack.com/channel: payments
    backstage.io/kubernetes-id: payment-service
  links:
    - url: https://gitlab.com/acme/payment-service
      title: Repository
    - url: https://runbooks.acme.dev/payment-service
spec:
  type: service
  lifecycle: production
  owner: payments-team
  system: payments
  dependsOn: [resource:postgres-payments]
  providesApis: [payments-api]
"#;

#[test]
fn reads_backstage_documents() {
    let dir = repo(&[("catalog/payment-service.yaml", COMPONENT)]);
    let (catalog, diags) = loaded(dir.path());
    assert!(diags.is_empty(), "{diags:#?}");
    assert_eq!(catalog.entities.len(), 1);
    let e = &catalog.entities[0];
    assert_eq!(
        e.entity_ref.to_string(),
        "component:default/payment-service"
    );
    assert_eq!(e.file, "catalog/payment-service.yaml");
    assert_eq!(e.title.as_deref(), Some("Payment Service"));
    assert_eq!(
        e.description.as_deref(),
        Some("Handles card and SEPA payments")
    );
    assert_eq!(e.spec_type.as_deref(), Some("service"));
    assert_eq!(e.lifecycle.as_deref(), Some("production"));
    assert_eq!(e.tags, ["java", "payments"]);
    assert_eq!(e.annotations["slack.com/channel"], "payments");
    assert_eq!(e.links.len(), 2);
    assert_eq!(e.links[0].title.as_deref(), Some("Repository"));
    assert_eq!(e.links[1].title, None);
    assert_eq!(e.owner(), Some(r("group:default/payments-team")));
    assert_eq!(e.system(), Some(r("system:default/payments")));
    assert_eq!(e.document["spec"]["type"], "service");
    assert_eq!(
        catalog
            .get(&r("component:payment-service"))
            .map(|e| e.file.as_str()),
        Some("catalog/payment-service.yaml")
    );
}

#[test]
fn multi_document_file() {
    let body = "apiVersion: backstage.io/v1alpha1\nkind: Group\nmetadata: { name: payments-team }\nspec: { type: team, children: [] }\n---\napiVersion: backstage.io/v1beta1\nkind: User\nmetadata: { name: jane }\nspec: { memberOf: [payments-team] }\n---\napiVersion: backstage.io/v1alpha1\nkind: System\nmetadata: { name: payments, namespace: Ops }\nspec: { owner: payments-team }\n---\n";
    let dir = repo(&[("catalog/org.yaml", body)]);
    let (catalog, diags) = loaded(dir.path());
    assert!(diags.is_empty(), "{diags:#?}");
    let refs: Vec<_> = catalog
        .entities
        .iter()
        .map(|e| (e.entity_ref.to_string(), e.file.clone()))
        .collect();
    assert_eq!(
        refs,
        [
            (
                "system:ops/payments".to_string(),
                "catalog/org.yaml".to_string()
            ),
            (
                "group:default/payments-team".into(),
                "catalog/org.yaml".into()
            ),
            ("user:default/jane".into(), "catalog/org.yaml".into()),
        ]
    );
}

#[test]
fn mixed_documents_in_one_file() {
    let body = format!(
        "{COMPONENT}---\napiVersion: catalog.acme.dev/v1\nkind: Service\nmetadata: {{ name: legacy }}\nspec: {{ owner: x }}\n"
    );
    let dir = repo(&[("catalog/mixed.yaml", &body)]);
    let (catalog, diags) = loaded(dir.path());
    assert!(diags.is_empty(), "{diags:#?}");
    assert_eq!(catalog.entities.len(), 1);
}

#[test]
fn other_api_versions_are_skipped_but_the_envelope_is_still_checked() {
    let dir = repo(&[
        (
            "catalog/data.yaml",
            "apiVersion: catalog.acme.dev/v1\nkind: Service\nmetadata: { name: a }\n",
        ),
        (
            "catalog/bad.yaml",
            "apiVersion: catalog.acme.dev/v1\nkind: Service\nmetadata: {}\n",
        ),
    ]);
    let (catalog, diags) = loaded(dir.path());
    assert!(catalog.entities.is_empty());
    assert_eq!(
        codes(&diags),
        [("catalog-shape", "catalog/bad.yaml".to_string())]
    );
}

#[test]
fn custom_catalog_path() {
    let dir = repo(&[
        (
            "pharos.yaml",
            "apiVersion: pharos.io/v1alpha1\nkind: Platform\nmetadata: { name: t }\nspec:\n  catalog:\n    path: services/\n",
        ),
        ("services/payment-service.yaml", COMPONENT),
        (
            "catalog/ignored.yaml",
            &COMPONENT.replace("payment-service", "ignored"),
        ),
    ]);
    let (catalog, diags) = loaded(dir.path());
    assert!(diags.is_empty(), "{diags:#?}");
    let names: Vec<_> = catalog
        .entities
        .iter()
        .map(|e| e.entity_ref.name.as_str())
        .collect();
    assert_eq!(names, ["payment-service"]);
}

#[test]
fn location_and_template_warn() {
    let body = "apiVersion: backstage.io/v1alpha1\nkind: Location\nmetadata: { name: all }\nspec: { targets: [] }\n---\napiVersion: scaffolder.backstage.io/v1beta3\nkind: Template\nmetadata: { name: t }\n---\napiVersion: backstage.io/v1alpha1\nkind: Template\nmetadata: { name: t2 }\n";
    let dir = repo(&[("catalog/locations.yaml", body)]);
    let (catalog, diags) = loaded(dir.path());
    assert!(catalog.entities.is_empty());
    let found: Vec<_> = diags
        .iter()
        .map(|d| (d.code, d.severity, d.path.clone()))
        .collect();
    assert_eq!(
        found,
        [
            (
                "catalog-unsupported-kind",
                pharos_manifest::Severity::Warning,
                Some("[0].kind".to_string())
            ),
            (
                "catalog-unsupported-kind",
                pharos_manifest::Severity::Warning,
                Some("[2].kind".to_string())
            ),
        ]
    );
}

#[test]
fn oversize_file_is_an_error_and_skipped() {
    let big = format!("{COMPONENT}# {}\n", "x".repeat(1024 * 1024));
    let dir = repo(&[("catalog/big.yaml", &big)]);
    let (catalog, diags) = loaded(dir.path());
    assert!(catalog.entities.is_empty());
    assert_eq!(
        codes(&diags),
        [("catalog-too-large", "catalog/big.yaml".to_string())]
    );
}

#[test]
fn oversize_data_file_is_left_to_widgets() {
    let mut big = String::from(
        "apiVersion: catalog.acme.dev/v1\nkind: ServiceList\nmetadata: { name: all }\nspec:\n  services:\n",
    );
    while big.len() <= 1024 * 1024 {
        big.push_str("    - { name: some-service, owner: some-team, tier: 2 }\n");
    }
    let dir = repo(&[("catalog/services/all.yaml", &big)]);
    let (catalog, diags) = loaded(dir.path());
    assert!(catalog.entities.is_empty());
    assert!(diags.is_empty(), "{diags:#?}");
}

#[test]
fn symlink_out_of_repo_is_an_error() {
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("secret.yaml"), COMPONENT).unwrap();
    let dir = repo(&[]);
    fs::create_dir_all(dir.path().join("catalog")).unwrap();
    std::os::unix::fs::symlink(
        outside.path().join("secret.yaml"),
        dir.path().join("catalog/link.yaml"),
    )
    .unwrap();
    let (catalog, diags) = loaded(dir.path());
    assert!(
        catalog.entities.is_empty(),
        "contents of a file outside the repo were read"
    );
    assert_eq!(
        codes(&diags),
        [("catalog-symlink-escape", "catalog/link.yaml".to_string())]
    );
}

#[test]
fn symlink_inside_repo_is_read() {
    let dir = repo(&[("shared/payment-service.yaml", COMPONENT)]);
    fs::create_dir_all(dir.path().join("catalog")).unwrap();
    std::os::unix::fs::symlink(
        dir.path().join("shared/payment-service.yaml"),
        dir.path().join("catalog/link.yaml"),
    )
    .unwrap();
    let (catalog, diags) = loaded(dir.path());
    assert!(diags.is_empty(), "{diags:#?}");
    assert_eq!(catalog.entities.len(), 1);
}

#[test]
fn kinds_are_indexed() {
    let docs: Vec<String> = [
        "Component",
        "API",
        "System",
        "Domain",
        "Group",
        "User",
        "Resource",
    ]
    .iter()
    .map(|k| {
        format!(
            "apiVersion: backstage.io/v1alpha1\nkind: {k}\nmetadata: {{ name: x }}\nspec: {{}}\n"
        )
    })
    .collect();
    let dir = repo(&[("catalog/all.yaml", &docs.join("---\n"))]);
    let (catalog, _) = loaded(dir.path());
    let kinds: Vec<_> = catalog.entities.iter().map(|e| e.entity_ref.kind).collect();
    assert_eq!(kinds, EntityKind::ALL);
}

#[test]
fn invalid_names_are_reported_not_indexed() {
    let body = "apiVersion: backstage.io/v1alpha1\nkind: Component\nmetadata: { name: '..' }\nspec: {}\n---\napiVersion: backstage.io/v1alpha1\nkind: Component\nmetadata: { name: ok, namespace: a..b }\nspec: {}\n";
    let dir = repo(&[("catalog/bad.yaml", body)]);
    let (catalog, diags) = loaded(dir.path());
    let found: Vec<_> = diags
        .iter()
        .map(|d| (d.code, d.path.clone().unwrap_or_default()))
        .collect();
    assert_eq!(
        found,
        [
            ("catalog-invalid-name", "[0].metadata.name".to_string()),
            ("catalog-invalid-name", "[1].metadata.namespace".to_string()),
        ]
    );
    assert!(
        diags[0].message.contains("`..` is not a valid name"),
        "{}",
        diags[0].message
    );
    assert!(
        diags[1].message.contains("`a..b` is not a valid namespace"),
        "{}",
        diags[1].message
    );
    assert!(catalog.entities.is_empty());
}

#[test]
fn named_finds_every_kind_case_insensitively() {
    let body = "apiVersion: backstage.io/v1alpha1\nkind: System\nmetadata: { name: payments }\nspec: {}\n---\napiVersion: backstage.io/v1alpha1\nkind: Component\nmetadata: { name: Payments, namespace: ops }\nspec: {}\n";
    let dir = repo(&[("catalog/p.yaml", body), ("catalog/p2.yaml", body)]);
    let (catalog, _) = loaded(dir.path());
    let refs = |name: &str| -> Vec<String> {
        catalog
            .named(name)
            .iter()
            .map(|e| e.entity_ref.to_string())
            .collect()
    };
    let want = ["component:ops/payments", "system:default/payments"];
    assert_eq!(refs("payments"), want, "duplicates count once");
    assert_eq!(refs("PAYMENTS"), want);
    assert!(refs("nobody").is_empty());
}

#[test]
fn example_catalog_is_clean() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/platform-repo");
    let (catalog, diags) = loaded(&dir);
    let catalog_diags: Vec<_> = diags
        .iter()
        .filter(|d| d.code.starts_with("catalog-"))
        .collect();
    assert!(catalog_diags.is_empty(), "{catalog_diags:#?}");
    let mut kinds = std::collections::BTreeMap::new();
    for e in &catalog.entities {
        let kind = e
            .entity_ref
            .to_string()
            .split(':')
            .next()
            .unwrap()
            .to_string();
        *kinds.entry(kind).or_insert(0) += 1;
    }
    assert_eq!(
        kinds.into_iter().collect::<Vec<_>>(),
        [
            ("api".to_string(), 2),
            ("component".to_string(), 3),
            ("group".to_string(), 2),
            ("resource".to_string(), 1),
            ("system".to_string(), 2),
            ("user".to_string(), 4),
        ]
    );
    let pay = catalog
        .get(&r("component:payment-service"))
        .expect("payment-service");
    for key in [
        "slack.com/channel",
        "pharos.io/oncall",
        "gitlab.com/project-id",
        "backstage.io/kubernetes-id",
        "pagerduty.com/service-id",
    ] {
        assert!(pay.annotations.contains_key(key), "{key}");
    }
    assert_eq!(pay.links.len(), 2);
}
