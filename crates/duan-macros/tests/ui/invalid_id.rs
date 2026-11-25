use duan_macros::Component;

#[derive(Component, Clone, Default)]
#[component(id = "position 2", kind = "reality")]
struct Position {
    x: f64,
}

fn main() {}
