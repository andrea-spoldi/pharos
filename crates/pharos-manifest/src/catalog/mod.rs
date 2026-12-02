//! The software catalog: Backstage entity descriptors read from the platform repo.

mod refs;

pub use refs::{EntityKind, EntityRef, RefError, field_default_kind, parse_ref};
