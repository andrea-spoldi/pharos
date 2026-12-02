//! Relations between entities, computed in both directions.

use super::entity::Entity;
use super::refs::EntityRef;
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RelationType {
    OwnedBy,
    OwnerOf,
    PartOf,
    HasPart,
    DependsOn,
    DependencyOf,
    ProvidesApi,
    ApiProvidedBy,
    ConsumesApi,
    ApiConsumedBy,
    MemberOf,
    HasMember,
    ChildOf,
    ParentOf,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize)]
pub struct Relation {
    pub source: EntityRef,
    #[serde(rename = "type")]
    pub kind: RelationType,
    pub target: EntityRef,
}

/// The relation a spec field states, and its inverse.
fn pair(field: &str) -> Option<(RelationType, RelationType)> {
    use RelationType::*;
    Some(match field {
        "owner" => (OwnedBy, OwnerOf),
        "system" | "domain" | "subcomponentOf" => (PartOf, HasPart),
        "dependsOn" => (DependsOn, DependencyOf),
        "providesApis" => (ProvidesApi, ApiProvidedBy),
        "consumesApis" => (ConsumesApi, ApiConsumedBy),
        "memberOf" => (MemberOf, HasMember),
        "parent" => (ChildOf, ParentOf),
        "children" => (ParentOf, ChildOf),
        _ => return None,
    })
}

/// Both directions of every relation an entity states, including to targets that are not
/// in the catalog. References that do not parse are left out (lint reports them).
pub(crate) fn compute_relations(entities: &[Entity]) -> Vec<Relation> {
    let mut out = BTreeSet::new();
    for e in entities {
        for raw in &e.refs {
            let (Some((fwd, inv)), Ok(target)) =
                (pair(raw.field), raw.resolve(&e.entity_ref.namespace))
            else {
                continue;
            };
            out.insert(Relation {
                source: e.entity_ref.clone(),
                kind: fwd,
                target: target.clone(),
            });
            out.insert(Relation {
                source: target,
                kind: inv,
                target: e.entity_ref.clone(),
            });
        }
    }
    out.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::entity::test_entity;

    fn rel(source: &str, kind: RelationType, target: &str) -> Relation {
        Relation {
            source: source.parse().unwrap(),
            kind,
            target: target.parse().unwrap(),
        }
    }

    #[test]
    fn relations_both_ways() {
        let c = test_entity(
            "component:payment-service",
            &[
                ("owner", "payments-team"),
                ("system", "payments"),
                ("dependsOn", "resource:db"),
                ("providesApis", "payments-api"),
                ("consumesApis", "ledger-api"),
            ],
        );
        let got = compute_relations(&[c]);
        use RelationType::*;
        let want = [
            rel("component:payment-service", OwnedBy, "group:payments-team"),
            rel("group:payments-team", OwnerOf, "component:payment-service"),
            rel("component:payment-service", PartOf, "system:payments"),
            rel("system:payments", HasPart, "component:payment-service"),
            rel("component:payment-service", DependsOn, "resource:db"),
            rel("resource:db", DependencyOf, "component:payment-service"),
            rel("component:payment-service", ProvidesApi, "api:payments-api"),
            rel(
                "api:payments-api",
                ApiProvidedBy,
                "component:payment-service",
            ),
            rel("component:payment-service", ConsumesApi, "api:ledger-api"),
            rel("api:ledger-api", ApiConsumedBy, "component:payment-service"),
        ];
        for w in &want {
            assert!(got.contains(w), "missing {w:?}");
        }
        assert_eq!(got.len(), want.len());
    }

    #[test]
    fn domain_and_subcomponent_are_part_of() {
        let s = test_entity("system:payments", &[("domain", "commerce")]);
        let c = test_entity("component:ledger-db", &[("subcomponentOf", "ledger")]);
        let got = compute_relations(&[s, c]);
        assert!(got.contains(&rel(
            "system:payments",
            RelationType::PartOf,
            "domain:commerce"
        )));
        assert!(got.contains(&rel(
            "component:ledger",
            RelationType::HasPart,
            "component:ledger-db"
        )));
    }

    #[test]
    fn group_parent_children_and_members() {
        let g = test_entity(
            "group:payments-team",
            &[("parent", "engineering"), ("children", "payments-oncall")],
        );
        let u = test_entity("user:jane", &[("memberOf", "payments-team")]);
        let got = compute_relations(&[g, u]);
        use RelationType::*;
        for w in [
            rel("group:payments-team", ChildOf, "group:engineering"),
            rel("group:engineering", ParentOf, "group:payments-team"),
            rel("group:payments-team", ParentOf, "group:payments-oncall"),
            rel("group:payments-oncall", ChildOf, "group:payments-team"),
            rel("user:jane", MemberOf, "group:payments-team"),
            rel("group:payments-team", HasMember, "user:jane"),
        ] {
            assert!(got.contains(&w), "missing {w:?}");
        }
    }

    #[test]
    fn dangling_target_still_related_and_bad_refs_skipped() {
        let c = test_entity(
            "component:a",
            &[("owner", "nobody"), ("dependsOn", "no-kind")],
        );
        let got = compute_relations(&[c]);
        assert_eq!(got.len(), 2, "{got:?}");
    }

    #[test]
    fn duplicates_removed() {
        let g = test_entity("group:a", &[("children", "b")]);
        let b = test_entity("group:b", &[("parent", "a")]);
        let got = compute_relations(&[g, b]);
        assert_eq!(got.len(), 2, "{got:?}");
    }
}
