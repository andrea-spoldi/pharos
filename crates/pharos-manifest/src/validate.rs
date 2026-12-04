use crate::capabilities::{bare_origin, http_origin};
use crate::catalog::EntityKind;
use crate::diagnostic::{Diagnostic, Sink};
use crate::duration::{MIN_REFRESH, parse_duration};
use crate::kinds::*;
use crate::load::{Loaded, Repo};
use crate::paths::confine;
use crate::template::{self, ENTITY_FIELDS, Namespace};
use std::collections::{BTreeMap, HashMap};

/// Which template references a string may use.
struct Scope<'a> {
    /// `None` when pharos.yaml failed to load: user/secret references are not checked.
    platform: Option<&'a Platform>,
    /// `None` outside widgets (dashboards): `inputs.*` is not available.
    inputs: Option<&'a BTreeMap<String, InputDef>>,
    allow_secrets: bool,
    /// Inside widgets: `entity.*` and `annotations.*` (values exist on entity pages only).
    allow_entity: bool,
}

pub(crate) fn validate(repo: &Repo, out: &mut Vec<Diagnostic>) {
    let platform = repo.platform.as_ref().map(|p| &p.manifest);
    if let Some(p) = &repo.platform {
        validate_platform(repo, &p.manifest, &mut Sink { file: &p.file, out });
    }

    let mut widgets: HashMap<&str, &Loaded<Widget>> = HashMap::new();
    for w in &repo.widgets {
        let mut sink = Sink { file: &w.file, out };
        check_unique(&mut sink, &mut widgets, w, "widget");
        validate_widget(repo, platform, w, &mut sink);
    }

    validate_containers(&widgets, out);
    crate::catalog::lint_catalog(&repo.catalog, out);

    validate_entity_pages(repo, &widgets, out);

    let mut dashboards: HashMap<&str, &Loaded<Dashboard>> = HashMap::new();
    for d in &repo.dashboards {
        let mut sink = Sink { file: &d.file, out };
        check_unique(&mut sink, &mut dashboards, d, "dashboard");
        validate_dashboard(platform, &widgets, &d.manifest, &mut sink);
    }
}

fn check_unique<'a, S>(
    sink: &mut Sink,
    seen: &mut HashMap<&'a str, &'a Loaded<Manifest<S>>>,
    item: &'a Loaded<Manifest<S>>,
    what: &str,
) {
    let name = item.manifest.metadata.name.as_str();
    if !is_dns_label(name) {
        sink.error(
            "invalid-name",
            "metadata.name",
            format!("`{name}` must be lowercase letters, digits and `-` (max 63)"),
        );
    }
    if let Some(first) = seen.get(name) {
        sink.error(
            "duplicate-name",
            "metadata.name",
            format!("{what} `{name}` is already defined in {}", first.file),
        );
    } else {
        seen.insert(name, item);
    }
}

fn validate_platform(repo: &Repo, platform: &Platform, sink: &mut Sink) {
    for (key, def) in &platform.spec.inputs {
        check_input_def(repo, sink, &format!("spec.inputs.{key}"), key, def);
    }
    let mut seen = Vec::new();
    for (i, secret) in platform.spec.secrets.iter().enumerate() {
        let path = format!("spec.secrets[{i}].name");
        let name = secret.name.as_str();
        let valid = name.starts_with(|c: char| c.is_ascii_uppercase())
            && name
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
        if !valid {
            sink.error(
                "invalid-secret-name",
                &path,
                format!("`{name}` must be UPPER_SNAKE_CASE"),
            );
        }
        if seen.contains(&name) {
            sink.error(
                "duplicate-secret",
                &path,
                format!("secret `{name}` is declared twice"),
            );
        }
        seen.push(name);
    }
    match &platform.spec.support {
        Some(Support::Github { repo } | Support::Gitlab { repo }) if !plain_https_url(repo) => {
            sink.error(
                "invalid-support-repo",
                "spec.support.repo",
                format!("`{repo}` must be a literal https URL (no query, fragment or template)"),
            );
        }
        Some(Support::Email { address }) if !plain_address(address) => {
            sink.error(
                "invalid-support-address",
                "spec.support.address",
                format!("`{address}` must be a plain email address"),
            );
        }
        _ => {}
    }
    if platform.spec.catalog.team.is_some() {
        match crate::kinds::team_input(&platform.spec.catalog) {
            Some(key) if platform.spec.inputs.contains_key(key) => {}
            Some(key) => sink.error(
                "invalid-catalog-team",
                "spec.catalog.team",
                format!("`user.{key}` is not declared in spec.inputs"),
            ),
            None => sink.error(
                "invalid-catalog-team",
                "spec.catalog.team",
                "team must be a single `{{ user.<key> }}`".to_owned(),
            ),
        }
    }
}

