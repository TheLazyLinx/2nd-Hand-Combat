/**
 * The Doctrine Editor's four collapsible sections (UI plan U6): which doctrine fields each holds,
 * and how many of them the edited level overrides. Every `Doctrine` field belongs to exactly one
 * section, checked at compile time, so a new Rust doctrine field cannot be left out of the editor.
 */
import type { Doctrine, DoctrineOverrides } from './types';

export type DoctrineSectionId = 'engagement' | 'fire' | 'formation' | 'supplies';

export interface DoctrineSectionDef {
  id: DoctrineSectionId;
  title: string;
  fields: readonly (keyof Doctrine)[];
  /** Open when the editor first shows. */
  open: boolean;
}

type Listed<S extends readonly { fields: readonly (keyof Doctrine)[] }[]> =
  S[number]['fields'][number];

/** Returns `sections` unchanged; a `Doctrine` field in no section is a type error naming it. */
function everyField<const S extends readonly DoctrineSectionDef[]>(
  sections: S &
    ([Exclude<keyof Doctrine, Listed<S>>] extends [never]
      ? unknown
      : { unlistedFields: Exclude<keyof Doctrine, Listed<S>> }),
): S {
  return sections;
}

export const DOCTRINE_SECTIONS = everyField([
  {
    id: 'engagement',
    title: 'Engagement & Movement',
    fields: [
      'mission',
      'engagementDistance',
      'chargeDistance',
      'chargeTrigger',
      'fallbackHp',
      'positionPreference',
      'routePreference',
    ],
    open: true,
  },
  {
    id: 'fire',
    title: 'Fire & Discipline',
    fields: [
      'fireDiscipline',
      'fireTempo',
      'tempoLatitude',
      'firePosture',
      'fireWhileMoving',
      'fireWhileRushing',
      'maxShootersPerTarget',
      'fireAtSuspected',
      'bayonet',
    ],
    open: false,
  },
  {
    id: 'formation',
    title: 'Formation & Initiative',
    fields: [
      'formation',
      'formationSpacing',
      'formationOverCover',
      'initiative',
      'deploymentInertia',
    ],
    open: false,
  },
  {
    id: 'supplies',
    title: 'Supplies, Medical & Fieldworks',
    fields: ['grenades', 'medical', 'outOfAmmoBehavior', 'entrenchOnHold'],
    open: false,
  },
]);

/** The fields of `section` that `overrides` sets at this level. */
export function overriddenFields(
  section: DoctrineSectionDef,
  overrides: DoctrineOverrides,
): (keyof Doctrine)[] {
  return section.fields.filter((field) => overrides[field] !== undefined);
}

/** `1 override`, `3 overrides`. */
export function overrideCountLabel(count: number): string {
  return `${count} ${count === 1 ? 'override' : 'overrides'}`;
}
