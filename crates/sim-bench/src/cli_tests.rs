//! Tests of `sim-bench` command-line parsing: names and counts that are mistakes are errors, and
//! leaving an option out still gives its default.

use crate::{
    cli::{check_arguments, positive, scenario, SCENARIOS},
    report1914::ReportTarget,
};

fn args(line: &str) -> Vec<String> {
    line.split_whitespace().map(String::from).collect()
}

#[test]
fn a_scenario_is_found_by_name_and_all_are_run_when_it_is_left_out() {
    assert_eq!(scenario(&args("report1914")), Ok(ReportTarget::All));
    for (name, target) in SCENARIOS {
        assert_eq!(
            scenario(&args(&format!("report1914 --scenario {name}"))),
            Ok(target)
        );
    }
}

#[test]
fn a_misspelled_scenario_is_an_error_that_lists_the_valid_names() {
    let message = scenario(&args("report1914 --scenario hamelt")).expect_err("refused");
    assert!(message.contains("`hamelt`"), "{message}");
    for (name, _) in SCENARIOS {
        assert!(message.contains(name), "{name} missing: {message}");
    }
}

#[test]
fn a_seed_or_thread_count_must_be_a_positive_whole_number() {
    for option in ["--seeds", "--threads"] {
        assert_eq!(positive::<u32>(&args("report1914"), option), Ok(None));
        let good = args(&format!("report1914 {option} 4"));
        assert_eq!(positive::<u32>(&good, option), Ok(Some(4)));
        for bad in ["0", "-3", "2.5", "ten", "99999999999"] {
            let message = positive::<u32>(&args(&format!("report1914 {option} {bad}")), option)
                .expect_err(bad);
            assert!(
                message.contains(option) && message.contains(bad),
                "{message}"
            );
        }
    }
}

#[test]
fn only_known_subcommands_and_options_are_accepted() {
    let check = |line: &str| {
        let words = args(line);
        check_arguments(&words[0], &words[1..])
    };
    for good in [
        "bench",
        "bench --quick --sweep --check-budgets --max-secs 5",
        "report --seeds 2 --update-fingerprints",
        "report1914 --seeds 4 --threads 2 --scenario hamlet --variant authored",
        "fire1914 --scenario all",
        "conduct1914 --seeds 2 --threads 1 --scenario la-ferte",
        "hitchman1951 --seeds 3",
    ] {
        assert_eq!(check(good), Ok(()), "{good}");
    }
    for (bad, named) in [
        ("raport", "`raport`"),
        ("report1914 --sceanrio hamlet", "`--sceanrio`"),
        ("range1914 --scenario hamlet", "`--scenario`"),
        ("report1914 hamlet", "`hamlet`"),
        ("report1914 --scenario", "`--scenario`"),
        ("report1914 --seeds --threads 2", "`--seeds`"),
    ] {
        let message = check(bad).expect_err(bad);
        assert!(message.contains(named), "{bad}: {message}");
    }
}
