//! Snapshot tests: each fixture is a small platform repo with one class of mistakes.
//! Review changes with `INSTA_UPDATE=always cargo test` + `git diff`, or `cargo insta review`.

use pharos_manifest::lint;
use std::path::PathBuf;

fn path(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(rel)
}

fn render(rel: &str) -> String {
    let report = lint(&path(rel));
    let mut out: String = report
        .diagnostics
        .iter()
        .map(|d| format!("{d}\n"))
        .collect();
    out.push_str(&format!(
        "-- {} errors, {} warnings\n",
        report.errors(),
        report.warnings()
    ));
    out
}

macro_rules! fixture {
    ($($name:ident => $dir:literal),* $(,)?) => {$(
        #[test]
        fn $name() {
            insta::assert_snapshot!(render(concat!("tests/fixtures/", $dir)));
        }
    )*};
}

fixture! {
    missing_platform => "missing-platform",
    syntax_error => "syntax-error",
    wrong_kind => "wrong-kind",
    schema_errors => "schema-errors",
    paths => "paths",
    templates => "templates",
    command => "command",
    dashboard => "dashboard",
    duplicates => "duplicates",
    views => "views",
    catalog => "catalog",
    platform_spec => "platform-spec",
    containers => "containers",
    containers_both => "containers-both",
    containers_empty => "containers-empty",
    containers_unknown_child => "containers-unknown-child",
    containers_cycle => "containers-cycle",
    containers_self => "containers-self",
    containers_cycle3 => "containers-cycle3",
    rows => "rows",
    containers_nested => "containers-nested",
    backstage => "backstage",
    entity_templates => "entity-templates",
    entity_pages => "entity-pages",
}

#[test]
fn missing_repo() {
    let report = lint(&path("tests/fixtures/does-not-exist"));
    assert_eq!(report.errors(), 1);
    assert_eq!(report.diagnostics[0].code, "repo-not-found");
}

#[test]
fn example_repo_is_clean() {
    let report = lint(&path("../../examples/platform-repo"));
    assert!(report.diagnostics.is_empty(), "{:#?}", report.diagnostics);
    assert_eq!(
        (
            report.summary.widgets,
            report.summary.dashboards,
            report.summary.catalog_files
        ),
        (19, 3, 11)
    );
    assert_eq!(report.summary.entity_pages, 1);
    insta::assert_json_snapshot!(report.capabilities);
}

fn support_diags(support: &str) -> Vec<(&'static str, Option<String>)> {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("pharos.yaml"),
        format!(
            "apiVersion: pharos.io/v1alpha1\nkind: Platform\nmetadata: {{ name: t }}\nspec:\n  support: {support}\n"
        ),
    )
    .unwrap();
    lint(dir.path())
        .diagnostics
        .into_iter()
        .map(|d| (d.code, d.path))
        .collect()
}

#[test]
fn support_parses_each_type() {
    use pharos_manifest::{Platform, Support};
    let parse = |s: &str| {
        serde_yaml_ng::from_str::<Platform>(&format!(
            "apiVersion: pharos.io/v1alpha1\nkind: Platform\nmetadata: {{ name: t }}\nspec:\n  support: {s}\n"
        ))
    };
    let support = |s: &str| parse(s).unwrap().spec.support.unwrap();
    assert_eq!(
        support("{ type: github, repo: 'https://github.com/a/b' }"),
        Support::Github {
            repo: "https://github.com/a/b".into()
        }
    );
    assert_eq!(
        support("{ type: gitlab, repo: 'https://gitlab.com/a/b' }"),
        Support::Gitlab {
            repo: "https://gitlab.com/a/b".into()
        }
    );
    assert_eq!(
        support("{ type: email, address: a@b.dev }"),
        Support::Email {
            address: "a@b.dev".into()
        }
    );
    assert!(parse("{ type: jira, repo: x }").is_err());
    assert!(parse("{ type: email, address: a@b.dev, extra: 1 }").is_err());
}

#[test]
fn support_repo_must_be_plain_https() {
    for bad in [
        "http://github.com/a/b",
        "https://h/x?y",
        "https://h/x#y",
        "https://{{ user.x }}/r",
        "https://user:pw@h/r",
        "https://user@h/r",
        "https://h/a b",
    ] {
        let got = support_diags(&format!("{{ type: github, repo: '{bad}' }}"));
        assert_eq!(
            got,
            vec![("invalid-support-repo", Some("spec.support.repo".into()))],
            "{bad}"
        );
    }
    for ok in [
        "https://github.com/acme/platform",
        "https://github.com/acme/platform/",
    ] {
        assert!(support_diags(&format!("{{ type: gitlab, repo: '{ok}' }}")).is_empty());
    }
}

