//! Matching an entity to its `EntityPage`, and what a section needs from the entity (T-036b).

use crate::template::{self, Namespace};
use crate::{EntityPage, Section, Source, WidgetSpec};
use std::collections::BTreeSet;

/// The page for an entity: `for.kind` matches `kind` and, when the page names one, `for.type`
/// matches `spec_type`, both ignoring ASCII case. A page with a matching type wins over one
/// without; a typed page never matches an entity of another type or of none.
pub fn page_for<'a>(
    pages: &'a [EntityPage],
    kind: &str,
    spec_type: Option<&str>,
) -> Option<&'a EntityPage> {
    let same = |a: &str, b: &str| a.eq_ignore_ascii_case(b);
    let of_kind = || pages.iter().filter(|p| same(&p.spec.target.kind, kind));
    of_kind()
        .find(|p| {
            p.spec
                .target
                .spec_type
                .as_deref()
                .zip(spec_type)
                .is_some_and(|(want, have)| same(want, have))
        })
        .or_else(|| of_kind().find(|p| p.spec.target.spec_type.is_none()))
}

/// The annotation keys a section needs: its `when.annotation` plus every
/// `{{ annotations.<key> }}` its widget's source uses.
pub fn needed_annotations(section: &Section, widget: &WidgetSpec) -> BTreeSet<String> {
    let mut keys: BTreeSet<String> = section.when.iter().map(|w| w.annotation.clone()).collect();
    for s in source_strings(widget) {
        for r in template::refs(s).unwrap_or_default() {
            if r.namespace == Namespace::Annotations {
                keys.insert(r.key);
            }
        }
    }
    keys
}

/// The `{{ entity.<field> }}` fields a widget's source uses.
pub fn needed_fields(widget: &WidgetSpec) -> BTreeSet<String> {
    source_strings(widget)
        .into_iter()
        .flat_map(|s| template::refs(s).unwrap_or_default())
        .filter(|r| r.namespace == Namespace::Entity)
        .map(|r| r.key)
        .collect()
}

/// The first widget input a section could never fill: one with no `default`, unless it says
/// `required: false` and only command args use it (such an arg is dropped, D-045). Mirrors the
/// engine's `missing_placement_inputs` for a placement with no values, which a section is.
pub fn unset_section_input(widget: &WidgetSpec) -> Option<&str> {
    let outside_args: BTreeSet<String> = match &widget.source {
        Some(Source::Http { url, headers, .. }) => std::iter::once(url)
            .chain(headers.values())
            .flat_map(|t| template::refs(t).unwrap_or_default())
            .filter(|r| r.namespace == Namespace::Inputs)
            .map(|r| r.key)
            .collect(),
        _ => BTreeSet::new(),
    };
    widget
        .inputs
        .iter()
        .find(|(key, def)| {
            def.default.is_none() && (!def.is_optional() || outside_args.contains(*key))
        })
        .map(|(key, _)| key.as_str())
}

/// The source strings that may hold `entity.*`/`annotations.*` templates: an http url and
/// headers, command args, a file glob.
pub(crate) fn source_strings(spec: &WidgetSpec) -> Vec<&str> {
    match &spec.source {
        Some(Source::Http { url, headers, .. }) => std::iter::once(url.as_str())
            .chain(headers.values().map(String::as_str))
            .collect(),
        Some(Source::Command { args, .. }) => args.iter().map(String::as_str).collect(),
        Some(Source::File { glob, .. }) => glob.iter().map(String::as_str).collect(),
        None => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EntityPageSpec, EntityPageTarget, Metadata, SectionDefault, SectionWhen};

    fn page(name: &str, kind: &str, spec_type: Option<&str>) -> EntityPage {
        EntityPage {
            api_version: "pharos.io/v1alpha1".into(),
            kind: "EntityPage".into(),
            metadata: Metadata {
                name: name.into(),
                title: None,
                version: None,
                description: None,
            },
            spec: EntityPageSpec {
                target: EntityPageTarget {
                    kind: kind.into(),
                    spec_type: spec_type.map(Into::into),
                },
                sections: Vec::new(),
                presets: Vec::new(),
            },
        }
    }

    fn name(p: Option<&EntityPage>) -> Option<&str> {
        p.map(|p| p.metadata.name.as_str())
    }

    #[test]
    fn page_for_ignores_case_and_prefers_typed() {
        let pages = [
            page("any", "component", None),
            page("svc", "Component", Some("Service")),
        ];
        assert_eq!(
            name(page_for(&pages, "component", Some("service"))),
            Some("svc")
        );
        assert_eq!(
            name(page_for(&pages, "COMPONENT", Some("website"))),
            Some("any")
        );
        assert_eq!(name(page_for(&pages, "component", None)), Some("any"));
        assert_eq!(name(page_for(&pages, "api", None)), None);
    }

    #[test]
    fn typed_page_never_matches_other_types() {
        let pages = [page("svc", "Component", Some("service"))];
        assert_eq!(name(page_for(&pages, "component", None)), None);
        assert_eq!(name(page_for(&pages, "component", Some("library"))), None);
    }

    fn section(when: Option<&str>) -> Section {
        Section {
            id: "s".into(),
            title: "S".into(),
            group: None,
            description: None,
            widget: "w".into(),
            width: 12,
            when: when.map(|a| SectionWhen {
                annotation: a.into(),
            }),
            default: SectionDefault::On,
        }
    }

    fn spec(yaml: &str) -> WidgetSpec {
        serde_yaml_ng::from_str(yaml).unwrap()
    }

    #[test]
    fn needed_annotations_cover_when_and_source_refs() {
        let w = spec(
            "source:\n  type: http\n  url: \"https://x.test/{{ annotations.b.io/two }}?q={{ entity.name }}\"\n  headers: { X-C: \"{{ annotations.c }}\" }\nview: { type: raw }\n",
        );
        let got = needed_annotations(&section(Some("a/one")), &w);
        let want: BTreeSet<String> = ["a/one", "b.io/two", "c"].map(String::from).into();
        assert_eq!(got, want);
        let plain = spec("view: { type: markdown, content: hi }\n");
        assert!(needed_annotations(&section(None), &plain).is_empty());
    }

    #[test]
    fn needed_fields_lists_entity_refs() {
        let w = spec(
            "source:\n  type: http\n  url: \"https://x.test/{{ entity.system }}/{{ entity.name }}\"\n  headers: { X-A: \"{{ annotations.a }}\" }\nview: { type: raw }\n",
        );
        let want: BTreeSet<String> = ["name", "system"].map(String::from).into();
        assert_eq!(needed_fields(&w), want);
        assert!(needed_fields(&spec("view: { type: markdown, content: hi }\n")).is_empty());
    }
}
