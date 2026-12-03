use clap::{Parser, Subcommand, ValueEnum};
use pharos_manifest::LintReport;
use pharos_manifest::catalog::{Catalog, Entity, EntityKind, EntityRef, parse_ref};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Parser)]
#[command(name = "pharos", version, about = "Tooling for Pharos platform repos")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Validate a platform repo. Exits 1 if there are errors.
    Lint {
        /// Platform repo root (the directory containing pharos.yaml).
        #[arg(default_value = ".")]
        path: PathBuf,
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Browse the repo's software catalog (Backstage descriptors).
    Catalog {
        #[command(subcommand)]
        command: CatalogCommand,
    },
}

#[derive(Subcommand)]
enum CatalogCommand {
    /// List entities, sorted by reference.
    Ls {
        /// Platform repo root.
        #[arg(default_value = ".")]
        path: PathBuf,
        /// Only this kind (component, api, system, domain, group, user, resource).
        #[arg(long)]
        kind: Option<String>,
        /// Only entities owned by this group (or `user:name`).
        #[arg(long)]
        owner: Option<String>,
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Show one entity and its relations in both directions.
    Show {
        /// Platform repo root.
        path: PathBuf,
        /// `kind:namespace/name` or `kind:name`.
        reference: String,
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum Format {
    Text,
    Json,
}

fn main() -> ExitCode {
    match Cli::parse().command {
        Command::Lint { path, format } => lint(&path, format),
        Command::Catalog {
            command:
                CatalogCommand::Ls {
                    path,
                    kind,
                    owner,
                    format,
                },
        } => catalog_ls(&path, kind.as_deref(), owner.as_deref(), format),
        Command::Catalog {
            command:
                CatalogCommand::Show {
                    path,
                    reference,
                    format,
                },
        } => catalog_show(&path, &reference, format),
    }
}

fn lint(path: &Path, format: Format) -> ExitCode {
    let report = pharos_manifest::lint(path);
    match format {
        Format::Text => print!("{}", render_text(&report)),
        Format::Json => println!(
            "{}",
            serde_json::to_string_pretty(&report).expect("report serialises")
        ),
    }
    if report.errors() > 0 {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn render_text(report: &LintReport) -> String {
    let mut out = String::new();
    for d in &report.diagnostics {
        out.push_str(&format!("{d}\n"));
    }
    let s = &report.summary;
    // Entity pages are named only when there are some, so older repos read as before.
    let pages = if s.entity_pages > 0 {
        format!(", {}", plural(s.entity_pages, "entity page"))
    } else {
        String::new()
    };
    out.push_str(&format!(
        "{}, {}, {}{pages}: {}, {}\n",
        plural(s.widgets, "widget"),
        plural(s.dashboards, "dashboard"),
        plural(s.catalog_files, "catalog file"),
        plural(report.errors(), "error"),
        plural(report.warnings(), "warning"),
    ));
    if report.errors() == 0 {
        out.push_str(&format!("\ncapabilities ({}):\n", report.capability_hash));
        for (widget, caps) in &report.capabilities.widgets {
            let lines = caps
                .hosts
                .iter()
                .map(|h| ("host", h))
                .chain(caps.executables.iter().map(|e| ("exec", e)))
                .chain(caps.paths.iter().map(|p| ("path", p)));
            for (kind, value) in lines {
                out.push_str(&format!("  {widget:<24} {kind:<5} {value}\n"));
            }
        }
    }
    out
}

fn plural(n: usize, noun: &str) -> String {
    if n == 1 {
        format!("1 {noun}")
    } else {
        format!("{n} {noun}s")
    }
}

/// The repo's catalog, or the load diagnostics on stderr and exit 1.
fn load_catalog(path: &Path) -> Result<Catalog, ExitCode> {
    match pharos_manifest::load(path) {
        (Some(repo), _) => Ok(repo.catalog),
        (None, diags) => {
            for d in diags {
                eprintln!("{d}");
            }
            Err(ExitCode::FAILURE)
        }
    }
}

/// Exit code for a bad argument (a kind or reference that does not parse).
fn usage_error(message: impl std::fmt::Display) -> ExitCode {
    eprintln!("error: {message}");
    ExitCode::from(2)
}

fn catalog_ls(path: &Path, kind: Option<&str>, owner: Option<&str>, format: Format) -> ExitCode {
    let kind = match kind.map(str::parse::<EntityKind>).transpose() {
        Ok(k) => k,
        Err(e) => return usage_error(e),
    };
    let owner = match owner
        .map(|o| parse_ref(o, Some(EntityKind::Group), "default"))
        .transpose()
    {
        Ok(o) => o,
        Err(e) => return usage_error(e),
    };
    let catalog = match load_catalog(path) {
        Ok(c) => c,
        Err(code) => return code,
    };
    let mut entities: Vec<&Entity> = catalog
        .entities
        .iter()
        .filter(|e| kind.is_none_or(|k| e.entity_ref.kind == k))
        .filter(|e| owner.is_none() || e.owner() == owner)
        .collect();
    // A reference defined twice (a lint error) is listed once.
    entities.dedup_by(|a, b| a.entity_ref == b.entity_ref);
    match format {
        Format::Json => {
            let rows: Vec<_> = entities
                .iter()
                .map(|e| {
                    serde_json::json!({
                        "ref": e.entity_ref,
                        "kind": e.entity_ref.kind.as_str(),
                        "title": e.title,
                        "type": e.spec_type,
                        "lifecycle": e.lifecycle,
                        "owner": e.owner(),
                        "file": e.file,
                    })
                })
                .collect();
            println!(
                "{}",
                serde_json::to_string_pretty(&rows).expect("rows serialise")
            );
        }
        Format::Text => {
            let cells: Vec<[String; 4]> = entities
                .iter()
                .map(|e| {
                    [
                        e.entity_ref.to_string(),
                        e.spec_type.clone().unwrap_or_else(|| "-".into()),
                        e.lifecycle.clone().unwrap_or_else(|| "-".into()),
                        e.owner().map_or_else(|| "-".into(), |o| o.to_string()),
                    ]
                })
                .collect();
            let width = |i: usize| cells.iter().map(|c| c[i].len()).max().unwrap_or(0);
            let (w0, w1, w2) = (width(0), width(1), width(2));
            for [r, t, l, o] in &cells {
                println!("{r:<w0$}  {t:<w1$}  {l:<w2$}  {o}");
            }
            println!(
                "{}",
                plural(cells.len(), "entity").replace("entitys", "entities")
            );
        }
    }
    ExitCode::SUCCESS
}

fn catalog_show(path: &Path, reference: &str, format: Format) -> ExitCode {
    let wanted: Option<EntityRef> = if reference.contains(':') {
        match reference.parse() {
            Ok(r) => Some(r),
            Err(e) => return usage_error(format!("`{reference}`: {e}")),
        }
    } else {
        None
    };
    let catalog = match load_catalog(path) {
        Ok(c) => c,
        Err(code) => return code,
    };
    let entity = match &wanted {
        Some(wanted) => catalog.get(wanted),
        None => match catalog.named(reference.trim()).as_slice() {
            [] => {
                eprintln!("error: no entity named `{reference}`");
                return ExitCode::FAILURE;
            }
            [one] => Some(*one),
            several => {
                let refs: Vec<String> = several.iter().map(|e| e.entity_ref.to_string()).collect();
                return usage_error(format!(
                    "`{reference}` matches several entities: {}; use kind:namespace/name",
                    refs.join(", ")
                ));
            }
        },
    };
    let Some(entity) = entity else {
        eprintln!(
            "error: no entity {}",
            wanted.expect("bare names return above")
        );
        return ExitCode::FAILURE;
    };
    let wanted = entity.entity_ref.clone();
    let relations: Vec<_> = catalog
        .relations_of(&wanted)
        .into_iter()
        .map(|r| (r, catalog.get(&r.target).is_some()))
        .collect();
    let kind_name = |r: &pharos_manifest::catalog::Relation| {
        serde_json::to_value(r.kind)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default()
    };
    match format {
        Format::Json => {
            let rels: Vec<_> = relations
                .iter()
                .map(|(r, resolved)| serde_json::json!({ "type": r.kind, "target": r.target, "resolved": resolved }))
                .collect();
            let out = serde_json::json!({ "entity": entity.document, "file": entity.file, "relations": rels });
            println!(
                "{}",
                serde_json::to_string_pretty(&out).expect("entity serialises")
            );
        }
        Format::Text => {
            println!("{}", entity.entity_ref);
            let field = |label: &str, value: Option<String>| {
                if let Some(v) = value {
                    println!("  {label:<10} {v}");
                }
            };
            field("title", entity.title.clone());
            field("file", Some(entity.file.clone()));
            field("type", entity.spec_type.clone());
            field("lifecycle", entity.lifecycle.clone());
            field("owner", entity.owner().map(|o| o.to_string()));
            field("system", entity.system().map(|s| s.to_string()));
            field(
                "tags",
                (!entity.tags.is_empty()).then(|| entity.tags.join(", ")),
            );
            for link in &entity.links {
                let shown = match &link.title {
                    Some(t) => format!("{t} <{}>", link.url),
                    None => link.url.clone(),
                };
                field("link", Some(shown));
            }
            println!("Relations:");
            if relations.is_empty() {
                println!("  (none)");
            }
            let width = relations
                .iter()
                .map(|(r, _)| kind_name(r).len())
                .max()
                .unwrap_or(0);
            for (r, resolved) in &relations {
                let missing = if *resolved { "" } else { " (not in catalog)" };
                println!("  {:<width$}  {}{missing}", kind_name(r), r.target);
            }
        }
    }
    ExitCode::SUCCESS
}
