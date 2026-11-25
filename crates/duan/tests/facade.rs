use duan::{Component, Event};

#[derive(Component, Clone, Default)]
#[component(id = "facade-position", kind = "reality")]
struct FacadePosition {
    _x: f64,
}

#[derive(Event)]
#[event(id = "facade-started")]
struct FacadeStarted;

#[test]
fn facade_root_exposes_runtime_catalog_and_authoring_macros() {
    let _world = duan::World::builder().build();

    let package = duan::packages::collect_package!();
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
        duan::packages::PackageItemKind::Component(_)
    ));
}

#[test]
fn facade_supports_explicit_imports_without_prelude() {
    use duan::{packages, Component as ComponentTrait, Event as EventTrait, World};

    fn assert_component<T: ComponentTrait>() {}
    fn assert_event<T: EventTrait>() {}

    let _world = World::new();

    assert_component::<FacadePosition>();
    assert_event::<FacadeStarted>();
    assert_eq!(FacadeStarted.event_name(), "duan/facade-started");
    assert!(matches!(
        FacadePosition::catalog_item(),
        packages::PackageItemKind::Component(_)
    ));
}