fn plain_https_url(s: &str) -> bool {
    !s.contains("{{")
        && url::Url::parse(s).is_ok_and(|u| {
            // Re-encoding (raw spaces, etc.) means the input is not a plain URL.
            u.as_str().trim_end_matches('/') == s.trim_end_matches('/')
                && u.username().is_empty()
                && u.password().is_none()
                && u.scheme() == "https"
                && u.host_str().is_some()
                && u.query().is_none()
                && u.fragment().is_none()
        })
}

fn plain_address(s: &str) -> bool {
    let mut parts = s.split('@');
    let (Some(local), Some(domain), None) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    !local.is_empty()
        && !domain.is_empty()
        && !s.contains("{{")
        && !s.contains(['?', '&', '#', '%'])
        && !s.chars().any(char::is_whitespace)
}

fn check_input_def(repo: &Repo, sink: &mut Sink, path: &str, key: &str, def: &InputDef) {
    let valid_key = key.starts_with(|c: char| c.is_ascii_alphabetic())
        && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if !valid_key {
        sink.error(
            "invalid-input-name",
            path,
            format!("`{key}` must be letters, digits and `_`"),
        );
    }
    match def.kind {
        InputType::Enum => {
            if def.values.is_empty() && def.from.is_none() {
                sink.error(
                    "enum-without-values",
                    path,
                    "enum inputs need `values` or `from` + `field`",
                );
            }
            if let Some(from) = &def.from {
                if def.field.is_none() {
                    sink.error(
                        "missing-field",
                        &format!("{path}.field"),
                        "`from` needs `field`",
                    );
                }
                if let Err(e) = confine(&repo.root, &repo.root, from) {
                    sink.error(
                        "path-escape",
                        &format!("{path}.from"),
                        format!("`{from}`: {e}"),
                    );
                }
            }
            if let Some(default) = &def.default
                && !def.values.is_empty()
                && !def.values.contains(default)
            {
                sink.error(
                    "invalid-default",
                    &format!("{path}.default"),
                    format!("`{default}` is not one of `values`"),
                );
            }
        }
        InputType::String => {
            if !def.values.is_empty() || def.from.is_some() || def.field.is_some() {
                sink.warn(
                    "ignored-field",
                    path,
                    "`values`, `from` and `field` only apply to enum inputs",
                );
            }
        }
    }
}

/// Why `path` cannot be a dot path (`a.b.0`, `a[b.c]`), or `None` when it can.
pub fn dot_path_problem(path: &str) -> Option<&'static str> {
    crate::segments(path).err()
}

