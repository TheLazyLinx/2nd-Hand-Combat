//! WebAssembly adapter for `sim-core`. Keeps browser bindings out of the native core.

use sim_core::{
    analyze_skirmish_scenario, catalog, validate_skirmish_scenario, Battle, OrderInput, Scenario,
    UnitContactsUpdate, UnitInventoryUpdate, Viewer, COMPACT_UNIT_BYTES,
};
use wasm_bindgen::prelude::*;

fn js_error(error: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&error.to_string())
}

#[wasm_bindgen]
pub fn catalog_json() -> Result<String, JsValue> {
    serde_json::to_string(&catalog()).map_err(js_error)
}

#[wasm_bindgen]
pub fn validate_scenario_json(json: &str, for_start: bool) -> Result<String, JsValue> {
    let scenario: Scenario = serde_json::from_str(json).map_err(js_error)?;
    serde_json::to_string(&validate_skirmish_scenario(&scenario, for_start)).map_err(js_error)
}

#[wasm_bindgen]
pub fn analyze_scenario_json(json: &str) -> Result<String, JsValue> {
    let scenario: Scenario = serde_json::from_str(json).map_err(js_error)?;
    serde_json::to_string(&analyze_skirmish_scenario(&scenario)).map_err(js_error)
}

#[wasm_bindgen]
pub struct WasmBattle {
    battle: Battle,
    /// Presentation-only fog-of-war viewer; never passed into `Battle::step()`.
    viewer: Viewer,
}

#[wasm_bindgen]
impl WasmBattle {
    #[wasm_bindgen(constructor)]
    pub fn new(json: &str) -> Result<WasmBattle, JsValue> {
        let scenario: Scenario = serde_json::from_str(json).map_err(js_error)?;
        let battle = Battle::new(scenario).map_err(js_error)?;
        let viewer = if battle.officer_mode_config().is_some() {
            battle
                .active_commander_id()
                .map(|unit_id| Viewer::Commander { unit_id })
                .unwrap_or(Viewer::AllSeeing)
        } else {
            Viewer::AllSeeing
        };
        Ok(Self { battle, viewer })
    }

    pub fn set_viewer_json(&mut self, json: &str) -> Result<(), JsValue> {
        let requested: Viewer = serde_json::from_str(json).map_err(js_error)?;
        if let Some(cfg) = self.battle.officer_mode_config() {
            if !cfg.allow_all_seeing_viewer && !matches!(requested, Viewer::Commander { .. }) {
                return Err(js_error(
                    "Officer Mode locks viewer to Commander POV unless All-seeing viewer was enabled before start.",
                ));
            }
        }
        self.viewer = requested;
        Ok(())
    }

    pub fn issue_order_json(&mut self, json: &str) -> Result<u32, JsValue> {
        let input: OrderInput = serde_json::from_str(json).map_err(js_error)?;
        self.battle.queue_order(input).map_err(js_error)
    }

    pub fn advance(&mut self, steps: u32) -> Result<(), JsValue> {
        if steps > 5 {
            return Err(js_error(
                "At most five simulation steps may be advanced per batch.",
            ));
        }
        for _ in 0..steps {
            self.battle.step();
        }
        if matches!(self.viewer, Viewer::Commander { .. }) {
            if let Some(cmd_id) = self.battle.active_commander_id() {
                self.viewer = Viewer::Commander { unit_id: cmd_id };
            }
        }
        Ok(())
    }

    pub fn tick(&self) -> u32 {
        self.battle.tick()
    }

    pub fn elapsed(&self) -> f64 {
        self.battle.elapsed()
    }

    pub fn is_finished(&self) -> bool {
        self.battle.is_finished()
    }

    pub fn unit_count(&self) -> u32 {
        self.battle.unit_count() as u32
    }

    pub fn snapshot_json(&self) -> Result<String, JsValue> {
        serde_json::to_string(&self.battle.snapshot_for_viewer(&self.viewer)).map_err(js_error)
    }

    pub fn impacts_since_json(&self, after_tick: u32) -> Result<String, JsValue> {
        serde_json::to_string(
            &self
                .battle
                .impacts_since_for_viewer(&self.viewer, after_tick),
        )
        .map_err(js_error)
    }

    pub fn viewer_contacts_json(&self) -> Result<String, JsValue> {
        serde_json::to_string(&self.battle.viewer_contacts(&self.viewer)).map_err(js_error)
    }

    pub fn objectives_json(&self) -> Result<String, JsValue> {
        serde_json::to_string(&self.battle.objectives_for_viewer(&self.viewer)).map_err(js_error)
    }

    pub fn groups_json(&self) -> Result<String, JsValue> {
        serde_json::to_string(&self.battle.group_snapshots_for_viewer(&self.viewer))
            .map_err(js_error)
    }

    pub fn mounts_json(&self) -> Result<String, JsValue> {
        serde_json::to_string(&self.battle.mounts_for_viewer(&self.viewer)).map_err(js_error)
    }

    pub fn officer_json(&self) -> Result<Option<String>, JsValue> {
        match self.battle.officer_snapshot_for_viewer(&self.viewer) {
            Some(officer) => serde_json::to_string(&officer).map(Some).map_err(js_error),
            None => Ok(None),
        }
    }

    pub fn order_log_json(&self) -> Result<String, JsValue> {
        serde_json::to_string(self.battle.order_log()).map_err(js_error)
    }

    pub fn compact_units_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(self.battle.unit_count() * COMPACT_UNIT_BYTES);
        self.battle
            .write_compact_units_for_viewer(&self.viewer, &mut bytes);
        bytes
    }

    pub fn unit_inventory_if_changed_json(
        &self,
        unit_id: u32,
        last_version: u32,
    ) -> Result<Option<String>, JsValue> {
        let Some((version, inventory)) =
            self.battle
                .unit_inventory_if_changed_for_viewer(&self.viewer, unit_id, last_version)
        else {
            return Ok(None);
        };
        let update = UnitInventoryUpdate {
            unit_id,
            version,
            inventory,
        };
        serde_json::to_string(&update).map(Some).map_err(js_error)
    }

    pub fn unit_contacts_json(&self, unit_id: u32) -> Result<Option<String>, JsValue> {
        let Some((contacts, morale, weapon, vitals)) = self
            .battle
            .unit_inspection_for_viewer(&self.viewer, unit_id)
        else {
            return Ok(None);
        };
        let update = UnitContactsUpdate {
            unit_id,
            contacts,
            morale,
            weapon,
            vitals,
        };
        serde_json::to_string(&update).map(Some).map_err(js_error)
    }

    pub fn result_json(&self) -> Result<Option<String>, JsValue> {
        match self.battle.result() {
            Some(result) => serde_json::to_string(result).map(Some).map_err(js_error),
            None => Ok(None),
        }
    }

    pub fn stop(&mut self) {
        self.battle.stop();
    }
}
