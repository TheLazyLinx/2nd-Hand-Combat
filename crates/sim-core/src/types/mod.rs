//! The serde wire types shared with the browser, re-exported from one place, and
//! `export_typescript_types`, which renders them and the wire constants as TypeScript.

mod battlefield;
pub use battlefield::*;
mod doctrine;
mod doctrine_options;
mod doctrine_provenance;
mod inventory;
mod map;
mod mounts;
mod officer_reports;
mod orders;
mod outcome;
mod scenario;
mod snapshot;
mod squads;
#[cfg(feature = "ts-export")]
mod ts_constants;

pub use doctrine::*;
pub use doctrine_options::*;
pub use doctrine_provenance::*;
pub use inventory::*;
pub use map::*;
pub use mounts::*;
pub use officer_reports::*;
pub use orders::*;
pub use outcome::*;
pub use scenario::*;
pub use snapshot::*;
pub use squads::*;

#[cfg(feature = "ts-export")]
pub fn export_typescript_types() -> String {
    use std::collections::BTreeMap;
    use ts_rs::{Config, TypeVisitor, TS};

    struct Collector<'a> {
        cfg: &'a Config,
        decls: BTreeMap<String, String>,
    }

    impl TypeVisitor for Collector<'_> {
        fn visit<T: TS + 'static + ?Sized>(&mut self) {
            if T::output_path().is_some() {
                let name = T::ident(self.cfg);
                if self.decls.contains_key(&name) {
                    return;
                }
                self.decls.insert(name, T::decl(self.cfg));
            }
            T::visit_dependencies(self);
            T::visit_generics(self);
        }
    }

    let cfg = Config::default();
    let mut collector = Collector {
        cfg: &cfg,
        decls: BTreeMap::new(),
    };
    collector.visit::<TerrainDelta>();
    collector.visit::<Catalog>();
    collector.visit::<Scenario>();
    collector.visit::<Snapshot>();
    collector.visit::<Viewer>();
    collector.visit::<OrderInput>();
    collector.visit::<CommandOrder>();
    collector.visit::<UnitInventoryUpdate>();
    collector.visit::<UnitContactsUpdate>();
    collector.visit::<Validation>();
    collector.visit::<ScenarioAnalysis>();
    collector.visit::<crate::OperationSetup>();
    collector.visit::<crate::RegroupReport>();

    let mut out = String::from(
        "// Generated from crates/sim-core by `npm run gen:types`. Do not edit by hand.\n\n",
    );
    for decl in collector.decls.values() {
        out.push_str("export ");
        out.push_str(decl);
        out.push('\n');
    }
    out.push('\n');
    out.push_str(&ts_constants::typescript_constants());
    out
}

#[cfg(all(test, feature = "ts-export"))]
mod ts_export_tests;

#[cfg(test)]
mod doctrine_tests;
#[cfg(test)]
mod schema_tests;