#[test]
fn support_address_must_be_plain() {
    for bad in ["team", "a@b@c", "a@b?cc=x", "a @b", "a@b#x", "a@b%0Ax"] {
        let got = support_diags(&format!("{{ type: email, address: '{bad}' }}"));
        assert_eq!(
            got,
            vec![(
                "invalid-support-address",
                Some("spec.support.address".into())
            )],
            "{bad}"
        );
    }
    assert!(support_diags("{ type: email, address: platform-team@acme.dev }").is_empty());
}

/// The codes `lint` reports at `spec.refresh` for a command widget refreshing every `refresh`.
fn refresh_codes(refresh: &str) -> Vec<&'static str> {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("pharos.yaml"),
        "apiVersion: pharos.io/v1alpha1\nkind: Platform\nmetadata: { name: t }\n",
    )
    .unwrap();
    std::fs::create_dir_all(dir.path().join("widgets/w")).unwrap();
    std::fs::write(
        dir.path().join("widgets/w/widget.yaml"),
        format!(
            "apiVersion: pharos.io/v1alpha1\nkind: Widget\nmetadata: {{ name: w }}\nspec:\n  source: {{ type: command, executable: date }}\n  refresh: {refresh}\n  view: {{ type: raw }}\n"
        ),
    )
    .unwrap();
    lint(dir.path())
        .diagnostics
        .into_iter()
        .filter(|d| d.path.as_deref() == Some("spec.refresh"))
        .map(|d| d.code)
        .collect()
}

#[test]
fn refresh_below_minimum_is_an_error() {
    assert_eq!(refresh_codes("10s"), vec!["refresh-too-short"]);
    assert_eq!(refresh_codes("14s"), vec!["refresh-too-short"]);
}

#[test]
fn refresh_at_minimum_is_fine() {
    assert!(refresh_codes("15s").is_empty());
    assert!(refresh_codes("1m").is_empty());
    assert_eq!(pharos_manifest::MIN_REFRESH.as_secs(), 15);
}

#[test]
fn malformed_refresh_reports_only_invalid_duration() {
    assert_eq!(refresh_codes("fast"), vec!["invalid-duration"]);
}

fn team_diags(team: &str) -> Vec<(&'static str, Option<String>, String)> {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("pharos.yaml"),
        format!(
            "apiVersion: pharos.io/v1alpha1\nkind: Platform\nmetadata: {{ name: t }}\nspec:\n  inputs:\n    team: {{ type: string }}\n  catalog: {{ team: '{team}' }}\n"
        ),
    )
    .unwrap();
    lint(dir.path())
        .diagnostics
        .into_iter()
        .map(|d| (d.code, d.path, d.message))
        .collect()
}

#[test]
fn catalog_team_pointing_at_a_declared_input_is_fine() {
    assert_eq!(team_diags("{{ user.team }}"), vec![]);
}

#[test]
fn catalog_team_must_name_a_declared_input() {
    assert_eq!(
        team_diags("{{ user.nope }}"),
        vec![(
            "invalid-catalog-team",
            Some("spec.catalog.team".into()),
            "`user.nope` is not declared in spec.inputs".into()
        )]
    );
}

#[test]
fn catalog_team_must_be_a_single_user_template() {
    for bad in ["payments-team", "{{ user.team }}-x"] {
        assert_eq!(
            team_diags(bad),
            vec![(
                "invalid-catalog-team",
                Some("spec.catalog.team".into()),
                "team must be a single `{{ user.<key> }}`".into()
            )],
            "{bad}"
        );
    }
}

#[test]
fn team_input_reads_the_key() {
    use pharos_manifest::{CatalogSettings, team_input};
    let with = |t: &str| CatalogSettings {
        team: Some(t.into()),
        ..CatalogSettings::default()
    };
    assert_eq!(team_input(&with("{{ user.team }}")), Some("team"));
    assert_eq!(team_input(&with(" {{user.team}} ")), Some("team"));
    assert_eq!(team_input(&with("x {{ user.team }}")), None);
    assert_eq!(team_input(&with("{{ entity.owner }}")), None);
    assert_eq!(team_input(&CatalogSettings::default()), None);
}
