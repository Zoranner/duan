#[derive(Clone, Debug, Default)]
pub struct BenchIntent(pub f64);
duan_runtime::intent!(BenchIntent);

#[derive(Clone, Debug, Default)]
pub struct BenchPos(pub f64);
duan_runtime::reality!(BenchPos);

#[derive(Clone, Debug, Default)]
pub struct BenchVel(pub f64);
duan_runtime::reality!(BenchVel);

#[derive(Clone, Debug, Default)]
pub struct BenchHealth(pub f64);
duan_runtime::reality!(BenchHealth);

#[derive(Clone, Debug, Default)]
pub struct BenchDetection(pub f64);
duan_runtime::reality!(BenchDetection);

#[derive(Clone, Debug, Default)]
pub struct BenchCombatScore(pub f64);
duan_runtime::reality!(BenchCombatScore);

#[derive(Clone, Debug, Default)]
pub struct BenchLifecycleScore(pub f64);
duan_runtime::reality!(BenchLifecycleScore);

#[derive(Clone, Debug, Default)]
pub struct BenchMetricA(pub f64);
duan_runtime::reality!(BenchMetricA);

#[derive(Clone, Debug, Default)]
pub struct BenchMetricB(pub f64);
duan_runtime::reality!(BenchMetricB);

#[derive(Clone, Debug, Default)]
pub struct BenchMetricC(pub f64);
duan_runtime::reality!(BenchMetricC);

#[derive(Clone, Debug, Default)]
pub struct BenchMetricD(pub f64);
duan_runtime::reality!(BenchMetricD);
