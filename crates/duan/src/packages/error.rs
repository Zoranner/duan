use std::fmt;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use crate::packages::{ItemId, PackageId};

pub type PackageResult<T> = Result<T, PackageError>;

#[derive(Clone, Debug)]
pub enum PackageError {
    InvalidId(String),
    InvalidVersionReq(String),
    ReadMetadata {
        path: PathBuf,
        source: Arc<io::Error>,
    },
    ParseMetadata(Arc<toml::de::Error>),
    InvalidSchemaPath {
        item_id: String,
        schema_path: String,
    },
    ReadSchema {
        item_id: String,
        schema_path: String,
        path: PathBuf,
        source: Arc<io::Error>,
    },
    ParseSchema {
        item_id: String,
        schema_path: String,
        source: Arc<serde_json::Error>,
    },
    MissingSchemaField {
        item_id: String,
        schema_path: String,
        field: &'static str,
    },
    SchemaIdMismatch {
        item_id: String,
        schema_path: String,
        actual_id: String,
    },
    SchemaKindMismatch {
        item_id: String,
        schema_path: String,
        expected_kind: &'static str,
        actual_kind: String,
    },
    DuplicatePackage(PackageId),
    DuplicateItem(ItemId),
    DuplicateFactory(ItemId),
    MissingItem {
        location: String,
        item_id: ItemId,
    },
    UnexpectedItemKind {
        location: String,
        item_id: ItemId,
        expected_kind: &'static str,
    },
    UnsupportedComponentOverride {
        entity_id: String,
        entity_type: ItemId,
        component_id: ItemId,
    },
    MissingFactory {
        location: String,
        item_id: ItemId,
        expected_kind: &'static str,
    },
    InvalidScenarioValue {
        location: String,
        expected: &'static str,
    },
}

impl PackageError {
    pub fn duplicate_item_id(&self) -> Option<&ItemId> {
        match self {
            Self::DuplicateItem(id) => Some(id),
            _ => None,
        }
    }
}

impl PartialEq for PackageError {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::InvalidId(left), Self::InvalidId(right)) => left == right,
            (Self::InvalidVersionReq(left), Self::InvalidVersionReq(right)) => left == right,
            (
                Self::ReadMetadata {
                    path: left_path,
                    source: left_source,
                },
                Self::ReadMetadata {
                    path: right_path,
                    source: right_source,
                },
            ) => left_path == right_path && io_errors_eq(left_source, right_source),
            (Self::ParseMetadata(left), Self::ParseMetadata(right)) => {
                left.to_string() == right.to_string()
            }
            (
                Self::InvalidSchemaPath {
                    item_id: left_item_id,
                    schema_path: left_schema_path,
                },
                Self::InvalidSchemaPath {
                    item_id: right_item_id,
                    schema_path: right_schema_path,
                },
            ) => left_item_id == right_item_id && left_schema_path == right_schema_path,
            (
                Self::ReadSchema {
                    item_id: left_item_id,
                    schema_path: left_schema_path,
                    path: left_path,
                    source: left_source,
                },
                Self::ReadSchema {
                    item_id: right_item_id,
                    schema_path: right_schema_path,
                    path: right_path,
                    source: right_source,
                },
            ) => {
                left_item_id == right_item_id
                    && left_schema_path == right_schema_path
                    && left_path == right_path
                    && io_errors_eq(left_source, right_source)
            }
            (
                Self::ParseSchema {
                    item_id: left_item_id,
                    schema_path: left_schema_path,
                    source: left_source,
                },
                Self::ParseSchema {
                    item_id: right_item_id,
                    schema_path: right_schema_path,
                    source: right_source,
                },
            ) => {
                left_item_id == right_item_id
                    && left_schema_path == right_schema_path
                    && left_source.to_string() == right_source.to_string()
            }
            (
                Self::MissingSchemaField {
                    item_id: left_item_id,
                    schema_path: left_schema_path,
                    field: left_field,
                },
                Self::MissingSchemaField {
                    item_id: right_item_id,
                    schema_path: right_schema_path,
                    field: right_field,
                },
            ) => {
                left_item_id == right_item_id
                    && left_schema_path == right_schema_path
                    && left_field == right_field
            }
            (
                Self::SchemaIdMismatch {
                    item_id: left_item_id,
                    schema_path: left_schema_path,
                    actual_id: left_actual_id,
                },
                Self::SchemaIdMismatch {
                    item_id: right_item_id,
                    schema_path: right_schema_path,
                    actual_id: right_actual_id,
                },
            ) => {
                left_item_id == right_item_id
                    && left_schema_path == right_schema_path
                    && left_actual_id == right_actual_id
            }
            (
                Self::SchemaKindMismatch {
                    item_id: left_item_id,
                    schema_path: left_schema_path,
                    expected_kind: left_expected_kind,
                    actual_kind: left_actual_kind,
                },
                Self::SchemaKindMismatch {
                    item_id: right_item_id,
                    schema_path: right_schema_path,
                    expected_kind: right_expected_kind,
                    actual_kind: right_actual_kind,
                },
            ) => {
                left_item_id == right_item_id
                    && left_schema_path == right_schema_path
                    && left_expected_kind == right_expected_kind
                    && left_actual_kind == right_actual_kind
            }
            (Self::DuplicatePackage(left), Self::DuplicatePackage(right)) => left == right,
            (Self::DuplicateItem(left), Self::DuplicateItem(right)) => left == right,
            (Self::DuplicateFactory(left), Self::DuplicateFactory(right)) => left == right,
            (
                Self::MissingItem {
                    location: left_location,
                    item_id: left_item_id,
                },
                Self::MissingItem {
                    location: right_location,
                    item_id: right_item_id,
                },
            ) => left_location == right_location && left_item_id == right_item_id,
            (
                Self::UnexpectedItemKind {
                    location: left_location,
                    item_id: left_item_id,
                    expected_kind: left_expected_kind,
                },
                Self::UnexpectedItemKind {
                    location: right_location,
                    item_id: right_item_id,
                    expected_kind: right_expected_kind,
                },
            ) => {
                left_location == right_location
                    && left_item_id == right_item_id
                    && left_expected_kind == right_expected_kind
            }
            (
                Self::UnsupportedComponentOverride {
                    entity_id: left_entity_id,
                    entity_type: left_entity_type,
                    component_id: left_component_id,
                },
                Self::UnsupportedComponentOverride {
                    entity_id: right_entity_id,
                    entity_type: right_entity_type,
                    component_id: right_component_id,
                },
            ) => {
                left_entity_id == right_entity_id
                    && left_entity_type == right_entity_type
                    && left_component_id == right_component_id
            }
            (
                Self::MissingFactory {
                    location: left_location,
                    item_id: left_item_id,
                    expected_kind: left_expected_kind,
                },
                Self::MissingFactory {
                    location: right_location,
                    item_id: right_item_id,
                    expected_kind: right_expected_kind,
                },
            ) => {
                left_location == right_location
                    && left_item_id == right_item_id
                    && left_expected_kind == right_expected_kind
            }
            (
                Self::InvalidScenarioValue {
                    location: left_location,
                    expected: left_expected,
                },
                Self::InvalidScenarioValue {
                    location: right_location,
                    expected: right_expected,
                },
            ) => left_location == right_location && left_expected == right_expected,
            _ => false,
        }
    }
}

