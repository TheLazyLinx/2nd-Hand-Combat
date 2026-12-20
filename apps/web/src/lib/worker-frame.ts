/**
 * Parses the parts of one Rust compact publish (`WasmBattle.publish_frame` / `inspect_unit`) in
 * the simulation Worker.
 *
 * Invariants:
 * - The shapes below are structural, so this module never imports the generated WASM bindings
 *   (only `worker.ts` may); the bindings' `CompactFrame` and `Inspection` satisfy them.
 * - Every reader frees the Rust object it was given, even when parsing throws.
 */
import type {
  TerrainDelta,
  EmplacedWeaponSnapshot,
  GroupSnapshot,
  ImpactEvent,
  ObjectiveZoneSnapshot,
  OfficerSnapshot,
  UnitContactsUpdate,
  UnitInventoryUpdate,
  ViewerContact,
} from './types';

/** The inspected soldier's parts of a publish (`sim_wasm::Inspection`). */
export interface InspectionParts {
  readonly inventory_json?: string;
  readonly contacts_json?: string;
  free(): void;
}

/** Every viewer-filtered part of a publish (`sim_wasm::CompactFrame`). */
export interface FrameParts {
  readonly units: Uint8Array;
  readonly impacts_json: string;
  readonly viewer_contacts_json: string;
  readonly groups_json: string;
  readonly objectives_json: string;
  readonly terrain_json?: string;
  readonly mounts_json: string;
  readonly officer_json?: string;
  readonly inspection: InspectionParts;
  free(): void;
}

/** Parses (and frees) one inspection; an inventory update carries its new version. */
export function readInspection(inspection: InspectionParts) {
  try {
    const invJson = inspection.inventory_json;
    const contactsJson = inspection.contacts_json;
    return {
      inspectedInventory: invJson ? (JSON.parse(invJson) as UnitInventoryUpdate) : null,
      inspectedContacts: contactsJson ? (JSON.parse(contactsJson) as UnitContactsUpdate) : null,
    };
  } finally {
    inspection.free();
  }
}

/** Parses (and frees) one compact frame. */
export function readFrame(frame: FrameParts) {
  try {
    const terrainJson = frame.terrain_json;
    const officerJson = frame.officer_json;
    return {
      bytes: frame.units,
      impacts: JSON.parse(frame.impacts_json) as ImpactEvent[],
      viewerContacts: JSON.parse(frame.viewer_contacts_json) as ViewerContact[],
      groups: JSON.parse(frame.groups_json) as GroupSnapshot[],
      objectives: JSON.parse(frame.objectives_json) as ObjectiveZoneSnapshot[],
      terrainDelta: terrainJson ? (JSON.parse(terrainJson) as TerrainDelta) : undefined,
      emplacedWeapons: JSON.parse(frame.mounts_json) as EmplacedWeaponSnapshot[],
      officer: officerJson ? (JSON.parse(officerJson) as OfficerSnapshot) : null,
      ...readInspection(frame.inspection),
    };
  } finally {
    frame.free();
  }
}