fn validate_widget(
    repo: &Repo,
    platform: Option<&Platform>,
    widget: &Loaded<Widget>,
    sink: &mut Sink,
) {
    let spec = &widget.manifest.spec;
    for (key, def) in &spec.inputs {
        check_input_def(repo, sink, &format!("spec.inputs.{key}"), key, def);
    }
    let scope = |allow_secrets| Scope {
        platform,
        inputs: Some(&spec.inputs),
        allow_secrets,
        allow_entity: true,
    };

    if let Some(refresh) = &spec.refresh {
        check_duration(sink, "spec.refresh", refresh);
        if parse_duration(refresh).is_some_and(|d| d < MIN_REFRESH) {
            sink.error(
                "refresh-too-short",
                "spec.refresh",
                format!(
                    "`{refresh}` is shorter than the {}s minimum refresh",
                    MIN_REFRESH.as_secs()
                ),
            );
        }
        if spec.source.is_none() {
            sink.warn(
                "refresh-without-source",
                "spec.refresh",
                "widgets without a source never refresh",
            );
        }
    }

    if let Some(rows) = spec.source.as_ref().and_then(Source::rows)
        && let Some(reason) = dot_path_problem(rows)
    {
        sink.error(
            "invalid-rows-path",
            "spec.source.rows",
            format!("rows: `{rows}` is not a valid dot path ({reason})"),
        );
    }

    match &spec.source {
        Some(Source::File { path, glob, .. }) => {
            if path.contains("{{") {
                sink.error(
                    "template-not-allowed",
                    "spec.source.path",
                    "file paths cannot be templated: they define the widget's permissions",
                );
            } else {
                match confine(&repo.root, &widget.dir, path) {
                    Err(e) => {
                        sink.error("path-escape", "spec.source.path", format!("`{path}`: {e}"))
                    }
                    Ok(p) if !p.exists() => sink.warn(
                        "path-not-found",
                        "spec.source.path",
                        format!("`{path}` does not exist"),
                    ),
                    Ok(_) => {}
                }
            }
            if let Some(glob) = glob {
                check_glob(sink, &scope(false), glob);
            }
        }
        Some(Source::Command {
            executable,
            args,
            timeout,
            ..
        }) => {
            if let Some(problem) = executable_problem(executable) {
                sink.error("invalid-executable", "spec.source.executable", problem);
            }
            for (i, arg) in args.iter().enumerate() {
                check_templates(sink, &scope(false), &format!("spec.source.args[{i}]"), arg);
            }
            if let Some(timeout) = timeout {
                check_duration(sink, "spec.source.timeout", timeout);
            }
        }
        Some(Source::Http { url, headers, .. }) => {
            check_templates(sink, &scope(true), "spec.source.url", url);
            match http_origin(url) {
                Err(e) => sink.error("invalid-url", "spec.source.url", e.to_string()),
                Ok(origin) if origin.starts_with("http://") => sink.warn(
                    "insecure-http",
                    "spec.source.url",
                    "plain http sends headers, including secrets, unencrypted",
                ),
                Ok(_) => {}
            }
            for (name, value) in headers {
                let path = format!("spec.source.headers.{name}");
                if name.contains("{{") {
                    sink.error(
                        "template-not-allowed",
                        &path,
                        "header names cannot be templated",
                    );
                }
                check_templates(sink, &scope(true), &path, value);
            }
        }
        None => {}
    }

    if let Some(view) = &spec.view {
        validate_view(spec, view, sink);
    }
    validate_shape(widget, sink);

    for (i, host) in spec.permissions.hosts.iter().enumerate() {
        if let Err(e) = bare_origin(host) {
            sink.error(
                "invalid-host",
                &format!("spec.permissions.hosts[{i}]"),
                format!("`{host}`: {e}"),
            );
        }
    }
    if !spec.permissions.hosts.is_empty() && !matches!(spec.source, Some(Source::Http { .. })) {
        sink.warn(
            "unused-permission",
            "spec.permissions.hosts",
            "extra hosts only apply to http sources",
        );
    }
}

/// A widget is a leaf (`view`) or a container (`widgets`), never both or neither.
fn validate_shape(widget: &Loaded<Widget>, sink: &mut Sink) {
    let name = &widget.manifest.metadata.name;
    let spec = &widget.manifest.spec;
    if spec.widgets.is_empty() {
        if spec.view.is_none() {
            sink.error(
                "empty-widget",
                "spec",
                format!("widget `{name}` needs a view, or children in `widgets`"),
            );
        }
    } else if spec.view.is_some() || spec.source.is_some() {
        sink.error(
            "container-with-view",
            "spec",
            format!(
                "container widget `{name}` has no source or view: remove them or its `widgets`"
            ),
        );
    }
}

