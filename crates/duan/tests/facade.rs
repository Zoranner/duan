use duan::{catalog, Component, Event, World};

#[derive(Component, Clone, Default)]
#[component(id = "facade-position", kind = "reality")]
struct FacadePosition {
    _x: f64,
}

#[derive(Event)]
#[event(id = "facade-started")]
struct FacadeStarted;

#[test]
fn facade_exposes_runtime_catalog_and_authoring_macros() {
    let _world = World::builder().build();

    let package = catalog::collect_package!();
    let item_ids: Vec<_> = package
        .items()
        .iter()
        .map(|item| item.id().as_str().to_owned())
        .collect();

    assert!(item_ids.contains(&"duan/facade-position".to_owned()));
    assert!(item_ids.contains(&"duan/facade-started".to_owned()));
    assert_eq!(FacadeStarted.event_name(), "duan/facade-started");
    assert!(matches!(
        FacadePosition::catalog_item(),
        catalog::PackageItemKind::Component(_)
    ));
}
