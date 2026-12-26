//! The mill hamlet section of the 1914 report: the one built-in battle with rooms, scheduled
//! batteries and field guns, with and without its batteries and the French orders to attack.

use crate::report1914_variants::{without_standing_plans, ReportTarget, Section, Variant};

pub fn hamlet_section() -> Section {
    Section {
        target: ReportTarget::Hamlet,
        title: "The mill hamlet, September 1914",
        scenario_id: "hamlet-1914",
        variants: vec![
            Variant {
                name: "as authored (sunken-lane flank; scheduled HE and shrapnel, a 75 and a 77)",
                apply: |_| {},
            },
            Variant {
                name: "no standing plans (doctrine only: a firefight from crest to crest)",
                apply: |s| {
                    without_standing_plans(s);
                    for g in s.groups.iter_mut().filter(|g| g.faction == 0) {
                        g.doctrine.formation = None;
                    }
                },
            },
            Variant {
                name: "no scheduled batteries",
                apply: |s| {
                    if let Some(b) = s.map.battlefield.as_mut() {
                        b.batteries.clear();
                    }
                },
            },
        ],
    }
}
