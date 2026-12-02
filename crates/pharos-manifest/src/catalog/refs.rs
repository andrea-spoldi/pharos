//! Entity references, normalised to `kind:namespace/name` (Backstage rules).

use std::fmt;
use std::str::FromStr;

/// The kinds Pharos indexes. `Location` and `Template` are recognised but not indexed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EntityKind {
    Component,
    Api,
    System,
    Domain,
    Group,
    User,
    Resource,
}

impl EntityKind {
    pub const ALL: [EntityKind; 7] = [
        EntityKind::Component,
        EntityKind::Api,
        EntityKind::System,
        EntityKind::Domain,
        EntityKind::Group,
        EntityKind::User,
        EntityKind::Resource,
    ];

    /// The kind of a document's `kind` field (`API`, `Component`, …); `None` for kinds
    /// Pharos does not index (`Location`, `Template`, anything unknown).
    pub fn from_kind_field(kind: &str) -> Option<EntityKind> {
        kind.parse().ok()
    }

    pub fn as_str(self) -> &'static str {
        match self {
            EntityKind::Component => "component",
            EntityKind::Api => "api",
            EntityKind::System => "system",
            EntityKind::Domain => "domain",
            EntityKind::Group => "group",
            EntityKind::User => "user",
            EntityKind::Resource => "resource",
        }
    }
}

impl fmt::Display for EntityKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for EntityKind {
    type Err = RefError;

    /// Case-insensitive.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let lower = s.to_ascii_lowercase();
        EntityKind::ALL
            .into_iter()
            .find(|k| k.as_str() == lower)
            .ok_or(RefError::UnknownKind(lower))
    }
}

/// A normalised reference: every part lowercase.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EntityRef {
    pub kind: EntityKind,
    pub namespace: String,
    pub name: String,
}

impl fmt::Display for EntityRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}/{}", self.kind, self.namespace, self.name)
    }
}

impl serde::Serialize for EntityRef {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl FromStr for EntityRef {
    type Err = RefError;

