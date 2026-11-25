#[derive(Clone, Debug, Default)]
pub struct BenchIntent(pub f64);
duan::intent!(BenchIntent);

#[derive(Clone, Debug, Default)]
pub struct BenchPos(pub f64);
duan::reality!(BenchPos);

#[derive(Clone, Debug, Default)]
pub struct BenchVel(pub f64);
duan::reality!(BenchVel);

#[derive(Clone, Debug, Default)]
pub struct BenchHealth(pub f64);
duan::reality!(BenchHealth);

#[derive(Clone, Debug, Default)]
pub struct BenchDetection(pub f64);
duan::reality!(BenchDetection);

#[derive(Clone, Debug, Default)]
pub struct BenchCombatScore(pub f64);
duan::reality!(BenchCombatScore);

#[derive(Clone, Debug, Default)]
pub struct BenchLifecycleScore(pub f64);
duan::reality!(BenchLifecycleScore);

#[derive(Clone, Debug, Default)]
pub struct BenchMetricA(pub f64);
duan::reality!(BenchMetricA);

#[derive(Clone, Debug, Default)]
pub struct BenchMetricB(pub f64);
duan::reality!(BenchMetricB);

#[derive(Clone, Debug, Default)]
pub struct BenchMetricC(pub f64);
duan::reality!(BenchMetricC);

#[derive(Clone, Debug, Default)]
pub struct BenchMetricD(pub f64);
duan::reality!(BenchMetricD);
