use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use duan_catalog::{PackageError, PackageMetadata};

#[test]
fn metadata_deserializes_minimal_duan_catalog_toml() {
    let metadata = PackageMetadata::from_toml_str(
        r#"
[duan.package]
id = "examples-motion"
version = "0.1.0"
name = "Example Motion Components"

[duan.rust]
crate = "examples-motion"

[provides.components]
"examples-motion/position-2" = "schemas/components/position-2.json"
"examples-motion/velocity-2" = "schemas/components/velocity-2.json"
"#,
    )
    .expect("deserialize package metadata");

    assert_eq!(metadata.package_id(), "examples-motion");
    assert_eq!(metadata.package_version(), "0.1.0");
    assert_eq!(metadata.package_name(), "Example Motion Components");
    assert_eq!(metadata.rust_crate(), "examples-motion");
    assert_eq!(metadata.rust_entry(), None);
    assert_eq!(metadata.provides_components_count(), 2);
}

#[test]
fn metadata_deserializes_rust_entry() {
    let metadata = PackageMetadata::from_toml_str(
        r#"
[duan.package]
id = "examples-motion"
version = "0.1.0"
name = "Example Motion Components"

[duan.rust]
crate = "examples-motion"
entry = "examples_motion::install"
"#,
    )
    .expect("deserialize package metadata");

    assert_eq!(metadata.rust_entry(), Some("examples_motion::install"));
}

#[test]
fn metadata_loads_from_package_file_path() {
    let package_dir = TempPackageDir::new();
    write_free_fall_body_cache(package_dir.path());
    let package_path = package_dir.path().join("duan.toml");

    let metadata = PackageMetadata::load_from_path(&package_path).expect("load metadata");

    assert_eq!(metadata.package_id(), "example-freefall-physics");
    assert_eq!(metadata.rust_crate(), "example-freefall-physics");
    assert_eq!(metadata.provides_components_count(), 4);
}

#[test]
fn metadata_loads_duan_catalog_toml_from_directory() {
    let package_dir = TempPackageDir::new();
    write_free_fall_body_cache(package_dir.path());

    let metadata = PackageMetadata::load_from_path(package_dir.path()).expect("load metadata");

    assert_eq!(metadata.package_id(), "example-freefall-physics");
    assert_eq!(metadata.provides_components_count(), 4);
}

#[test]
fn metadata_read_error_exposes_io_source() {
    let package_dir = TempPackageDir::new();
    let error = PackageMetadata::load_from_path(package_dir.path())
        .expect_err("missing metadata should be rejected");

    assert!(matches!(error, PackageError::ReadMetadata { .. }));
    let source = std::error::Error::source(&error).expect("read metadata source");
    let io_error = source
        .downcast_ref::<std::io::Error>()
        .expect("source should be io error");
    assert_eq!(io_error.kind(), std::io::ErrorKind::NotFound);
}

#[test]
fn metadata_parse_error_exposes_toml_source() {
    let error = PackageMetadata::from_toml_str("[duan.package")
        .expect_err("invalid metadata toml should be rejected");

    assert!(matches!(error, PackageError::ParseMetadata(_)));
    let source = std::error::Error::source(&error).expect("parse metadata source");
    assert!(
        source.downcast_ref::<toml::de::Error>().is_some(),
        "source should be toml parse error"
    );
}