/// Children of containers must exist, and containers must not contain themselves.
fn validate_containers(widgets: &HashMap<&str, &Loaded<Widget>>, out: &mut Vec<Diagnostic>) {
    let mut names: Vec<&str> = widgets.keys().copied().collect();
    names.sort_unstable();

    for name in &names {
        let w = widgets[name];
        let mut sink = Sink { file: &w.file, out };
        for (i, p) in w.manifest.spec.widgets.iter().enumerate() {
            if !widgets.contains_key(p.widget.as_str()) {
                sink.error(
                    "unknown-widget",
                    &format!("spec.widgets[{i}].widget"),
                    format!(
                        "container `{name}` has no child widget named `{}`",
                        p.widget
                    ),
                );
            }
        }
    }

    // DFS with white/grey/black colouring; each cycle is reported once, at its first member.
    #[derive(Clone, Copy, PartialEq)]
    enum Mark {
        Visiting,
        Done,
    }
    fn visit<'a>(
        name: &'a str,
        widgets: &HashMap<&'a str, &'a Loaded<Widget>>,
        marks: &mut HashMap<&'a str, Mark>,
        stack: &mut Vec<&'a str>,
        out: &mut Vec<Diagnostic>,
    ) {
        marks.insert(name, Mark::Visiting);
        stack.push(name);
        for p in &widgets[name].manifest.spec.widgets {
            let Some((&child, _)) = widgets.get_key_value(p.widget.as_str()) else {
                continue;
            };
            match marks.get(child) {
                Some(Mark::Done) => {}
                Some(Mark::Visiting) => {
                    let start = stack.iter().position(|n| *n == child).unwrap_or(0);
                    let mut cycle: Vec<&str> = stack[start..].to_vec();
                    cycle.push(child);
                    let first = widgets[child];
                    Sink {
                        file: &first.file,
                        out,
                    }
                    .error(
                        "widget-cycle",
                        "spec.widgets",
                        format!("widget cycle: {}", cycle.join(" -> ")),
                    );
                }
                None => visit(child, widgets, marks, stack, out),
            }
        }
        stack.pop();
        marks.insert(name, Mark::Done);
    }

    let mut marks = HashMap::new();
    for name in names {
        if !marks.contains_key(name) {
            visit(name, widgets, &mut marks, &mut Vec::new(), out);
        }
    }
}

fn validate_view(spec: &WidgetSpec, view: &View, sink: &mut Sink) {
    if view.kind == ViewType::Table && view.columns.is_empty() {
        sink.error(
            "missing-columns",
            "spec.view.columns",
            "table views need at least one column",
        );
    }
    for (i, column) in view.columns.iter().enumerate() {
        if let Some(reason) = dot_path_problem(&column.field) {
            sink.error(
                "invalid-field",
                &format!("spec.view.columns[{i}].field"),
                format!(
                    "`{}` is not a dot path like `metadata.name` ({reason})",
                    column.field
                ),
            );
        }
    }
    let has_content = view
        .content
        .as_deref()
        .is_some_and(|c| !c.trim().is_empty());
    if spec.source.is_none() {
        if view.kind != ViewType::Markdown {
            sink.error(
                "static-view",
                "spec.view.type",
                "widgets without a source must use a markdown view",
            );
        } else if !has_content {
            sink.error(
                "missing-content",
                "spec.view.content",
                "static markdown widgets need `content`",
            );
        }
    } else if view.content.is_some() {
        sink.error(
            "content-with-source",
            "spec.view.content",
            "`content` is for widgets without a source; remove it or the source",
        );
    }
}

