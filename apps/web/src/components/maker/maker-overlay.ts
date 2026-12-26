/**
 * Hands the Map Maker document to the Battlefield: the scenario drawn without a live frame, and
 * the editor overlay (gesture handlers, camera, validation issue rings, steep edges, brush, resize
 * preview, selection outline and the selected group's standing-plan stops). Called from a Svelte
 * effect, so every value read here re-runs it when it changes. Display only.
 */
import type { Battlefield } from '../../lib/battlefield';
import { draftRouteStops, EMPTY_PLAN } from '../../lib/order-plan';
import type { MakerGestures } from './maker-gestures';
import type { MakerSession } from './maker-session.svelte';

export function drawMakerDocument(
  battlefield: Battlefield,
  m: MakerSession,
  gestures: MakerGestures,
  view: { terrainOverlay: boolean; brushRadius: number },
) {
  const { scenario, catalog, session, analysis, width, height } = m;
  if (!scenario || !catalog || !session) return;
  battlefield.update(
    scenario,
    null,
    m.selectedUnitIds,
    false,
    catalog,
    {
      terrainOverlay: view.terrainOverlay,
      showSquadCues: true,
      showMgArcs: true,
      showContacts: true,
      showHp: false,
    },
    analysis,
  );
  const sel = session.selection;
  const sizeOk = Number.isInteger(width) && Number.isInteger(height) && width > 0 && height > 0;
  battlefield.setEditor({
    onStart: (p, mods) => gestures.begin(p, mods),
    onMove: (p) => gestures.move(p),
    onEnd: (p, mods) => gestures.end(p, mods),
    onCancel: () => gestures.cancel(),
    camera: session.camera ?? undefined,
    onCameraChange: (camera) => {
      if (!m.session) return;
      m.session.camera = camera;
      m.publish();
    },
    issues: analysis?.issues ?? [],
    steepEdges: analysis?.steepEdges ?? [],
    brushRadius: view.brushRadius,
    brushAtVertices: session.tool !== 'surface',
    resizePreview: m.resizePreview && sizeOk ? { width, height } : undefined,
    selection:
      sel && sel.kind !== 'group' && sel.kind !== 'faction'
        ? { kind: sel.kind, index: sel.index }
        : null,
    emplacedDefinitions: catalog.emplacedWeapons,
    planStops: m.selectedGroup ? draftRouteStops(m.selectedGroup.standingPlan ?? EMPTY_PLAN) : [],
  });
}
