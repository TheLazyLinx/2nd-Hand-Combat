//! Which nation each built-in unit and heavy MG definition belongs to, for the deployment
//! screens' palette filter. Presentation data only: the simulation never reads it, and a
//! definition missing here (the generic "Infantry") belongs to no nation.

/// `(definition id, nation)` for every national unit and mount definition.
const NATIONS: &[(&str, &str)] = &[
    ("fr-infantry-1914", FRANCE),
    ("fr-nco-1914", FRANCE),
    ("fr-gunner-1914", FRANCE),
    ("fr-artillery-officer-1914", FRANCE),
    ("fr-officer-1914", FRANCE),
    ("fr-mg-leader-1914", FRANCE),
    ("fr-mg-crew-1914", FRANCE),
    ("fr-mg-aide-1914", FRANCE),
    ("fr-mg-ammo-1914", FRANCE),
    ("st-etienne-1907", FRANCE),
    ("de-infantry-1914", GERMANY),
    ("de-nco-1914", GERMANY),
    ("de-gunner-1914", GERMANY),
    ("de-artillery-officer-1914", GERMANY),
    ("de-officer-1914", GERMANY),
    ("de-mg-leader-1914", GERMANY),
    ("de-mg-crew-1914", GERMANY),
    ("de-mg-ammo-1914", GERMANY),
    ("mg-08", GERMANY),
    ("fk-77", GERMANY),
    ("canon-75", FRANCE),
];

pub(crate) const FRANCE: &str = "France";
pub(crate) const GERMANY: &str = "Germany";

/// The nation of unit or mount definition `id`, if it has one.
pub(crate) fn nation_of(id: &str) -> Option<String> {
    NATIONS
        .iter()
        .find(|(def, _)| *def == id)
        .map(|(_, nation)| (*nation).to_owned())
}
