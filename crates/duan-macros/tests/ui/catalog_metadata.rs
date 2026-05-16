use duan_macros::{domain, reaction, Component, Event};

#[derive(Component, Clone, Default)]
#[component(id = "position", kind = "reality", label = "Position")]
pub struct Position {
    x: f64,
}

#[derive(Component, Clone, Default)]
#[component(id = "velocity", kind = "intent")]
pub struct Velocity {
    x: f64,
}

#[derive(Event)]
#[event(id = "collision", label = "Collision")]
pub struct Collision;

pub struct GravityDomain;

#[domain(
    id = "gravity",
    label = "Gravity",
    reads(Velocity),
    writes(Position),
)]
impl duan::Domain for GravityDomain {
    fn compute(&mut self, _ctx: &mut duan::DomainContext<Self>, _delta_time: f64) {}
}

pub struct MotionDomain;

#[domain(
    id = "motion",
    label = "Motion",
    reads(Position, Velocity),
    writes(Position),
    after(GravityDomain),
)]
impl duan::Domain for MotionDomain {
    fn compute(&mut self, _ctx: &mut duan::DomainContext<Self>, _delta_time: f64) {}
}

pub struct BounceReaction;

#[reaction(id = "bounce", label = "Bounce", event = Collision)]
impl duan::Reaction<Collision> for BounceReaction {
    fn react(&mut self, _event: &Collision, _world: &mut duan::World) {}
}

fn main() {
    let package = duan::catalog::collect_package!();
    let item_ids: Vec<_> = package
        .items()
        .iter()
        .map(|item| item.id().as_str().to_owned())
        .collect();
    assert!(item_ids.contains(&"duan-macros-tests/collision".to_owned()));
    assert!(item_ids.contains(&"duan-macros-tests/bounce".to_owned()));
    assert!(item_ids.contains(&"duan-macros-tests/motion".to_owned()));

    assert_eq!(
        <MotionDomain as duan::catalog::CatalogItem>::ITEM_ID,
        "duan-macros-tests/motion"
    );

    let domain = <MotionDomain as duan::catalog::CatalogItem>::catalog_item();
    let domain = domain.registration().expect("domain registration");
    assert_eq!(domain.label_text(), Some("Motion"));
    assert_eq!(domain.reads()[0].as_str(), "duan-macros-tests/position");
    assert_eq!(domain.reads()[1].as_str(), "duan-macros-tests/velocity");
    assert_eq!(domain.writes()[0].as_str(), "duan-macros-tests/position");
    assert_eq!(domain.after()[0].as_str(), "duan-macros-tests/gravity");

    let reaction = <BounceReaction as duan::catalog::CatalogItem>::catalog_item();
    let reaction = reaction.registration().expect("reaction registration");
    assert_eq!(reaction.label_text(), Some("Bounce"));
    assert_eq!(
        reaction.event().expect("event binding").as_str(),
        "duan-macros-tests/collision"
    );

    let event = <Collision as duan::catalog::CatalogItem>::catalog_item();
    let event = match event {
        duan::catalog::PackageItemKind::Event(event) => event,
        other => panic!("expected event, got {other:?}"),
    };
    assert_eq!(event.label_text(), Some("Collision"));
}
