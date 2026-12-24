//! Command-line parsing for `sim-bench`.
//!
//! Invariant: a mistake (an unknown subcommand, option or scenario, a missing value, a count that is
//! not a positive whole number) is an error, never a silent default, so a typo cannot start a long
//! report or measure something other than what was asked for.

use crate::report1914::ReportTarget;
use std::str::FromStr;

/// The `--scenario` names. Leaving the option out means `all`.
pub const SCENARIOS: [(&str, ReportTarget); 6] = [
    ("bois-le-comte", ReportTarget::BoisLeComte),
    ("encounter", ReportTarget::Encounter),
    ("la-ferte", ReportTarget::LaFerte),
    ("chateau-bois", ReportTarget::ChateauBois),
    ("hamlet", ReportTarget::Hamlet),
    ("all", ReportTarget::All),
];

/// One subcommand: its name, the options that take a value (with a word for that value), and the
/// switches that do not.
struct Subcommand {
    name: &'static str,
    valued: &'static [(&'static str, &'static str)],
    switches: &'static [&'static str],
}

const SCENARIO_REPORT: &[(&str, &str)] = &[
    ("--seeds", "N"),
    ("--threads", "N"),
    ("--scenario", "NAME"),
    ("--variant", "TEXT"),
];
const SEEDS_AND_THREADS: &[(&str, &str)] = &[("--seeds", "N"), ("--threads", "N")];

const SUBCOMMANDS: &[Subcommand] = &[
    Subcommand {
        name: "bench",
        valued: &[("--max-secs", "N")],
        switches: &["--quick", "--sweep", "--check-budgets"],
    },
    Subcommand {
        name: "report",
        valued: &[("--seeds", "N")],
        switches: &["--update-fingerprints"],
    },
    Subcommand {
        name: "report1914",
        valued: SCENARIO_REPORT,
        switches: &[],
    },
    Subcommand {
        name: "fire1914",
        valued: SCENARIO_REPORT,
        switches: &[],
    },
    Subcommand {
        name: "conduct1914",
        valued: &[("--seeds", "N"), ("--threads", "N"), ("--scenario", "NAME")],
        switches: &[],
    },
    Subcommand {
        name: "range1914",
        valued: SEEDS_AND_THREADS,
        switches: &[],
    },
    Subcommand {
        name: "advance1914",
        valued: SEEDS_AND_THREADS,
        switches: &[],
    },
    Subcommand {
        name: "hitchman1951",
        valued: &[("--seeds", "N")],
        switches: &[],
    },
];

/// Every subcommand with its options, and the scenario names.
pub fn usage() -> String {
    let mut out = String::from("Usage:\n");
    for command in SUBCOMMANDS {
        out += &format!("  sim-bench {}", command.name);
        for (option, value) in command.valued {
            out += &format!(" [{option} {value}]");
        }
        for switch in command.switches {
            out += &format!(" [{switch}]");
        }
        out.push('\n');
    }
    out + &format!("Scenario names: {}", scenario_names())
}

fn scenario_names() -> String {
    SCENARIOS.map(|(name, _)| name).join(", ")
}

/// Checks that `mode` is a subcommand and that each of its `options` is one it takes, with a value
/// where it needs one.
pub fn check_arguments(mode: &str, options: &[String]) -> Result<(), String> {
    let command = SUBCOMMANDS
        .iter()
        .find(|c| c.name == mode)
        .ok_or_else(|| format!("Unknown subcommand `{mode}`. {}", usage()))?;
    let mut rest = options.iter();
    while let Some(option) = rest.next() {
        if command.valued.iter().any(|(name, _)| name == option) {
            if rest.next().is_none_or(|value| value.starts_with("--")) {
                return Err(format!("`{option}` needs a value."));
            }
        } else if !command.switches.contains(&option.as_str()) {
            return Err(format!("`{mode}` has no option `{option}`. {}", usage()));
        }
    }
    Ok(())
}

/// The value after `option`, or `None` when the option is left out.
pub fn value<'a>(args: &'a [String], option: &str) -> Result<Option<&'a str>, String> {
    let Some(at) = args.iter().position(|arg| arg == option) else {
        return Ok(None);
    };
    args.get(at + 1)
        .map(|value| Some(value.as_str()))
        .ok_or_else(|| format!("`{option}` needs a value."))
}

/// The count after `option`, or `None` when the option is left out.
pub fn positive<T: FromStr + Default + PartialOrd>(
    args: &[String],
    option: &str,
) -> Result<Option<T>, String> {
    let Some(text) = value(args, option)? else {
        return Ok(None);
    };
    match text.parse::<T>() {
        Ok(count) if count > T::default() => Ok(Some(count)),
        _ => Err(format!(
            "`{option}` needs a whole number of at least 1, not `{text}`."
        )),
    }
}

/// The battle named by `--scenario`, or every one when it is left out.
pub fn scenario(args: &[String]) -> Result<ReportTarget, String> {
    let Some(wanted) = value(args, "--scenario")? else {
        return Ok(ReportTarget::All);
    };
    SCENARIOS
        .iter()
        .find(|(name, _)| *name == wanted)
        .map(|(_, target)| *target)
        .ok_or_else(|| {
            format!(
                "Unknown scenario `{wanted}`. Valid names: {}.",
                scenario_names()
            )
        })
}
