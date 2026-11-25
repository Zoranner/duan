use std::sync::{Arc, Mutex};

use duan_runtime::{Event, Observer, Reaction, World};

use super::domains::BenchCounters;

pub struct BenchEvent {
    pub sequence: u64,
}

impl Event for BenchEvent {
    fn event_name(&self) -> &'static str {
        "bench_event"
    }
}

pub struct CountReaction {
    pub counters: Arc<Mutex<BenchCounters>>,
}

impl Reaction<BenchEvent> for CountReaction {
    fn react(&mut self, event: &BenchEvent, _world: &mut World) {
        let mut counters = self.counters.lock().unwrap();
        counters.reactions += 1;
        counters.reaction_payload_sum = counters.reaction_payload_sum.wrapping_add(event.sequence);
    }
}

pub struct CountObserver {
    pub counters: Arc<Mutex<BenchCounters>>,
}

impl Observer<BenchEvent> for CountObserver {
    fn observe(&mut self, event: &BenchEvent, _world: &World) {
        let mut counters = self.counters.lock().unwrap();
        counters.observers += 1;
        counters.observer_payload_sum = counters.observer_payload_sum.wrapping_add(event.sequence);
    }
}
