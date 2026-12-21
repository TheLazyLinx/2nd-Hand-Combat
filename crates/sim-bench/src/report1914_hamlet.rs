//! The mill hamlet section of the 1914 report: the one built-in battle with rooms, scheduled
//! batteries and field guns, with and without its batteries.

use crate::report1914_variants::{ReportTarget, Section, Variant};

pub fn hamlet_section() -> Section {
    Section {
        target: ReportTarget::Hamlet,
        title: "The mill hamlet, September 1914",
        scenario_id: "hamlet-1914",
        variants: vec![
            Variant {
                name: "as authored (scheduled HE and shrapnel, a 75 and a 77)",
                apply: |_| {},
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