fn validate_dashboard(
    platform: Option<&Platform>,
    widgets: &HashMap<&str, &Loaded<Widget>>,
    dashboard: &Dashboard,
    sink: &mut Sink,
) {
    let scope = Scope {
        platform,
        inputs: None,
        allow_secrets: false,
        allow_entity: false,
    };
    let placements = &dashboard.spec.widgets;
    for (i, p) in placements.iter().enumerate() {
        let path = format!("spec.widgets[{i}]");
        if p.w == 0 || p.h == 0 {
            sink.error("invalid-size", &path, "w and h must be at least 1");
        } else if p.x.saturating_add(p.w) > GRID_COLUMNS {
            sink.error(
                "out-of-grid",
                &path,
                format!(
                    "x + w = {} exceeds the {GRID_COLUMNS}-column grid",
                    p.x.saturating_add(p.w)
                ),
            );
        }
        if let Some((j, other)) = placements[..i]
            .iter()
            .enumerate()
            .find(|(_, q)| overlaps(p, q))
        {
            sink.error(
                "overlap",
                &path,
                format!("overlaps spec.widgets[{j}] (`{}`)", other.widget),
            );
        }

        let Some(widget) = widgets.get(p.widget.as_str()) else {
            sink.error(
                "unknown-widget",
                &format!("{path}.widget"),
                format!("no widget named `{}`", p.widget),
            );
            continue;
        };
        if uses_entity_deep(widgets, &p.widget) {
            sink.warn(
                "entity-template-on-dashboard",
                &format!("{path}.widget"),
                format!(
                    "widget `{}` uses `entity.*`/`annotations.*`, which only have values on entity pages",
                    p.widget
                ),
            );
        }
        let declared = &widget.manifest.spec.inputs;
        for (key, value) in &p.inputs {
            let input_path = format!("{path}.inputs.{key}");
            if !declared.contains_key(key) {
                sink.error(
                    "unknown-input",
                    &input_path,
                    format!("widget `{}` has no input `{key}`", p.widget),
                );
            }
            check_templates(sink, &scope, &input_path, value);
        }
        for (key, def) in declared {
            if def.is_required() && def.default.is_none() && !p.inputs.contains_key(key) {
                sink.error(
                    "missing-input",
                    &format!("{path}.inputs"),
                    format!("required input `{key}` of widget `{}` is not set", p.widget),
                );
            }
        }
    }
}

fn overlaps(a: &Placement, b: &Placement) -> bool {
    let nonempty = |p: &Placement| p.w > 0 && p.h > 0;
    nonempty(a)
        && nonempty(b)
        && a.x < b.x.saturating_add(b.w)
        && b.x < a.x.saturating_add(a.w)
        && a.y < b.y.saturating_add(b.h)
        && b.y < a.y.saturating_add(a.h)
}

fn check_templates(sink: &mut Sink, scope: &Scope, path: &str, value: &str) {
    let refs = match template::refs(value) {
        Ok(refs) => refs,
        Err(e) => return sink.error("invalid-template", path, e.to_string()),
    };
    for r in refs {
        let key = &r.key;
        match r.namespace {
            Namespace::User => {
                if let Some(p) = scope.platform
                    && !p.spec.inputs.contains_key(key)
                {
                    sink.error(
                        "unknown-user-input",
                        path,
                        format!("`user.{key}` is not declared in pharos.yaml spec.inputs"),
                    );
                }
            }
            Namespace::Inputs => match scope.inputs {
                Some(inputs) if !inputs.contains_key(key) => sink.error(
                    "unknown-input",
                    path,
                    format!("`inputs.{key}` is not declared in spec.inputs"),
                ),
                Some(_) => {}
                None => sink.error(
                    "template-not-allowed",
                    path,
                    "`inputs.*` is only available inside widgets",
                ),
            },
            Namespace::Secrets => {
                if !scope.allow_secrets {
                    sink.error(
                        "secret-not-allowed",
                        path,
                        "secrets can only be used in http url and headers",
                    );
                } else if let Some(p) = scope.platform
                    && !p.spec.secrets.iter().any(|s| &s.name == key)
                {
                    sink.error(
                        "undeclared-secret",
                        path,
                        format!("`secrets.{key}` is not declared in pharos.yaml spec.secrets"),
                    );
                }
            }
            Namespace::Env => sink.error(
                "env-not-supported",
                path,
                "`env.*` needs spec.environments, which is not supported yet",
            ),
            Namespace::Entity | Namespace::Annotations if !scope.allow_entity => sink.error(
                "template-not-allowed",
                path,
                "`entity.*` and `annotations.*` are only available inside widgets",
            ),
            Namespace::Entity if !ENTITY_FIELDS.contains(&key.as_str()) => sink.error(
                "unknown-entity-field",
                path,
                format!(
                    "`entity.{key}` is not an entity field ({})",
                    ENTITY_FIELDS.join(", ")
                ),
            ),
            Namespace::Entity | Namespace::Annotations => {}
        }
    }
}

