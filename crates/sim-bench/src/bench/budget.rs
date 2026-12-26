//! Step-time limits for each benchmark row (ADR 0001) and the rows with limits of their own.

use super::BenchResult;

/// ADR 0001 / ADR 0016 §7 Map Maker analysis budget.
pub const ANALYSIS_MEAN_BUDGET_MS: f64 = 100.0;

/// Limits on a row's mean, 99th-percentile and worst step, in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StepLimits {
    pub mean_ms: f64,
    pub p99_ms: f64,
    pub worst_ms: f64,
}

/// ADR 0001 native release proxy budgets (half of the browser acceptance targets).
pub const NATIVE_LIMITS: StepLimits = StepLimits {
    mean_ms: 2.5,
    p99_ms: 10.0,
    worst_ms: 20.0,
};

/// The 80-soldier 384×256 1914 fixture.
pub const SCALE_1914_ROW: &str = "1914-fr48-vs-de32";
/// The *Vaux-sur-Semois* preset under the Loose Skirmish variant.
pub const VAUX_LOOSE_ROW: &str = "1914-vaux-loose";
/// The *Bois-le-Comte* preset as authored: the built-in battle with the longest steps.
pub const BOIS_LE_COMTE_ROW: &str = "1914-bois-le-comte";
/// The mill hamlet preset, whose French battery shells a house at an officer's request.
pub const HAMLET_SHELLING_ROW: &str = "1914-hamlet-shelling";

/// 1914-scale rows whose limits the project owner accepted in place of `NATIVE_LIMITS`, with the
/// decision record that holds them.
pub const ACCEPTED_LIMITS: [(&str, &str, StepLimits); 4] = [
    (
        SCALE_1914_ROW,
        "ADR 0016",
        StepLimits {
            mean_ms: 4.0,
            p99_ms: 10.0,
            worst_ms: 40.0,
        },
    ),
    (
        VAUX_LOOSE_ROW,
        "ADR 0001",
        StepLimits {
            mean_ms: 16.0,
            p99_ms: 40.0,
            worst_ms: 50.0,
        },
    ),
    (
        BOIS_LE_COMTE_ROW,
        "ADR 0001",
        StepLimits {
            mean_ms: 9.0,
            p99_ms: 25.0,
            worst_ms: 50.0,
        },
    ),
    (
        HAMLET_SHELLING_ROW,
        "ADR 0001",
        StepLimits {
            mean_ms: 9.0,
            p99_ms: 30.0,
            worst_ms: 40.0,
        },
    ),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BudgetStatus {
    Pass,
    AcceptedException(String),
    Fail(String),
}

impl BudgetStatus {
    pub fn label(&self) -> String {
        match self {
            Self::Pass => "PASS".into(),
            Self::AcceptedException(note) => format!("ACCEPTED EXCEPTION ({note})"),
            Self::Fail(reason) => format!("FAIL ({reason})"),
        }
    }

    pub fn is_fail(&self) -> bool {
        matches!(self, Self::Fail(_))
    }
}

/// Evaluates a benchmark row against its accepted limits, or the ADR 0001 native proxy targets.
/// No row may have a step over 50 ms. The scale sweeps only report a trend.
pub fn evaluate_budget(r: &BenchResult) -> BudgetStatus {
    if r.name.starts_with("sweep-") || r.name.starts_with("company-") {
        return BudgetStatus::AcceptedException("scale trend sweep".into());
    }
    let accepted = ACCEPTED_LIMITS.iter().find(|(name, ..)| *name == r.name);
    let limits = accepted.map_or(NATIVE_LIMITS, |(_, _, limits)| *limits);
    let mut misses = Vec::new();
    if r.mean_ms > limits.mean_ms {
        misses.push(format!("mean {:.3}>{:.1}ms", r.mean_ms, limits.mean_ms));
    }
    if r.p99_ms > limits.p99_ms {
        misses.push(format!("p99 {:.2}>{:.0}ms", r.p99_ms, limits.p99_ms));
    }
    if r.worst_ms > limits.worst_ms {
        misses.push(format!("worst {:.2}>{:.0}ms", r.worst_ms, limits.worst_ms));
    }
    if r.over_50ms > 0 {
        misses.push(format!(">50ms={}", r.over_50ms));
    }
    if !misses.is_empty() {
        return BudgetStatus::Fail(misses.join(", "));
    }
    match accepted {
        Some((_, record, l)) => BudgetStatus::AcceptedException(format!(
            "{record}: <={} / <={} / <={} ms",
            l.mean_ms, l.p99_ms, l.worst_ms
        )),
        None => BudgetStatus::Pass,
    }
}