#[test]
fn metadata_validates_schema_files_for_all_provides_groups() {
    let package_dir = TempPackageDir::new();
    write_package(
        package_dir.path(),
        r#"
[duan.package]
id = "demo-package"
version = "0.1.0"
name = "Demo Package"

[duan.rust]
crate = "demo-package"

[provides.components]
"demo-package/component" = "schemas/component.json"

[provides.domains]
"demo-package/domain" = "schemas/domain.json"

[provides.entities]
"demo-package/entity" = "schemas/entity.json"

[provides.events]
"demo-package/event" = "schemas/event.json"

[provides.reactions]
"demo-package/reaction" = "schemas/reaction.json"

[provides.observers]
"demo-package/observer" = "schemas/observer.json"
"#,
    );

    write_schema(
        package_dir.path(),
        "schemas/component.json",
        "demo-package/component",
        "component",
    );
    write_schema(
        package_dir.path(),
        "schemas/domain.json",
        "demo-package/domain",
        "domain",
    );
    write_schema(
        package_dir.path(),
        "schemas/entity.json",
        "demo-package/entity",
        "entity",
    );
    write_schema(
        package_dir.path(),
        "schemas/event.json",
        "demo-package/event",
        "event",
    );
    write_schema(
        package_dir.path(),
        "schemas/reaction.json",
        "demo-package/reaction",
        "reaction",
    );
    write_schema(
        package_dir.path(),
        "schemas/observer.json",
        "demo-package/observer",
        "observer",
    );

    let metadata = PackageMetadata::load_from_path(package_dir.path()).expect("load metadata");

    metadata
        .validate_schema_files(package_dir.path())
        .expect("schema files should validate");
}

#[test]
fn metadata_rejects_schema_path_traversal() {
    let package_dir = TempPackageDir::new();
    write_package(
        package_dir.path(),
        r#"
[duan.package]
id = "demo-package"
version = "0.1.0"
name = "Demo Package"

[duan.rust]
crate = "demo-package"

[provides.components]
"demo-package/component" = "../component.json"
"#,
    );

    let metadata = PackageMetadata::load_from_path(package_dir.path()).expect("load metadata");
    let error = metadata
        .validate_schema_files(package_dir.path())
        .expect_err("schema path should be rejected");

    assert!(matches!(
        error,
        PackageError::InvalidSchemaPath {
            ref item_id,
            ref schema_path,
        } if item_id == "demo-package/component" && schema_path == "../component.json"
    ));
    assert!(error.to_string().contains("demo-package/component"));
    assert!(error.to_string().contains("../component.json"));
}

#[test]
fn metadata_rejects_missing_schema_file() {
    let package_dir = TempPackageDir::new();
    write_package(
        package_dir.path(),
        r#"
[duan.package]
id = "demo-package"
version = "0.1.0"
name = "Demo Package"

[duan.rust]
crate = "demo-package"

[provides.components]
"demo-package/component" = "schemas/missing.json"
"#,
    );

    let metadata = PackageMetadata::load_from_path(package_dir.path()).expect("load metadata");
    let error = metadata
        .validate_schema_files(package_dir.path())
        .expect_err("missing schema should be rejected");

    assert!(matches!(
        error,
        PackageError::ReadSchema {
            ref item_id,
            ref schema_path,
            ..
        } if item_id == "demo-package/component" && schema_path == "schemas/missing.json"
    ));
    let source = std::error::Error::source(&error).expect("read schema source");
    let io_error = source
        .downcast_ref::<std::io::Error>()
        .expect("source should be io error");
    assert_eq!(io_error.kind(), std::io::ErrorKind::NotFound);
}

#[test]
fn metadata_rejects_invalid_schema_json_with_parse_source() {
    let package_dir = TempPackageDir::new();
    write_package(
        package_dir.path(),
        r#"
[duan.package]
id = "demo-package"
version = "0.1.0"
name = "Demo Package"

[duan.rust]
crate = "demo-package"

[provides.components]
"demo-package/component" = "schemas/component.json"
"#,
    );
    let schema_path = package_dir.path().join("schemas/component.json");
    std::fs::create_dir_all(schema_path.parent().expect("schema parent"))
        .expect("create schema dir");
    std::fs::write(&schema_path, "{").expect("write invalid schema");

    let metadata = PackageMetadata::load_from_path(package_dir.path()).expect("load metadata");
    let error = metadata
        .validate_schema_files(package_dir.path())
        .expect_err("invalid schema json should be rejected");

    assert!(matches!(
        error,
        PackageError::ParseSchema {
            ref item_id,
            ref schema_path,
            ..
        } if item_id == "demo-package/component" && schema_path == "schemas/component.json"
    ));
    let source = std::error::Error::source(&error).expect("parse schema source");
    assert!(
        source.downcast_ref::<serde_json::Error>().is_some(),
        "source should be serde_json error"
    );
}

