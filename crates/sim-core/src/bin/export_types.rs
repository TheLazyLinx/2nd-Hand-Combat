//! Prints the TypeScript wire types and constants for `npm run gen:types`, which writes them to
//! `apps/web/src/generated/sim-types.ts`. Built only with the `ts-export` feature.

fn main() {
    print!("{}", sim_core::export_typescript_types());
}
