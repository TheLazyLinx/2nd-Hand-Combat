//! WebAssembly adapter for `sim-core`. Keeps browser bindings out of the native core: the
//! viewer policy (Officer Mode's Commander POV lock and its 2IC handover) is `sim-core`'s, and
//! this adapter only applies it.
//!
//! Invariant: each compact publish or inspection builds one `ViewerFrame`, so the viewer's fog
//! visibility is computed once per call rather than once per filtered part.

mod operation;

use sim_core::{
    analyze_skirmish_scenario, catalog, validate_skirmish_scenario, Battle, Operation, OrderInput,
    Scenario, UnitInventoryUpdate, Viewer, ViewerFrame, COMPACT_UNIT_BYTES,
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

/// Every viewer-filtered part of one compact publish, built from a single visibility pass.
#[wasm_bindgen(getter_with_clone)]
pub struct CompactFrame {
    /// Fixed-stride compact unit records (`COMPACT_UNIT_BYTES` each) for visible units.
    pub units: Vec<u8>,
    pub impacts_json: String,
    pub viewer_contacts_json: String,
    pub groups_json: String,
    pub objectives_json: String,
    pub terrain_json: Option<String>,
    pub mounts_json: String,
    pub officer_json: Option<String>,
    pub inspection: Inspection,
}

/// The inspected unit's changed inventory and its readout (`None` when hidden): contacts,
/// terrain, supply, and, for the viewer's own units, morale, weapon, and vitals.
#[wasm_bindgen(getter_with_clone)]
#[derive(Clone, Default)]
pub struct Inspection {
    pub inventory_json: Option<String>,
    pub contacts_json: Option<String>,
}

fn inspection(
    frame: &ViewerFrame<'_>,
    unit_id: u32,
    last_version: u32,
) -> Result<Inspection, JsValue> {
    let inventory_json = frame
        .unit_inventory_if_changed(unit_id, last_version)
        .map(|(version, inventory)| {
            serde_json::to_string(&UnitInventoryUpdate {
                unit_id,
                version,
                inventory,
            })
        })
        .transpose()
        .map_err(js_error)?;
    let contacts_json = frame
        .unit_inspection(unit_id)
        .map(|update| serde_json::to_string(&update))
        .transpose()
        .map_err(js_error)?;
    Ok(Inspection {
        inventory_json,
        contacts_json,
    })
}

#[wasm_bindgen]
pub struct WasmBattle {
    battle: Battle,
    /// Presentation-only fog-of-war viewer; never passed into `Battle::step()`.
    viewer: Viewer,
    /// The player's "Exact enemy health" option; presentation-only like `viewer`.
    exact_enemy_hp: bool,
    /// The operation this is the first battle of (`operation.rs`).
    operation: Option<Operation>,
}

impl WasmBattle {
    fn around(battle: Battle) -> Self {
        let viewer = battle.initial_viewer();
        Self {
            battle,
            viewer,
            exact_enemy_hp: true,
            operation: None,
        }
    }
}

#[wasm_bindgen]
impl WasmBattle {
    #[wasm_bindgen(constructor)]
    pub fn new(json: &str) -> Result<WasmBattle, JsValue> {
        let scenario: Scenario = serde_json::from_str(json).map_err(js_error)?;
        Ok(Self::around(Battle::new(scenario).map_err(js_error)?))
    }

    pub fn set_viewer_json(&mut self, json: &str) -> Result<(), JsValue> {
        let requested: Viewer = serde_json::from_str(json).map_err(js_error)?;
        self.viewer = self.battle.resolve_viewer(requested).map_err(js_error)?;
        Ok(())
    }

    pub fn viewer_is_all_seeing(&self) -> bool {
        matches!(self.viewer, Viewer::AllSeeing)
    }

    /// Shows (`true`, the default) or withholds visible enemies' HP under fog of war.
    pub fn set_exact_enemy_hp(&mut self, exact: bool) {
        self.exact_enemy_hp = exact;
    }

    /// The viewer's filtered frame with the player's presentation options applied.
    fn frame(&self) -> ViewerFrame<'_> {
        self.battle
            .viewer_frame(&self.viewer)
            .with_exact_enemy_hp(self.exact_enemy_hp)
    }

    /// The refusal `issue_order_json` would give for this order, or `None` when it would be
    /// accepted. Nothing is queued.
    pub fn check_order_json(&self, json: &str) -> Result<Option<String>, JsValue> {
        let input: OrderInput = serde_json::from_str(json).map_err(js_error)?;
        Ok(self.battle.check_order(&input).err())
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
        self.viewer = self
            .battle
            .follow_commander(std::mem::take(&mut self.viewer));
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

    pub fn order_log_json(&self) -> Result<String, JsValue> {
        serde_json::to_string(self.battle.order_log()).map_err(js_error)
    }

    /// Every viewer-filtered part of one compact publish from a single visibility pass. Impacts
    /// are those newer than `after_tick`; `inspected_unit_id` adds that unit's inspection.
    pub fn publish_frame(
        &self,
        after_tick: u32,
        inspected_unit_id: Option<u32>,
        inspected_inventory_version: u32,
    ) -> Result<CompactFrame, JsValue> {
        let frame = self.frame();
        let mut units = Vec::with_capacity(self.battle.unit_count() * COMPACT_UNIT_BYTES);
        frame.write_compact_units(&mut units);
        let inspection = match inspected_unit_id {
            Some(unit_id) => inspection(&frame, unit_id, inspected_inventory_version)?,
            None => Inspection::default(),
        };
        let officer_json = frame
            .officer()
            .map(|officer| serde_json::to_string(&officer))
            .transpose()
            .map_err(js_error)?;
        Ok(CompactFrame {
            units,
            impacts_json: serde_json::to_string(&frame.impacts_since(after_tick))
                .map_err(js_error)?,
            viewer_contacts_json: serde_json::to_string(&frame.viewer_contacts())
                .map_err(js_error)?,
            groups_json: serde_json::to_string(&frame.groups()).map_err(js_error)?,
            objectives_json: serde_json::to_string(&frame.objectives()).map_err(js_error)?,
            terrain_json: (frame.terrain_delta().changed_tick > after_tick)
                .then(|| serde_json::to_string(frame.terrain_delta()))
                .transpose()
                .map_err(js_error)?,
            mounts_json: serde_json::to_string(&frame.mounts()).map_err(js_error)?,
            officer_json,
            inspection,
        })
    }

    /// The inspected unit's changed inventory and contacts readout, from one visibility pass.
    pub fn inspect_unit(&self, unit_id: u32, last_version: u32) -> Result<Inspection, JsValue> {
        inspection(&self.frame(), unit_id, last_version)
    }

    pub fn result_json(&self) -> Result<Option<String>, JsValue> {
        self.permitted_result()?
            .map(|result| serde_json::to_string(&result))
            .transpose()
            .map_err(js_error)
    }

    pub fn stop(&mut self) {
        self.battle.stop();
    }
}