#[test]
fn metadata_rejects_schema_id_mismatch() {
    let package_dir = TempPackageDir::new();
    write_package(
        package_dir.path(),
        r#"
[duan.package]
id = "demo-package"
version = "0.1.0"
name = "Demo Package"

[duan.rust]
crate = "demo-package"

[provides.components]
"demo-package/component" = "schemas/component.json"
"#,
    );
    write_schema(
        package_dir.path(),
        "schemas/component.json",
        "demo-package/other",
        "component",
    );

    let metadata = PackageMetadata::load_from_path(package_dir.path()).expect("load metadata");
    let error = metadata
        .validate_schema_files(package_dir.path())
        .expect_err("id mismatch should be rejected");

    assert!(matches!(
        error,
        PackageError::SchemaIdMismatch {
            item_id,
            schema_path,
            actual_id,
        } if item_id == "demo-package/component"
            && schema_path == "schemas/component.json"
            && actual_id == "demo-package/other"
    ));
}

#[test]
fn metadata_rejects_schema_kind_mismatch() {
    let package_dir = TempPackageDir::new();
    write_package(
        package_dir.path(),
        r#"
[duan.package]
id = "demo-package"
version = "0.1.0"
name = "Demo Package"

[duan.rust]
crate = "demo-package"

[provides.components]
"demo-package/component" = "schemas/component.json"
"#,
    );
    write_schema(
        package_dir.path(),
        "schemas/component.json",
        "demo-package/component",
        "entity",
    );

    let metadata = PackageMetadata::load_from_path(package_dir.path()).expect("load metadata");
    let error = metadata
        .validate_schema_files(package_dir.path())
        .expect_err("kind mismatch should be rejected");

    assert!(matches!(
        error,
        PackageError::SchemaKindMismatch {
            item_id,
            schema_path,
            expected_kind: "component",
            actual_kind,
        } if item_id == "demo-package/component"
            && schema_path == "schemas/component.json"
            && actual_kind == "entity"
    ));
}

fn write_package(package_dir: &std::path::Path, source: &str) {
    std::fs::write(package_dir.join("duan.toml"), source).expect("write package metadata");
}

fn write_free_fall_body_cache(package_dir: &std::path::Path) {
    write_package(
        package_dir,
        r#"
[duan.package]
id = "example-freefall-physics"
version = "0.1.0"
name = "Free Fall Body"

[duan.rust]
crate = "example-freefall-physics"

[provides.components]
"example-freefall-physics/position-2" = "schemas/position-2.json"
"example-freefall-physics/velocity-2" = "schemas/velocity-2.json"
"example-freefall-physics/static-body" = "schemas/static-body.json"
"example-freefall-physics/collider" = "schemas/collider.json"
"#,
    );
}

fn write_schema(package_dir: &std::path::Path, relative_path: &str, id: &str, kind: &str) {
    let path = package_dir.join(relative_path);
    std::fs::create_dir_all(path.parent().expect("schema parent")).expect("create schema dir");
    std::fs::write(
        path,
        format!(
            r#"{{
  "id": "{id}",
  "kind": "{kind}",
  "fields": {{
    "value": {{
      "type": "float"
    }}
  }}
}}"#
        ),
    )
    .expect("write schema");
}

struct TempPackageDir {
    path: PathBuf,
}

impl TempPackageDir {
    fn new() -> Self {
        static NEXT_ID: AtomicUsize = AtomicUsize::new(0);

        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time")
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "duan-catalog-metadata-test-{}-{nanos}-{id}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).expect("create temp package dir");

        Self { path }
    }

    fn path(&self) -> &std::path::Path {
        &self.path
    }
}

impl Drop for TempPackageDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}
