//! Linked battles (#236): the Rust record of a finished first battle stays in its `WasmBattle` until
//! the second one replaces it. Only `sim-core`'s viewer-filtered report crosses to the browser.

use crate::{js_error, WasmBattle};
use sim_core::{Battle, BattleResult, Deployment, Operation, OperationSetup, Regroup};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
impl WasmBattle {
    /// The first battle of the operation an `OperationSetup` describes.
    pub fn first_of_operation(json: &str) -> Result<WasmBattle, JsValue> {
        let setup: OperationSetup = serde_json::from_str(json).map_err(js_error)?;
        let operation = Operation::new(setup).map_err(js_error)?;
        let first = operation.begin().map_err(js_error)?;
        let mut battle = WasmBattle::around(first);
        battle.operation = Some(operation);
        Ok(battle)
    }

    /// What the current viewer may know of the break after this battle, as a `RegroupReport`.
    /// Refused while it is being fought, and for any battle but the first of an operation.
    pub fn regroup_json(&self) -> Result<String, JsValue> {
        let report = self.regroup()?.report(&self.viewer);
        serde_json::to_string(&report).map_err(js_error)
    }

    /// The second battle, fought as the given `Deployment` says. This one is left as it is, so a
    /// refused deployment can be corrected.
    pub fn second_battle(&self, deployment_json: &str) -> Result<WasmBattle, JsValue> {
        let deployment: Deployment = serde_json::from_str(deployment_json).map_err(js_error)?;
        let second = self.regroup()?.begin_second(&deployment);
        Ok(WasmBattle::around(second.map_err(js_error)?))
    }
}

impl WasmBattle {
    fn regroup(&self) -> Result<Regroup, JsValue> {
        (self.operation.as_ref())
            .ok_or("No second battle follows this one.".to_string())
            .and_then(|operation| operation.regroup(&self.battle))
            .map_err(js_error)
    }

    /// The result as the viewer may see it: in full, unless a second battle is still to come.
    pub(crate) fn permitted_result(&self) -> Result<Option<BattleResult>, JsValue> {
        let result: Option<&BattleResult> = Battle::result(&self.battle);
        match (result, &self.operation) {
            (Some(_), Some(_)) => Ok(Some(self.regroup()?.result_for(&self.viewer))),
            _ => Ok(result.cloned()),
        }
    }
}
