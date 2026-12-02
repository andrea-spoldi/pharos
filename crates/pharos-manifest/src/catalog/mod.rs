//! The software catalog: Backstage entity descriptors read from the platform repo.

mod entity;
mod lint;
mod refs;
mod relations;

pub(crate) use entity::read_file;
pub use entity::{API_VERSIONS, Catalog, Entity, EntityLink, MAX_FILE_BYTES, RawRef};
pub use lint::MAX_ENTITIES;
pub(crate) use lint::lint_catalog;
pub use refs::{EntityKind, EntityRef, RefError, field_default_kind, is_valid_name, parse_ref};
pub use relations::{Relation, RelationType};
