pub mod assembly;
pub mod error;
pub mod factory;
pub mod id;
pub mod metadata;
pub mod package;
pub mod projection;
pub mod registry;
pub mod schema;

pub use crate::scenario::Value;
pub use assembly::{AssemblyFactoryBinding, AssemblyFactoryKind, AssemblyPlan, AssemblyStep};
pub use error::{PackageError, PackageResult};
pub use factory::{
    DomainFactory, EntityFactory, FactoryRegistry, ObserverFactory, ReactionFactory,
    ScenarioComponent,
};
pub use id::{ItemId, PackageId, VersionReqText};
pub use metadata::{PackageMetadata, ProvidesMetadata, PACKAGE_METADATA_FILE};
pub use package::{
    CatalogItem, ComponentDescriptor, EntityDescriptor, EventDescriptor, ItemDisplayMetadata,
    Package, PackageBuilder, PackageDependency, PackageItem, PackageItemKind,
    PackageItemRegistration, RegistrationDescriptor,
};
pub use projection::{
    ComponentProjector, EventProjector, EventSink, ProjectValue, ProjectionRegistration,
    ProjectionRegistry,
};
pub use registry::Registry;
pub use schema::{
    DisplayMetadata, FieldSchema, PrimitiveKind, PrimitiveValue, Range, Schema, Unit,
};

#[macro_export]
macro_rules! submit_item {
    ($item:path) => {
        $crate::packages::__inventory::submit! {
            $crate::packages::PackageItemRegistration::new(env!("CARGO_PKG_NAME"), $item)
        }
    };
}

#[macro_export]
macro_rules! collect_package {
    () => {
        $crate::packages::Package::collect(
            $crate::packages::PackageId::new(env!("CARGO_PKG_NAME"))
                .expect("Cargo package name is a valid DUAN package id"),
        )
    };
}

pub use inventory as __inventory;

pub use crate::{collect_package, submit_item};