impl Eq for PackageError {}

fn io_errors_eq(left: &io::Error, right: &io::Error) -> bool {
    left.kind() == right.kind() && left.to_string() == right.to_string()
}

impl fmt::Display for PackageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidId(value) => write!(f, "invalid DUAN id `{value}`"),
            Self::InvalidVersionReq(value) => write!(f, "invalid version requirement `{value}`"),
            Self::ReadMetadata { path, source } => {
                write!(
                    f,
                    "failed to read package metadata `{}`: {source}",
                    path.display()
                )
            }
            Self::ParseMetadata(source) => write!(f, "failed to parse package metadata: {source}"),
            Self::InvalidSchemaPath {
                item_id,
                schema_path,
            } => write!(
                f,
                "invalid schema path `{schema_path}` for package item `{item_id}`"
            ),
            Self::ReadSchema {
                item_id,
                schema_path,
                path,
                source,
            } => write!(
                f,
                "failed to read schema `{schema_path}` for package item `{item_id}` at `{}`: {source}",
                path.display()
            ),
            Self::ParseSchema {
                item_id,
                schema_path,
                source,
            } => write!(
                f,
                "failed to parse schema `{schema_path}` for package item `{item_id}`: {source}"
            ),
            Self::MissingSchemaField {
                item_id,
                schema_path,
                field,
            } => write!(
                f,
                "schema `{schema_path}` for package item `{item_id}` is missing `{field}`"
            ),
            Self::SchemaIdMismatch {
                item_id,
                schema_path,
                actual_id,
            } => write!(
                f,
                "schema `{schema_path}` for package item `{item_id}` declares id `{actual_id}`"
            ),
            Self::SchemaKindMismatch {
                item_id,
                schema_path,
                expected_kind,
                actual_kind,
            } => write!(
                f,
                "schema `{schema_path}` for package item `{item_id}` declares kind `{actual_kind}`, expected `{expected_kind}`"
            ),
            Self::DuplicatePackage(id) => write!(f, "duplicate package `{id}`"),
            Self::DuplicateItem(id) => write!(f, "duplicate package item `{id}`"),
            Self::DuplicateFactory(id) => write!(f, "duplicate factory `{id}`"),
            Self::MissingItem { location, item_id } => {
                write!(f, "missing package item `{item_id}` at {location}")
            }
            Self::UnexpectedItemKind {
                location,
                item_id,
                expected_kind,
            } => write!(
                f,
                "package item `{item_id}` at {location} is not a {expected_kind}"
            ),
            Self::UnsupportedComponentOverride {
                entity_id,
                entity_type,
                component_id,
            } => write!(
                f,
                "entity `{entity_id}` of type `{entity_type}` does not support component override `{component_id}`"
            ),
            Self::MissingFactory {
                location,
                item_id,
                expected_kind,
            } => write!(
                f,
                "missing {expected_kind} factory `{item_id}` at {location}"
            ),
            Self::InvalidScenarioValue { location, expected } => {
                write!(f, "invalid scenario value at {location}, expected {expected}")
            }
        }
    }
}

impl std::error::Error for PackageError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::ReadMetadata { source, .. } => Some(source.as_ref()),
            Self::ParseMetadata(source) => Some(source.as_ref()),
            Self::ReadSchema { source, .. } => Some(source.as_ref()),
            Self::ParseSchema { source, .. } => Some(source.as_ref()),
            _ => None,
        }
    }
}
