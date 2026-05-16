//! Planned-only scenario runner.

mod error;

pub use error::{RunnerError, RunnerResult};

use duan_catalog::{AssemblyPlan, FactoryRegistry, Registry};
use duan_runtime::WorldBuilder;
use duan_scenario::{Manifest, RunOptions};

#[derive(Clone, Debug)]
pub struct Runner {
    pub registry: Registry,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RunReport {
    pub scenario_id: String,
    pub planned_steps: usize,
    pub executed_steps: u64,
    pub simulated_time: f64,
    pub entities_planned: usize,
    pub status: RunStatus,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunStatus {
    PlannedOnly,
    Executed,
}

impl Runner {
    pub fn new(registry: Registry) -> Self {
        Self { registry }
    }

    pub fn plan(&self, manifest: &Manifest) -> RunnerResult<AssemblyPlan> {
        Ok(AssemblyPlan::from_manifest(manifest, &self.registry)?)
    }

    pub fn plan_for_execution(
        &self,
        manifest: &Manifest,
        factories: &FactoryRegistry,
    ) -> RunnerResult<AssemblyPlan> {
        Ok(AssemblyPlan::from_manifest_for_execution(
            manifest,
            &self.registry,
            factories,
        )?)
    }

    pub fn run(&self, manifest: &Manifest) -> RunnerResult<RunReport> {
        let plan = self.plan(manifest)?;
        let executed_steps = executed_steps(manifest.run.as_ref());

        Ok(RunReport {
            scenario_id: manifest.scenario.id.clone(),
            planned_steps: plan.steps().len(),
            executed_steps,
            simulated_time: simulated_time(manifest.run.as_ref(), executed_steps),
            entities_planned: manifest.entities.len(),
            status: RunStatus::PlannedOnly,
        })
    }

    pub fn run_with_factories(
        &self,
        manifest: &Manifest,
        factories: &FactoryRegistry,
    ) -> RunnerResult<RunReport> {
        let plan = self.plan_for_execution(manifest, factories)?;
        let mut builder = WorldBuilder::new();

        for domain in &manifest.domains {
            let factory_id = duan_catalog::ItemId::factory_or_type_id(
                domain.factory.as_deref(),
                &domain.type_id,
            )?;
            let factory = factories
                .domain(&factory_id)
                .expect("domain factory was checked");
            builder = factory.install(builder, &domain.options)?;
        }

        for reaction in &manifest.reactions {
            let factory_id = duan_catalog::ItemId::factory_or_type_id(
                reaction.factory.as_deref(),
                &reaction.type_id,
            )?;
            let factory = factories
                .reaction(&factory_id)
                .expect("reaction factory was checked");
            builder = factory.install(builder, &reaction.options)?;
        }

        let mut world = builder.try_build()?;

        for entity in &manifest.entities {
            let factory_id = duan_catalog::ItemId::new(entity.type_id.clone())?;
            let factory = factories
                .entity(&factory_id)
                .expect("entity factory was checked");
            factory.spawn(&mut world, &entity.components)?;
        }

        let executed_steps = executed_steps(manifest.run.as_ref());
        let delta_time = delta_time(manifest.run.as_ref());
        for _ in 0..executed_steps {
            world.step(delta_time);
        }

        Ok(RunReport {
            scenario_id: manifest.scenario.id.clone(),
            planned_steps: plan.steps().len(),
            executed_steps,
            simulated_time: world.time(),
            entities_planned: manifest.entities.len(),
            status: RunStatus::Executed,
        })
    }
}

pub fn run_scenario(scenario: &Manifest, registry: Registry) -> RunnerResult<RunReport> {
    Runner::new(registry).run(scenario)
}

pub fn run_scenario_with_factories(
    scenario: &Manifest,
    registry: Registry,
    factories: &FactoryRegistry,
) -> RunnerResult<RunReport> {
    Runner::new(registry).run_with_factories(scenario, factories)
}

fn executed_steps(run: Option<&RunOptions>) -> u64 {
    let Some(run) = run else {
        return 0;
    };
    if let Some(steps) = run.steps {
        return steps;
    }

    match (run.max_time, run.delta_time) {
        (Some(max_time), Some(delta_time)) if delta_time > 0.0 => {
            (max_time / delta_time).ceil().max(0.0) as u64
        }
        _ => 0,
    }
}

fn simulated_time(run: Option<&RunOptions>, executed_steps: u64) -> f64 {
    let Some(run) = run else {
        return 0.0;
    };

    if let Some(delta_time) = run.delta_time {
        executed_steps as f64 * delta_time
    } else {
        run.max_time.unwrap_or(0.0)
    }
}

fn delta_time(run: Option<&RunOptions>) -> f64 {
    run.and_then(|run| run.delta_time).unwrap_or(0.0)
}
