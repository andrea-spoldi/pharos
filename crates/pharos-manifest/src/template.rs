//! `{{ namespace.key }}` references inside manifest strings.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Namespace {
    /// Platform-level user inputs (`pharos.yaml` `spec.inputs`).
    User,
    /// Instance inputs (widget `spec.inputs`, set per placement).
    Inputs,
    /// Declared secrets, resolved from the OS keyring by the backend.
    Secrets,
    /// Environment variables (reserved; needs `spec.environments`).
    Env,
    /// Fields of the catalog entity an entity-page section runs for.
    Entity,
    /// Annotations of that entity, by full key (`gitlab.com/project-id`).
    Annotations,
}

/// The fields `{{ entity.<field> }}` may name.
pub const ENTITY_FIELDS: [&str; 9] = [
    "name",
    "namespace",
    "kind",
    "ref",
    "title",
    "owner",
    "system",
    "lifecycle",
    "type",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateRef {
    pub namespace: Namespace,
    pub key: String,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TemplateError {
    #[error("unclosed `{{{{` in template")]
    Unclosed,
    #[error("`{{{{ {0} }}}}` is not of the form `{{{{ namespace.key }}}}`")]
    Malformed(String),
    #[error(
        "unknown template namespace `{0}` (expected user, inputs, secrets, entity or annotations)"
    )]
    UnknownNamespace(String),
}

pub fn refs(s: &str) -> Result<Vec<TemplateRef>, TemplateError> {
    let mut out = Vec::new();
    let mut rest = s;
    while let Some(start) = rest.find("{{") {
        let after = &rest[start + 2..];
        let end = after.find("}}").ok_or(TemplateError::Unclosed)?;
        let expr = after[..end].trim();
        // Only the first dot separates: an annotation key may contain more dots.
        let (ns, key) = expr
            .split_once('.')
            .filter(|(ns, key)| {
                if *ns == "annotations" {
                    is_annotation_key(key)
                } else {
                    is_key(key)
                }
            })
            .ok_or_else(|| TemplateError::Malformed(expr.into()))?;
        let namespace = match ns {
            "user" => Namespace::User,
            "inputs" => Namespace::Inputs,
            "secrets" => Namespace::Secrets,
            "env" => Namespace::Env,
            "entity" => Namespace::Entity,
            "annotations" => Namespace::Annotations,
            other => return Err(TemplateError::UnknownNamespace(other.into())),
        };
        out.push(TemplateRef {
            namespace,
            key: key.into(),
        });
        rest = &after[end + 2..];
    }
    Ok(out)
}

/// Replaces each `{{ namespace.key }}` with what `value` returns for it. Text outside the
/// braces is kept as is; `value` decides how a value is escaped for where it lands.
pub fn render<E: From<TemplateError>>(
    s: &str,
    mut value: impl FnMut(&TemplateRef) -> Result<String, E>,
) -> Result<String, E> {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(start) = rest.find("{{") {
        let end = rest[start..].find("}}").ok_or(TemplateError::Unclosed)? + start + 2;
        let r = refs(&rest[start..end])?
            .pop()
            .expect("one complete reference");
        out.push_str(&rest[..start]);
        out.push_str(&value(&r)?);
        rest = &rest[end..];
    }
    out.push_str(rest);
    Ok(out)
}

/// Replaces every complete `{{ … }}` with `replacement`; used to syntax-check templated URLs.
pub(crate) fn substitute(s: &str, replacement: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(start) = rest.find("{{") {
        let Some(end) = rest[start..].find("}}") else {
            break;
        };
        out.push_str(&rest[..start]);
        out.push_str(replacement);
        rest = &rest[start + end + 2..];
    }
    out.push_str(rest);
    out
}

fn is_key(key: &str) -> bool {
    !key.is_empty()
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// An annotation key as `{{ annotations.<key> }}` and `when.annotation` accept it.
pub fn is_annotation_key(key: &str) -> bool {
    !key.is_empty()
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._/-".contains(c))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(namespace: Namespace, key: &str) -> TemplateRef {
        TemplateRef {
            namespace,
            key: key.into(),
        }
    }

    #[test]
    fn extracts_refs() {
        assert_eq!(refs("plain"), Ok(vec![]));
        assert_eq!(
            refs("https://h/{{ inputs.project }}/x?t={{secrets.TOKEN}}"),
            Ok(vec![
                r(Namespace::Inputs, "project"),
                r(Namespace::Secrets, "TOKEN")
            ])
        );
    }

    #[test]
    fn rejects_bad_templates() {
        assert_eq!(refs("{{ user.team"), Err(TemplateError::Unclosed));
        assert_eq!(
            refs("{{ team }}"),
            Err(TemplateError::Malformed("team".into()))
        );
        assert_eq!(
            refs("{{ user.a.b }}"),
            Err(TemplateError::Malformed("user.a.b".into()))
        );
        assert_eq!(
            refs("{{ foo.bar }}"),
            Err(TemplateError::UnknownNamespace("foo".into()))
        );
    }

    #[test]
    fn parses_entity_and_annotation_refs() {
        assert_eq!(
            refs("{{ entity.name }}/{{ annotations.gitlab.com/project-id }}"),
            Ok(vec![
                r(Namespace::Entity, "name"),
                r(Namespace::Annotations, "gitlab.com/project-id")
            ])
        );
        assert_eq!(
            refs("{{ annotations. }}"),
            Err(TemplateError::Malformed("annotations.".into()))
        );
        assert_eq!(
            refs("{{ annotations.a b }}"),
            Err(TemplateError::Malformed("annotations.a b".into()))
        );
        assert_eq!(
            refs("{{ user.a.b }}"),
            Err(TemplateError::Malformed("user.a.b".into()))
        );
        assert!(
            TemplateError::UnknownNamespace("x".into())
                .to_string()
                .contains("user, inputs, secrets, entity or annotations")
        );
    }

    #[test]
    fn entity_key_is_a_plain_key() {
        assert_eq!(
            refs("{{ entity.a/b }}"),
            Err(TemplateError::Malformed("entity.a/b".into()))
        );
    }

    #[test]
    fn renders() {
        let value =
            |r: &TemplateRef| -> Result<String, TemplateError> { Ok(format!("<{}>", r.key)) };
        assert_eq!(
            render(
                "https://h/{{ inputs.project }}/x?t={{secrets.TOKEN}}",
                value
            ),
            Ok("https://h/<project>/x?t=<TOKEN>".into())
        );
        assert_eq!(render("plain", value), Ok("plain".into()));
        assert_eq!(render("a/{{ user.x", value), Err(TemplateError::Unclosed));
        assert_eq!(
            render("{{ foo.bar }}", value),
            Err(TemplateError::UnknownNamespace("foo".into()))
        );
    }

    #[test]
    fn substitutes() {
        assert_eq!(substitute("a/{{ x.y }}/b/{{z.w}}", "_"), "a/_/b/_");
        assert_eq!(substitute("a/{{ open", "_"), "a/{{ open");
    }
}