    /// The full form, `kind:namespace/name` or `kind:name` (namespace `default`).
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        parse_ref(s, None, "default")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RefError {
    #[error("the reference is empty")]
    Empty,
    #[error("needs an explicit kind, like `component:name`")]
    MissingKind,
    #[error("`{0}` is not a catalog kind")]
    UnknownKind(String),
    #[error("`{0}` is not a reference like `kind:namespace/name`")]
    Malformed(String),
}

/// Parses `[kind:][namespace/]name`, lowercasing every part. The kind defaults to
/// `default_kind` (an error when `None`), the namespace to `default_namespace`.
pub fn parse_ref(
    raw: &str,
    default_kind: Option<EntityKind>,
    default_namespace: &str,
) -> Result<EntityRef, RefError> {
    let s = raw.trim();
    if s.is_empty() {
        return Err(RefError::Empty);
    }
    let malformed = || RefError::Malformed(s.to_string());
    let (kind, rest) = match s.split_once(':') {
        Some((k, rest)) => {
            if k.is_empty() || rest.contains(':') {
                return Err(malformed());
            }
            (k.parse::<EntityKind>()?, rest)
        }
        None => (default_kind.ok_or(RefError::MissingKind)?, s),
    };
    let (namespace, name) = match rest.split_once('/') {
        Some((ns, name)) => (ns, name),
        None => (default_namespace, rest),
    };
    if !is_valid_name(namespace) || !is_valid_name(name) {
        return Err(malformed());
    }
    Ok(EntityRef {
        kind,
        namespace: namespace.to_ascii_lowercase(),
        name: name.to_ascii_lowercase(),
    })
}

/// Backstage's rule for names and namespaces: runs of ASCII letters and digits joined by
/// single `-`, `_` or `.`, at most 63 characters (`^[A-Za-z0-9]+([-_.][A-Za-z0-9]+)*$`).
pub fn is_valid_name(s: &str) -> bool {
    let separator = |c: char| matches!(c, '-' | '_' | '.');
    (1..=63).contains(&s.len())
        && s.chars().all(|c| c.is_ascii_alphanumeric() || separator(c))
        && !s.starts_with(separator)
        && !s.ends_with(separator)
        && !s
            .as_bytes()
            .windows(2)
            .any(|w| separator(w[0] as char) && separator(w[1] as char))
}

/// The kind a relation field implies when its value names none (Backstage's defaults).
/// `dependsOn` has none: its values must name a kind.
pub fn field_default_kind(field: &str) -> Option<EntityKind> {
    Some(match field {
        "owner" => EntityKind::Group,
        "system" => EntityKind::System,
        "domain" => EntityKind::Domain,
        "providesApis" | "consumesApis" => EntityKind::Api,
        "memberOf" | "parent" | "children" => EntityKind::Group,
        "subcomponentOf" => EntityKind::Component,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(kind: EntityKind, ns: &str, name: &str) -> EntityRef {
        EntityRef {
            kind,
            namespace: ns.into(),
            name: name.into(),
        }
    }

    fn field(field: &str, raw: &str) -> Result<EntityRef, RefError> {
        parse_ref(raw, field_default_kind(field), "default")
    }

    #[test]
    fn normalisation_table() {
        use EntityKind::*;
        let cases = [
            (
                "owner",
                "payments-team",
                r(Group, "default", "payments-team"),
            ),
            ("owner", "user:jane", r(User, "default", "jane")),
            (
                "owner",
                "Group:Default/Payments-Team",
                r(Group, "default", "payments-team"),
            ),
            ("system", "payments", r(System, "default", "payments")),
            ("system", "ops/db", r(System, "ops", "db")),
            ("domain", "commerce", r(Domain, "default", "commerce")),
            (
                "providesApis",
                "payments-api",
                r(Api, "default", "payments-api"),
            ),
            (
                "consumesApis",
                "notifications-api",
                r(Api, "default", "notifications-api"),
            ),
            (
                "memberOf",
                "platform-team",
                r(Group, "default", "platform-team"),
            ),
            ("parent", "engineering", r(Group, "default", "engineering")),
            (
                "children",
                "payments-team",
                r(Group, "default", "payments-team"),
            ),
            (
                "subcomponentOf",
                "ledger",
                r(Component, "default", "ledger"),
            ),
            (
                "dependsOn",
                "resource:postgres-payments",
                r(Resource, "default", "postgres-payments"),
            ),
            (
                "dependsOn",
                "Component:Billing/Ledger",
                r(Component, "billing", "ledger"),
            ),
        ];
        for (f, raw, want) in cases {
            assert_eq!(field(f, raw), Ok(want), "{f}: {raw}");
        }
        assert_eq!(field_default_kind("dependsOn"), None);
        assert_eq!(field_default_kind("unknownField"), None);
    }

    #[test]
    fn invalid_refs() {
        assert_eq!(field("owner", ""), Err(RefError::Empty));
        assert_eq!(field("owner", "   "), Err(RefError::Empty));
        assert_eq!(field("dependsOn", "payments"), Err(RefError::MissingKind));
        assert!(
            matches!(field("owner", "widget:x"), Err(RefError::UnknownKind(k)) if k == "widget")
        );
        for bad in [
            "a:b:c",
            "a/b/c",
            "group:",
            ":x",
            "group:ns/",
            "group:/x",
            "a b",
        ] {
            assert!(
                matches!(field("owner", bad), Err(RefError::Malformed(_))),
                "{bad}: {:?}",
                field("owner", bad)
            );
        }
    }

    #[test]
    fn backstage_name_rule() {
        let longest = "a".repeat(63);
        for ok in ["payment-service", "a", "a.b_c-d", "A1", longest.as_str()] {
            assert!(is_valid_name(ok), "{ok}");
        }
        let too_long = "a".repeat(64);
        for bad in [
            "",
            ".",
            "..",
            "-a",
            "a-",
            "a..b",
            "a--b",
            "a/b",
            "a b",
            "é",
            too_long.as_str(),
        ] {
            assert!(!is_valid_name(bad), "{bad}");
        }
        for bad in ["component:..", "component:a-/b"] {
            assert!(
                matches!(parse_ref(bad, None, "default"), Err(RefError::Malformed(_))),
                "{bad}"
            );
        }
    }

    #[test]
    fn display_round_trips() {
        let x = r(EntityKind::Api, "default", "payments-api");
        assert_eq!(x.to_string(), "api:default/payments-api");
        assert_eq!(x.to_string().parse::<EntityRef>(), Ok(x));
        assert!(
            "payments-api".parse::<EntityRef>().is_err(),
            "full form needs a kind"
        );
    }

    #[test]
    fn kinds_from_documents() {
        assert_eq!(EntityKind::from_kind_field("API"), Some(EntityKind::Api));
        assert_eq!(
            EntityKind::from_kind_field("Component"),
            Some(EntityKind::Component)
        );
        assert_eq!(EntityKind::from_kind_field("Location"), None);
        assert_eq!(EntityKind::from_kind_field("Template"), None);
        assert_eq!("API".parse::<EntityKind>(), Ok(EntityKind::Api));
        assert_eq!(EntityKind::Group.to_string(), "group");
    }
}