/// A file glob may use catalog values only (`entity.*`, `annotations.*`), which the engine
/// escapes; the literal `path` is what the user approves.
fn check_glob(sink: &mut Sink, scope: &Scope, glob: &str) {
    let path = "spec.source.glob";
    match template::refs(glob) {
        Err(e) => return sink.error("invalid-template", path, e.to_string()),
        Ok(refs)
            if refs
                .iter()
                .any(|r| !matches!(r.namespace, Namespace::Entity | Namespace::Annotations)) =>
        {
            return sink.error(
                "template-not-allowed",
                path,
                "only `entity.*` and `annotations.*` can be used in a glob",
            );
        }
        Ok(_) => check_templates(sink, scope, path, glob),
    }
    if let Err(e) = globset::Glob::new(&template::substitute(glob, "x")) {
        sink.error("invalid-glob", path, e.kind().to_string());
    }
}

/// Whether a widget's own source reads `entity.*` or `annotations.*`.
pub(crate) fn uses_entity(spec: &WidgetSpec) -> bool {
    crate::entity_page::source_strings(spec).iter().any(|s| {
        template::refs(s).is_ok_and(|refs| {
            refs.iter()
                .any(|r| matches!(r.namespace, Namespace::Entity | Namespace::Annotations))
        })
    })
}

/// `uses_entity` for the widget or any widget it contains, transitively (cycles are lint
/// errors elsewhere; visited names stop them here).
fn uses_entity_deep(widgets: &HashMap<&str, &Loaded<Widget>>, name: &str) -> bool {
    let mut seen = std::collections::HashSet::new();
    let mut stack = vec![name];
    while let Some(n) = stack.pop() {
        if !seen.insert(n) {
            continue;
        }
        let Some(w) = widgets.get(n) else { continue };
        let spec = &w.manifest.spec;
        if uses_entity(spec) {
            return true;
        }
        stack.extend(spec.widgets.iter().map(|p| p.widget.as_str()));
    }
    false
}

fn validate_entity_pages(
    repo: &Repo,
    widgets: &HashMap<&str, &Loaded<Widget>>,
    out: &mut Vec<Diagnostic>,
) {
    let mut names: HashMap<&str, &Loaded<EntityPage>> = HashMap::new();
    // (kind, type) -> the first page's file.
    let mut targets: HashMap<(String, Option<String>), &str> = HashMap::new();
    for page in &repo.entity_pages {
        let mut sink = Sink {
            file: &page.file,
            out,
        };
        check_unique(&mut sink, &mut names, page, "entity page");
        let spec = &page.manifest.spec;
        let target = &spec.target;
        if target.kind.parse::<EntityKind>().is_err() {
            sink.error(
                "unknown-entity-kind",
                "spec.for.kind",
                format!("`{}` is not a catalog kind", target.kind),
            );
        } else {
            let key = (
                target.kind.to_ascii_lowercase(),
                target.spec_type.as_ref().map(|t| t.to_ascii_lowercase()),
            );
            if let Some(first) = targets.get(&key) {
                let what = match &target.spec_type {
                    Some(t) => format!("`{}` type `{t}`", target.kind),
                    None => format!("`{}`", target.kind),
                };
                sink.error(
                    "duplicate-entity-page",
                    "spec.for",
                    format!("another entity page (`{first}`) is already for {what}"),
                );
            } else {
                targets.insert(key, &page.file);
            }
        }

        let mut ids = std::collections::HashSet::new();
        for (i, s) in spec.sections.iter().enumerate() {
            let path = format!("spec.sections[{i}]");
            if !ids.insert(s.id.as_str()) {
                sink.error(
                    "duplicate-section",
                    &format!("{path}.id"),
                    format!("section `{}` is already defined", s.id),
                );
            }
            match widgets.get(s.widget.as_str()) {
                None => sink.error(
                    "unknown-widget",
                    &format!("{path}.widget"),
                    format!("no widget named `{}`", s.widget),
                ),
                Some(w) => {
                    let wspec = &w.manifest.spec;
                    let unset = crate::entity_page::unset_section_input(wspec);
                    if !wspec.widgets.is_empty() {
                        sink.error(
                            "invalid-section-widget",
                            &format!("{path}.widget"),
                            format!(
                                "`{}` holds other widgets; a section must be a single widget",
                                s.widget
                            ),
                        );
                    } else if let Some(key) = unset {
                        sink.error(
                            "invalid-section-widget",
                            &format!("{path}.widget"),
                            format!(
                                "`{}` needs input `{key}`, which a section can't set",
                                s.widget
                            ),
                        );
                    }
                }
            }
            if !(1..=GRID_COLUMNS).contains(&s.width) {
                sink.error(
                    "invalid-width",
                    &format!("{path}.width"),
                    format!("width must be 1 to {GRID_COLUMNS}"),
                );
            }
            if s.when
                .as_ref()
                .is_some_and(|w| w.annotation.trim().is_empty())
            {
                sink.error(
                    "empty-annotation",
                    &format!("{path}.when.annotation"),
                    "the annotation key must not be empty",
                );
            } else if let Some(w) = s
                .when
                .as_ref()
                .filter(|w| !crate::template::is_annotation_key(&w.annotation))
            {
                sink.error(
                    "invalid-annotation-key",
                    &format!("{path}.when.annotation"),
                    format!("`{}` is not an annotation key", w.annotation),
                );
            }
        }
        let mut presets = std::collections::HashSet::new();
        for (i, p) in spec.presets.iter().enumerate() {
            let path = format!("spec.presets[{i}]");
            if !presets.insert(p.id.as_str()) {
                sink.error(
                    "duplicate-preset",
                    &format!("{path}.id"),
                    format!("preset `{}` is already defined", p.id),
                );
            }
            for (j, section) in p.sections.iter().enumerate() {
                if !ids.contains(section.as_str()) {
                    sink.error(
                        "unknown-section",
                        &format!("{path}.sections[{j}]"),
                        format!("no section `{section}` on this page"),
                    );
                }
            }
        }
    }
}

fn check_duration(sink: &mut Sink, path: &str, value: &str) {
    if parse_duration(value).is_none() {
        sink.error(
            "invalid-duration",
            path,
            format!("`{value}` is not a duration like 30s, 5m or 1h"),
        );
    }
}

/// Why `executable` is not acceptable as a command source, if it isn't.
pub(crate) fn executable_problem(executable: &str) -> Option<&'static str> {
    if executable.trim().is_empty() {
        Some("executable must not be empty")
    } else if executable.contains("{{") {
        Some("executable cannot be templated: it defines the widget's permissions")
    } else if executable
        .chars()
        .any(|c| c.is_whitespace() || "|&;<>$`()*?".contains(c))
    {
        Some("must be a program name or path; arguments go in `args` (no shell is used)")
    } else if executable.contains('/') && !executable.starts_with('/') {
        Some("must be a program name or an absolute path")
    } else {
        None
    }
}

fn is_dns_label(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 63
        && !name.starts_with('-')
        && !name.ends_with('-')
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

#[cfg(test)]
mod tests {
    use super::executable_problem;

    #[test]
    fn executables_are_names_or_absolute_paths() {
        assert_eq!(executable_problem("kubectl"), None);
        assert_eq!(executable_problem("/usr/local/bin/kubectl"), None);
        assert!(executable_problem("bin/kubectl").is_some());
        assert!(executable_problem("./run.sh").is_some());
        assert!(executable_problem("kubectl get pods").is_some());
    }
}
