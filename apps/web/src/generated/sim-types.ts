// Generated from crates/sim-core by `npm run gen:types`. Do not edit by hand.

export type ActiveGroupOrderSnapshot = {
  groupId: number;
  knownTick: number;
  maneuver: OrderPayload | null;
  beatenZone: Point | null;
  beatenZoneRadius: number | null;
  deliveredTick: number;
  activeStepIndex: number;
  totalSteps: number;
  activeBranch: string | null;
  remainingSteps: Array<OrderStep>;
  /**
   * The main plan's last step has been carried out; for a step that waits on arrival, the squad
   * got there. Lets Shift-queueing drop a waypoint the squad is known to have reached (#310).
   */
  lastStepDone: boolean;
};
export type AimSkillDefinition = {
  lineUpNewS: number;
  lineUpPer100mS: number;
  lineUpFollowS: number;
  snapMoa: number;
  floorMoa: number;
  tauS: number;
};
export type AnalysisIssue = {
  code: IssueCode;
  severity: IssueSeverity;
  message: string;
  unitId: number | null;
  position: Point | null;
};
export type ArenaMap = {
  battlefield?: Battlefield | null;
  width: number;
  height: number;
  surfaces: Array<Surface>;
  elevations: Array<number>;
  obstacles: Array<Obstacle>;
  patrol: Array<Point>;
};
export type Battery = {
  faction: number;
  gun: string;
  target: Point;
  shell: Shell;
  rounds: number;
  startSeconds: number;
  intervalSeconds: number;
  holdForOrders: boolean;
  liftForFriendlies: boolean;
};
export type BattleResult = {
  winner: number | null;
  reason: ResultReason;
  elapsed: number;
  factions: Array<FactionResult>;
};
export type Battlefield = { rooms: Array<Room>; batteries: Array<Battery> };
export type BayonetPolicy = 'never' | 'onCharge' | 'fixed';
export type Behavior =
  | 'searching'
  | 'investigating'
  | 'advancing'
  | 'engaging'
  | 'fallingBack'
  | 'defending'
  | 'dead'
  | 'pinned'
  | 'routing'
  | 'surrendered'
  | 'fled'
  | 'charging'
  | 'melee'
  | 'incapacitated';
export type Catalog = {
  editorRules: EditorRules;
  maps: Array<MapPreset>;
  scenarios: Array<ScenarioPreset>;
  operations: Array<OperationPreset>;
  surfaces: Array<SurfaceDefinition>;
  lowObstacleHeight: number;
  fullObstacleHeight: number;
  units: Array<UnitDefinition>;
  weapons: Array<WeaponDefinition>;
  emplacedWeapons: Array<EmplacedWeaponDefinition>;
  gunCrewRadius: number;
  gunPickupRadius: number;
  squadTemplates: Array<SquadTemplate>;
  defaultFactions: Array<FactionDefinition>;
  defaultDoctrine: Doctrine;
  doctrinePresets: Array<DoctrinePreset>;
  items: Array<ItemDefinition>;
  itemUseProperties: { [key in string]: ItemUseProperties };
  defaultInventory: InventorySnapshot;
  doctrineRules: DoctrineRules;
  maxPerFaction: number;
  defaultTimeLimit: number;
  defaultSeed: number;
};
export type ChargeTrigger = 'distance' | 'enemySuppressed';
export type CommandOrder = {
  seq: number;
  issuedTick: number;
  issuerUnitId: number;
  target: OrderTarget;
  payload: OrderPayload;
  plan?: OrderPlan;
};
export type ComplianceEvent = {
  tick: number;
  groupId: number | null;
  unitId: number;
  kind: ComplianceEventKind;
};
export type ComplianceEventKind =
  | 'refusedDangerCloseFire'
  | 'firedDespiteFriendlies'
  | 'balkedCharge'
  | 'refusedAdvance'
  | 'unauthorizedFallback'
  | 'brokeFireDiscipline';
export type ContactSnapshot = {
  enemyId: number;
  position: Point;
  source: ContactSource;
  observedTick: number;
  ageSeconds: number;
  hops: number;
  errorRadius: number;
};
export type ContactSource = 'seen' | 'reported';
export type ContingencyBranch = {
  label: string;
  trigger: ContingencyTrigger;
  steps: Array<OrderStep>;
};
export type ContingencyEvent = { tick: number; groupId: number; label: string };
export type ContingencyTrigger =
  | { kind: 'pinnedForSeconds'; seconds: number }
  | { kind: 'casualtiesExceedPercent'; percent: number }
  | { kind: 'objectiveCaptured'; objectiveId: number }
  | { kind: 'officerContactLostSeconds'; seconds: number }
  | { kind: 'ammoBelowPercent'; percent: number }
  | { kind: 'heavyMgJammedOrLost' }
  | { kind: 'groupStepCompleted'; groupId: number; stepIndex: number };
export type Deployment = {
  /**
   * The doctrine of the side.
   */
  doctrine: DoctrineOverrides;
  groups: Array<GroupDefinition>;
  units: Array<UnitPlacement>;
};
export type DeploymentArea = {
  /**
   * What the player calls it, such as "North cottage".
   */
  name: string;
  shape: ObjectiveZoneShape;
  /**
   * Places for one man each, the first to be taken first. A squad that the player sends here
   * needs one for every man.
   */
  places: Array<Point>;
};
export type DeploymentAreas = Array<DeploymentArea>;
export type Doctrine = {
  engagementDistance: number;
  fallbackHp: number;
  positionPreference: PositionPreference;
  routePreference: RoutePreference;
  grenades: GrenadeDoctrine;
  medical: MedicalDoctrine;
  outOfAmmoBehavior: OutOfAmmoBehavior;
  fireWhileMoving: boolean;
  mission: Mission;
  chargeDistance: number;
  bayonet: BayonetPolicy;
  maxShootersPerTarget: number;
  fireAtSuspected: boolean;
  formation: Formation;
  formationSpacing: number;
  formationOverCover: boolean;
  fireDiscipline: FireDiscipline;
  initiative: Initiative;
  deploymentInertia: number;
  firePosture: FirePosture;
  fireWhileRushing: boolean;
  fireTempo: FireTempo;
  tempoLatitude: TempoLatitude;
  chargeTrigger: ChargeTrigger;
  entrenchOnHold: boolean;
};
export type DoctrineOverrides = {
  engagementDistance?: number;
  fallbackHp?: number;
  positionPreference?: PositionPreference;
  routePreference?: RoutePreference;
  grenades?: GrenadeDoctrine;
  medical?: MedicalDoctrine;
  outOfAmmoBehavior?: OutOfAmmoBehavior;
  fireWhileMoving?: boolean;
  mission?: Mission;
  chargeDistance?: number;
  bayonet?: BayonetPolicy;
  maxShootersPerTarget?: number;
  fireAtSuspected?: boolean;
  formation?: Formation;
  formationSpacing?: number;
  formationOverCover?: boolean;
  fireDiscipline?: FireDiscipline;
  initiative?: Initiative;
  deploymentInertia?: number;
  firePosture?: FirePosture;
  fireWhileRushing?: boolean;
  fireTempo?: FireTempo;
  tempoLatitude?: TempoLatitude;
  chargeTrigger?: ChargeTrigger;
  entrenchOnHold?: boolean;
};
export type DoctrinePreset = {
  id: string;
  name: string;
  description: string;
  doctrine: DoctrineOverrides;
};
export type DoctrineProvenance = {
  engagementDistance: DoctrineSource;
  fallbackHp: DoctrineSource;
  positionPreference: DoctrineSource;
  routePreference: DoctrineSource;
  grenades: DoctrineSource;
  medical: DoctrineSource;
  outOfAmmoBehavior: DoctrineSource;
  fireWhileMoving: DoctrineSource;
  mission: DoctrineSource;
  chargeDistance: DoctrineSource;
  bayonet: DoctrineSource;
  maxShootersPerTarget: DoctrineSource;
  fireAtSuspected: DoctrineSource;
  formation: DoctrineSource;
  formationSpacing: DoctrineSource;
  formationOverCover: DoctrineSource;
  fireDiscipline: DoctrineSource;
  initiative: DoctrineSource;
  deploymentInertia: DoctrineSource;
  firePosture: DoctrineSource;
  fireWhileRushing: DoctrineSource;
  fireTempo: DoctrineSource;
  tempoLatitude: DoctrineSource;
  chargeTrigger: DoctrineSource;
  entrenchOnHold: DoctrineSource;
};
export type DoctrineRules = {
  engagementDistance: Rule;
  fallbackHp: Rule;
  grenadeMaxDistance: Rule;
  grenadeMinEnemies: Rule;
  grenadeSafetyMargin: Rule;
  medicalSafeSeconds: Rule;
  medicalCooldownSeconds: Rule;
  chargeDistance: Rule;
  maxShootersPerTarget: Rule;
  formationSpacing: Rule;
  deploymentInertia: Rule;
};
export type DoctrineSource =
  | { kind: 'gameDefault' }
  | { kind: 'faction'; factionId: number; name: string }
  | { kind: 'group'; groupId: number; name: string }
  | { kind: 'unit'; unitId: number };
export type EditorRules = {
  minDimension: number;
  maxWidth: number;
  maxHeight: number;
  minElevation: number;
  maxElevation: number;
  maxObstacleHeight: number;
};
export type EmplacedWeaponDefinition = {
  id: string;
  name: string;
  mountName: string;
  massKg: number;
  ammoItemId: string;
  feedCapacity: number;
  range: number;
  maxRange: number;
  burstRounds: number;
  cycleSeconds: number;
  dispersionMoa: number;
  muzzleHeight: number;
  traverseHalfArcDeg: number;
  waterCooled: boolean;
  setupSeconds: number;
  packSeconds: number;
  pivotSeconds: number;
  dragSpeedSolo: number;
  dragSpeedCrew: number;
  nation: string | null;
};
export type EmplacedWeaponPlacement = {
  id: number;
  definitionId: string;
  position: Point;
  facingRad: number;
  initialState: MountStateKind;
  initialFaction?: number;
  ammoRounds: number;
  assignedGroup?: number;
  rangedIn?: boolean;
};
export type EmplacedWeaponSnapshot = {
  destroyed: boolean;
  id: number;
  knownTick: number;
  definitionId: string;
  position: Point;
  facingRad: number;
  traverseHalfArcRad: number;
  state: MountStateKind;
  faction: number | null;
  assignedGroup: number | null;
  gunnerId: number | null;
  loaderId: number | null;
  crewIds: Array<number>;
  loadedRounds: number | null;
  reserveRounds: number | null;
  heat: number | null;
  jammed: boolean;
  overheated: boolean;
  clearingJam: boolean;
  reloading: boolean;
  shotsFired: number;
};
export type EndReason = 'stopped' | 'drawn' | 'lost' | 'notSecured' | 'noCommander' | 'noSquad';
export type FactionDefinition = {
  id: number;
  name: string;
  color: number;
  patrolDirection: PatrolDirection;
  doctrine: DoctrineOverrides;
};
export type FactionResult = {
  faction: number;
  survivors: number;
  casualties: number;
  surrendered: number;
  fled: number;
  kia: number;
  wia: number;
  walkingWounded: number;
  shotsFired: number;
  hitsLanded: number;
  friendlyFireHits: number;
  broken: number;
  shaken: number;
  rallied: number;
  brokeDuring: number;
  ralliedDuring: number;
};
export type Fate = 'killed' | 'incapacitated' | 'fled' | 'surrendered' | 'broken' | 'fit';
export type FieldworkSnapshot = {
  task: FieldworkTask;
  progress: number;
  remainingSeconds: number | null;
};
export type FieldworkTask = 'dressingOwnWound' | 'dressingComrade' | 'digging' | 'inScrape';
export type FireDiscipline = 'atWill' | 'volley' | 'holdFire';
export type FirePosture = 'auto' | 'standing' | 'kneeling' | 'prone';
export type FireTempo = 'rapid' | 'aimed' | 'deliberate';
export type Formation = 'loose' | 'line' | 'skirmishLine' | 'column';
export type GrenadeDoctrine = {
  policy: GrenadePolicy;
  maxDistance: number;
  minEnemies: number;
  safetyMargin: number;
};
export type GrenadePolicy = 'never' | 'clusters' | 'anySafeTarget' | 'emptyRifleOnly';
export type GroupDefinition = {
  id: number;
  name: string;
  faction: number;
  parent?: number;
  leader?: number;
  doctrine: DoctrineOverrides;
  standingPlan?: OrderPlan;
};
export type GroupSnapshot = {
  groupId: number;
  formation: Formation;
  headingRad: number;
  leaderId: number | null;
  /**
   * Every man who has led the group this battle, in turn, the one it followed in first. Each
   * frame fills it in; the leader now is `leader_id`.
   */
  ledBy: Array<number>;
  reorganizing: boolean;
  volleyActive: boolean;
};
export type HandoverEvent = {
  tick: number;
  previousCommanderId: number;
  newCommanderId: number;
  disruptionUntilTick: number;
};
export type HitZone = 'head' | 'torso' | 'limb';
export type ImpactEvent = {
  tick: number;
  shooterId: number;
  source: ImpactSource;
  origin: Point | null;
  impact: Point;
  kind: ImpactKind;
  hitUnitId: number | null;
  friendlyFire: boolean;
  blastRadius: number | null;
};
export type ImpactKind =
  'soldier' | 'obstacle' | 'ground' | 'vegetation' | 'maxRange' | 'blast' | 'parried';
export type ImpactSource = 'shot' | 'blast' | 'melee';
export type InTransitOrderSnapshot = {
  seq: number;
  target: OrderTarget;
  payload: OrderPayload;
  issuedTick: number;
  deliverTick: number;
  transport: OrderTransport;
  origin: Point;
  destination: Point;
};
export type Initiative = 'high' | 'low';
export type InjuryState = 'healthy' | 'lightlyWounded' | 'incapacitated' | 'killed';
export type InventoryEntry = { id: number; itemId: string; quantity: number };
export type InventorySnapshot = {
  entries: Array<InventoryEntry>;
  leftHand: number | null;
  rightHand: number | null;
  weightGrams: number;
  stowedVolumeMl: number;
  maxWeightGrams: number;
  maxStowedVolumeMl: number;
  loadFactor: number;
  uses: Array<ItemUse>;
};
export type IssueCode =
  | 'invalidMapDimensions'
  | 'invalidTerrainArrays'
  | 'excessiveScenarioElements'
  | 'excessiveLoadoutEntries'
  | 'invalidObstacle'
  | 'excessiveObstacleFootprint'
  | 'nonFiniteValue'
  | 'groupCycle'
  | 'groupDepthExceeded'
  | 'tooFewFactions'
  | 'duplicateFactionId'
  | 'invalidFactionName'
  | 'invalidFactionColor'
  | 'invalidTimeLimit'
  | 'invalidLoadoutName'
  | 'duplicateLoadoutName'
  | 'invalidLoadout'
  | 'duplicateGroupId'
  | 'invalidGroupName'
  | 'unknownGroupFaction'
  | 'unknownGroupParent'
  | 'groupParentFactionMismatch'
  | 'invalidGroupLeader'
  | 'unknownUnitGroup'
  | 'unitGroupFactionMismatch'
  | 'emptyGroup'
  | 'groupWithoutLeader'
  | 'overlappingObstacle'
  | 'blockedPatrolPoint'
  | 'duplicateUnitId'
  | 'unknownUnitFaction'
  | 'unknownUnitDefinition'
  | 'blockedUnitPlacement'
  | 'overlappingUnitPlacement'
  | 'invalidDoctrine'
  | 'invalidInventoryDoctrine'
  | 'unknownUnitLoadout'
  | 'factionUnitLimitExceeded'
  | 'emptyFaction'
  | 'noPatrolPoints'
  | 'steepTransitions'
  | 'disconnectedRegions'
  | 'engagementDistanceExceedsWeaponRange'
  | 'duplicateObjectiveId'
  | 'invalidObjectiveZone'
  | 'unknownObjectiveFaction'
  | 'blockedObjectiveZone'
  | 'invalidOfficerMode'
  | 'duplicateEmplacedWeaponId'
  | 'unknownEmplacedWeaponDefinition'
  | 'blockedEmplacedWeapon'
  | 'unknownEmplacedWeaponFaction'
  | 'unknownEmplacedWeaponGroup'
  | 'invalidEmplacedWeapon'
  | 'invalidStandingPlan';
export type IssueSeverity = 'error' | 'warning';
export type ItemCategory =
  'weapon' | 'ammo' | 'grenade' | 'tool' | 'medical' | 'ration' | 'water' | 'bayonet' | 'blade';
export type ItemDefinition = {
  id: string;
  name: string;
  category: ItemCategory;
  massGrams: number;
  volumeMl: number;
  handsRequired: number;
  lengthMm: number;
  widthMm: number;
  weaponId: string | null;
};
export type ItemUse = { itemId: string; count: number };
export type ItemUseKind = 'grenade' | 'medical' | 'ration' | 'water';
export type ItemUseProperties = {
  kind: ItemUseKind;
  blastRadius?: number;
  damage?: number;
  cooldownSeconds?: number;
  throwDispersionMoa?: number;
  healAmount?: number;
  restoreAmount?: number;
  useThreshold?: number;
};
export type LoadoutEntry = { itemId: string; quantity: number };
export type ManReport = {
  id: number;
  definitionId: string;
  group: number | null;
  /**
   * The squad he led in the first battle, from the start or after taking it over.
   */
  led: number | null;
  fate: Fate;
  /**
   * Lightly wounded, and on his feet.
   */
  walkingWounded: boolean;
};
export type MapPreset = { id: string; name: string; description: string; map: ArenaMap };
export type Material = 'stone' | 'brick' | 'timber' | 'earth';
export type MedicalDoctrine = {
  policy: MedicalPolicy;
  safeSeconds: number;
  cooldownSeconds: number;
  aidComrades: boolean;
};
export type MedicalPolicy = 'never' | 'outOfContact' | 'lowHealth';
export type Mission = 'patrol' | 'hold';
export type MoraleSnapshot = {
  state: MoraleStateKind;
  morale: number;
  suppression: number;
  exertion: number;
  stance: Stance;
};
export type MoraleStateKind = 'steady' | 'shaken' | 'pinned' | 'broken' | 'surrendered' | 'wary';
export type MountStateKind = 'emplaced' | 'pivoting' | 'packing' | 'packed' | 'settingUp';
export type NamedLoadout = { name: string; entries: Array<LoadoutEntry> };
export type NonBattleCondition = 'dysentery' | 'exhausted' | 'chronicStress';
export type ObjectiveZoneDefinition = {
  id: number;
  name: string;
  shape: ObjectiveZoneShape;
  holdSeconds: number;
  initialOwner?: number;
};
export type ObjectiveZoneShape =
  | { kind: 'circle'; center: Point; radius: number }
  | { kind: 'rect'; x: number; y: number; width: number; height: number };
export type ObjectiveZoneSnapshot = {
  id: number;
  owner: number | null;
  capturingFaction: number | null;
  progress: number;
  contested: boolean;
};
export type Obstacle = {
  x: number;
  y: number;
  width: number;
  height: number;
  heightMetres: number;
};
export type OfficerExperience = 'green' | 'regular' | 'veteran' | 'master';
export type OfficerModeConfig = {
  playerFaction: number;
  commanderUnitId?: number;
  allowAllSeeingViewer: boolean;
};
export type OfficerSnapshot = {
  playerFaction: number;
  activeCommanderId: number | null;
  allowAllSeeingViewer: boolean;
  commanderExperience: OfficerExperience;
  directSpan: number;
  activeDirectGroups: number;
  maxQueueSteps: number;
  maxContingencies: number;
  effectiveVoiceRange: number;
  effectiveWhistleRange: number;
  commandStretch: number;
  commandAxis: Point;
  handoverUntilTick: number;
  /**
   * The newest change of commander, which the map announces for a few seconds.
   */
  lastHandover: HandoverEvent | null;
  /**
   * Every change of commander this battle, oldest first, up to the log's bound (#318).
   */
  recentHandovers: Array<HandoverEvent>;
  commanderMove: Point | null;
  followGroupId: number | null;
  followDistanceM: number | null;
  inTransitOrders: Array<InTransitOrderSnapshot>;
  activeGroupOrders: Array<ActiveGroupOrderSnapshot>;
  recentContingencies: Array<ContingencyEvent>;
  recentCompliance: Array<ComplianceEvent>;
  recentUndelivered: Array<UndeliveredOrder>;
  /**
   * The player's squads that broke, rallied or surrendered, oldest first (#318).
   */
  recentSquadNerve: Array<SquadNerveEvent>;
};
export type OperationPlan = {
  name: string;
  /**
   * What the squads will do, in a sentence or two.
   */
  description: string;
  /**
   * The standing plans it gives. A group of the side not listed keeps the setup's.
   */
  squads: Array<SquadPlan>;
};
export type OperationPreset = {
  id: string;
  name: string;
  /**
   * The briefing before the first battle.
   */
  description: string;
  setup: OperationSetup;
  /**
   * The plans for the first battle that the player chooses from, the first unless he picks
   * another. Empty if the setup's own is the only one.
   */
  plans: Array<OperationPlan>;
  /**
   * Those for the second battle, which he chooses from in the break, in the same way.
   */
  secondPlans: Array<OperationPlan>;
};
export type OperationSetup = {
  /**
   * The side whose survivors fight both battles. In Officer Mode, the player's.
   */
  faction: number;
  /**
   * The first battle. Its seed and Officer Mode setting are the operation's.
   */
  first: Scenario;
  /**
   * Where the men of `faction` may stand when the first battle starts, on its map, under the rules
   * of `deployment_areas`. Empty if the player may not move them.
   */
  startAreas: DeploymentAreas;
  /**
   * The second battle, on the same ground or some of it (`map_shift`), with a place for every man
   * of `faction` who fights the first. Its other men of that side are reinforcements, in new
   * squads. The enemy is a new force.
   */
  second: Scenario;
  /**
   * How many metres further east the second map lies than the first, or west if negative: a point
   * at `x` on the first is at `x - map_shift` on the second. What both show must be the same.
   */
  mapShift: number;
  /**
   * Where the men of `faction` may stand when the second battle starts, on its map. All of them
   * are in these areas as authored, and no enemy is.
   */
  deploymentAreas: DeploymentAreas;
};
export type OrderInput = { target: OrderTarget; payload: OrderPayload; plan?: OrderPlan };
export type OrderPayload =
  | { kind: 'requestFire'; center: Point }
  | { kind: 'commanderMove'; destination: Point; route?: RoutePreference }
  | { kind: 'commanderFollow'; groupId: number; distanceM: number }
  | { kind: 'moveAdvance'; destination: Point; route?: RoutePreference }
  | { kind: 'hold'; position?: Point }
  | { kind: 'assaultCharge'; targetPoint: Point }
  | { kind: 'fallBackRally'; destination: Point }
  | { kind: 'fireOnBeatenZone'; center: Point; radius: number }
  | { kind: 'setFormation'; formation: Formation }
  | { kind: 'setFireDiscipline'; discipline: FireDiscipline }
  | { kind: 'orientEmplaced'; mountId: number; targetPoint: Point }
  | { kind: 'relocateEmplaced'; mountId: number; destination: Point; facingRad: number }
  | { kind: 'cancelOrder' };
export type OrderPlan = { steps: Array<OrderStep>; contingencies: Array<ContingencyBranch> };
export type OrderStep = { payload: OrderPayload; advanceWhen: StepCompletion };
export type OrderTarget =
  | { kind: 'commanderSelf' }
  | { kind: 'group'; groupId: number }
  | { kind: 'nearbyVoice'; radiusM: number };
export type OrderTransport = 'selfDirect' | 'voice' | 'whistle' | 'messenger';
export type OutOfAmmoBehavior = 'withdraw' | 'continueDoctrine';
export type PatrolDirection = 'forward' | 'reverse';
export type Point = { x: number; y: number };
export type PositionPreference = 'cover' | 'concealment';
export type RegroupReport = {
  /**
   * The side that fights on.
   */
  faction: number;
  result: BattleResult;
  verdict: Verdict;
  /**
   * What the first battle left of its squads. Empty if the player stopped it.
   */
  squads: Array<SquadTally>;
  /**
   * His men one by one, in ID order. Empty if he stopped it.
   */
  men: Array<ManReport>;
  /**
   * Officer Mode: who commands the second battle. `None` when the operation is over.
   */
  commander: number | null;
  /**
   * The part of a squad's losses that still weighs on it after the break.
   */
  lossesWeigh: number;
  /**
   * Groups of the deployment that did not fight the first battle.
   */
  reinforcements: Array<number>;
  /**
   * New men of the deployment in squads that fought, each in the place of a man taken prisoner.
   */
  replacements: Array<number>;
  /**
   * How many metres further east the map of the second battle lies, or west if negative.
   */
  mapShift: number;
  /**
   * Where on that map he may put his men.
   */
  deploymentAreas: DeploymentAreas;
  /**
   * The finished rifle pits there.
   */
  pits: Array<Point>;
  /**
   * `None` when the operation is over.
   */
  deployment: Deployment | null;
  /**
   * Who leads each squad of `deployment` when the second battle starts: a deputy where the man
   * listed cannot, and the leaders of fresh squads too. Empty when the operation is over.
   */
  leaders: Array<SquadLeader>;
};
export type ResolvedGroupDoctrine = {
  groupId: number;
  effective: Doctrine;
  provenance: DoctrineProvenance;
};
export type ResolvedUnitDoctrine = {
  unitId: number;
  effective: Doctrine;
  provenance: DoctrineProvenance;
};
export type ResolvedUnitInventory = {
  unitId: number;
  inventory: InventorySnapshot | null;
  heldWeaponRange: number | null;
};
export type ResultReason =
  | 'elimination'
  | 'simultaneous_elimination'
  | 'timeout'
  | 'stopped'
  | 'rout'
  | 'objective'
  | 'objective_held'
  | 'stalemate'
  | 'broke_off';
export type Room = { x: number; y: number; material: Material };
export type RoutePreference = 'fastest' | 'protected';
export type Rule = { min: number; max: number; step: number };
export type Scenario = {
  map: ArenaMap;
  seed: number;
  factions: Array<FactionDefinition>;
  groups: Array<GroupDefinition>;
  units: Array<UnitPlacement>;
  loadouts: Array<NamedLoadout>;
  objectiveZones: Array<ObjectiveZoneDefinition>;
  emplacedWeapons: Array<EmplacedWeaponPlacement>;
  officerMode?: OfficerModeConfig;
  timeLimit: number | null;
};
export type ScenarioAnalysis = {
  structuralValid: boolean;
  canStart: boolean;
  issues: Array<AnalysisIssue>;
  cells: Array<TerrainCellInfo>;
  steepEdges: Array<Point>;
  unitDoctrines: Array<ResolvedUnitDoctrine>;
  groupDoctrines: Array<ResolvedGroupDoctrine>;
  unitInventories: Array<ResolvedUnitInventory>;
};
export type ScenarioPreset = { id: string; name: string; description: string; scenario: Scenario };
export type Shell = 'he' | 'shrapnel';
export type Snapshot = {
  tick: number;
  elapsed: number;
  units: Array<UnitSnapshot>;
  result: BattleResult | null;
  impacts: Array<ImpactEvent>;
  viewerContacts: Array<ViewerContact>;
  groups: Array<GroupSnapshot>;
  objectives: Array<ObjectiveZoneSnapshot>;
  emplacedWeapons: Array<EmplacedWeaponSnapshot>;
  officer?: OfficerSnapshot;
};
export type SquadFormationLayout = { formation: Formation; offsets: Array<Point> };
export type SquadGun = {
  definitionId: string;
  /**
   * Local offset from the squad's anchor (forward, right), in metres.
   */
  offset: Point;
  /**
   * Starting rounds, loaded and reserve together.
   */
  ammoRounds: number;
};
export type SquadLeader = { group: number; leader: number };
export type SquadMember = {
  definitionId: string;
  /**
   * Local offset from the squad's anchor (forward, right), in metres.
   */
  offset: Point;
  /**
   * The squad's designated leader; exactly one member of a template leads.
   */
  leader: boolean;
};
export type SquadNerveEvent = { tick: number; groupId: number; kind: SquadNerveKind };
export type SquadNerveKind = 'broke' | 'rallied' | 'surrendered';
export type SquadPlan = { group: number; plan: OrderPlan };
export type SquadTally = {
  faction: number;
  group: number | null;
  /**
   * Who leads the group now; `None` when nobody is left to.
   */
  leader: number | null;
  /**
   * Men it started the battle with.
   */
  started: number;
  fit: number;
  /**
   * Of the fit men, those with a light wound.
   */
  fitWounded: number;
  /**
   * Of the fit men, those neither Steady nor Shaken (ADR 0014 §6).
   */
  fitWary: number;
  /**
   * Of the fit men, those Shaken.
   */
  fitShaken: number;
  broken: number;
  killed: number;
  incapacitated: number;
  /**
   * Of the killed and incapacitated, those who had broken before they fell.
   */
  fellBroken: number;
  fled: number;
  surrendered: number;
};
export type SquadTemplate = {
  id: string;
  /**
   * Display name, e.g. "French rifle squad (escouade)".
   */
  name: string;
  /**
   * Name given to each placed group, numbered per faction (e.g. "Escouade 2").
   */
  groupName: string;
  description: string;
  members: Array<SquadMember>;
  gun: SquadGun | null;
  doctrine: DoctrineOverrides;
  /**
   * The nation the squad belongs to (that of its soldiers), for the palette filter.
   */
  nation: string | null;
  /**
   * Layouts for placing the squad in a drill formation, which the placed squad then keeps
   * (its doctrine's `formation`). Empty for teams that do not drill in formation (HQs, MG
   * teams); the `members` offsets are the open-order (`Loose`) layout.
   */
  formations: Array<SquadFormationLayout>;
  /**
   * Squads placed with this one as its subordinate groups, in order (a section's escouades, a
   * Zug's Gruppen); `members` are then its commander's group. Empty for a single squad.
   */
  subsquads: Array<SubSquad>;
};
export type Stance = 'standing' | 'prone' | 'kneeling';
export type StepCompletion =
  | { kind: 'immediate' }
  | { kind: 'onArrival'; radiusM: number }
  | { kind: 'onFormationReady' }
  | { kind: 'afterSeconds'; seconds: number }
  | { kind: 'onObjectiveCaptured'; objectiveId: number }
  | { kind: 'onGroupStepCompleted'; groupId: number; stepIndex: number };
export type SubSquad = {
  /**
   * The squad template it copies, e.g. "fr-escouade-1914".
   */
  templateId: string;
  /**
   * Name given to the placed group, numbered per faction (e.g. "Escouade 3").
   */
  groupName: string;
  members: Array<SquadMember>;
  doctrine: DoctrineOverrides;
  /**
   * Layouts for the parent's drill formations, one offset per member in `members` order.
   */
  formations: Array<SquadFormationLayout>;
};
export type Surface = 'open' | 'road' | 'mud' | 'brush' | 'woodland';
export type SurfaceDefinition = {
  id: Surface;
  name: string;
  movementMultiplier: number;
  spottingMultiplier: number;
  vegetationHeight: number;
  vegetationStopPerMetre: number;
  color: number;
};
export type Sustainment = {
  nutrition: number;
  hydration: number;
  needsFactor: number;
  nutritionShortage: boolean;
  hydrationShortage: boolean;
};
export type TempoLatitude = 'strict' | 'limited' | 'free';
export type TerrainCellInfo = {
  surface: Surface;
  elevation: number;
  movementMultiplier: number;
  traversable: boolean;
};
export type TerrainDelta = {
  revision: number;
  changedTick: number;
  cells: { [key in number]: TerrainCellInfo };
  /**
   * Cell index and new height in centimetres (zero means rubble).
   */
  walls: Array<[number, number]>;
  roofs: Array<number>;
  cleared: Array<number>;
  craters: Array<number>;
};
export type TerrainStatus = {
  surface: Surface;
  elevation: number;
  movementMultiplier: number;
  revealed: boolean;
  protection: number | null;
};
export type UndeliveredOrder = { tick: number; seq: number; groupId: number | null };
export type UnitContactsUpdate = {
  unitId: number;
  contacts: Array<ContactSnapshot>;
  terrain: TerrainStatus;
  sustainment: Sustainment | null;
  mobilityFactor: number | null;
  morale: MoraleSnapshot | null;
  weapon: WeaponStatusSnapshot | null;
  vitals: WoundSnapshot | null;
  fieldwork: FieldworkSnapshot | null;
};
export type UnitDefinition = {
  id: string;
  name: string;
  maxHp: number;
  speed: number;
  eyeHeight: number;
  muzzleHeight: number;
  bodyRadius: number;
  bodyHeight: number;
  targetHeights: Array<number>;
  spottingRange: number;
  voiceRange: number;
  reportDelaySeconds: number;
  marksmanshipMoa: number;
  aim: AimSkillDefinition | null;
  drill: number;
  movingFireMultiplier: number;
  maxWeightGrams: number;
  maxStowedVolumeMl: number;
  defaultLoadout: Array<LoadoutEntry>;
  defaultProficiencies: Array<WeaponProficiency>;
  nation: string | null;
};
export type UnitInventoryUpdate = { unitId: number; version: number; inventory: InventorySnapshot };
export type UnitLoadout =
  { kind: 'named'; name: string } | { kind: 'inline'; entries: Array<LoadoutEntry> };
export type UnitPlacement = {
  id: number;
  faction: number;
  definitionId: string;
  position: Point;
  doctrine: DoctrineOverrides;
  group?: number;
  loadout?: UnitLoadout;
  startingCondition?: number;
  nonBattleCondition?: NonBattleCondition;
  proficiencies?: Array<WeaponProficiency>;
  officerExperience?: OfficerExperience;
};
export type UnitSnapshot = {
  id: number;
  faction: number;
  position: Point;
  hp: number | null;
  behavior: Behavior;
  targetId: number | null;
  shotsFired: number;
  terrain: TerrainStatus;
  inventory: InventorySnapshot | null;
  sustainment: Sustainment | null;
  mobilityFactor: number | null;
  contacts: Array<ContactSnapshot>;
  morale: MoraleSnapshot | null;
  weapon: WeaponStatusSnapshot | null;
  vitals: WoundSnapshot | null;
  fieldwork: FieldworkSnapshot | null;
};
export type Validation = { valid: boolean; issues: Array<ValidationIssue> };
export type ValidationIssue = { code: IssueCode; message: string; unitId: number | null };
export type Verdict =
  | {
      kind: 'goesOn';
      /**
       * Whether the side held every objective when the battle ended. If not, the enemy was driven
       * off first, and its men take the position over in the break.
       */
      secured: boolean;
    }
  | { kind: 'ends'; reason: EndReason };
export type Viewer =
  | { kind: 'allSeeing' }
  | { kind: 'faction'; factionId: number }
  | { kind: 'group'; groupId: number }
  | { kind: 'commander'; unitId: number };
export type ViewerContact = {
  enemyId: number;
  faction: number;
  position: Point;
  source: ContactSource;
  currentlySeen: boolean;
  observedTick: number;
  ageSeconds: number;
  hops: number;
  errorRadius: number;
};
export type WeaponDefinition = {
  id: string;
  range: number;
  maxRange: number;
  damage: number;
  dispersionMoa: number;
  ammoItemId: string;
  cooldown: number;
  movingFireMultiplier: number;
  lineUpFactor: number;
  sightFloorMoa: number;
};
export type WeaponProficiency = 'heavyMg' | 'fieldArtillery';
export type WeaponStatusSnapshot = {
  readyItemId: string | null;
  bladeDrawn: boolean;
  magazineLoaded: number | null;
  magazineCapacity: number | null;
  reloading: boolean;
  fixedBayonet: string | null;
  switching: boolean;
  sheathing: boolean;
};
export type WoundSnapshot = {
  condition: number;
  injury: InjuryState;
  bleeding: boolean;
  stabilized: boolean;
  lastHitZone: HitZone | null;
  nonBattleCondition: NonBattleCondition | null;
};

/** Compact unit record layout (`crates/sim-core/src/compact_layout.rs`). */
export const COMPACT_LAYOUT = {
  unitBytes: 48,
  offset: {
    x: 0,
    y: 8,
    hp: 16,
    id: 24,
    faction: 28,
    shotsFired: 32,
    targetId: 36,
    behavior: 40,
    flags: 41,
    morale: 42,
    reserved: 43,
    knownTick: 44,
  },
  flag: {
    hasTarget: 1,
    kneeling: 2,
    supplyWithheld: 4,
    hpWithheld: 8,
    crouched: 16,
    ducked: 32,
    stateWithheld: 64,
  },
  morale: {
    stateMask: 7,
    prone: 8,
    injuryShift: 4,
    injuryMask: 48,
    bleeding: 64,
    crewingMount: 128,
  },
  behaviors: [
    'searching',
    'investigating',
    'advancing',
    'engaging',
    'fallingBack',
    'defending',
    'dead',
    'pinned',
    'routing',
    'surrendered',
    'fled',
    'charging',
    'melee',
    'incapacitated',
  ],
  moraleStates: [null, 'steady', 'shaken', 'pinned', 'broken', 'surrendered', 'wary'],
  injuryStates: ['healthy', 'lightlyWounded', 'incapacitated', 'killed'],
} as const;

/** Officer Mode plan limits enforced by `validate_order_plan` (`orders/experience.rs`). */
export const ORDER_PLAN_LIMITS = {
  maxSteps: 4,
  maxContingencies: 2,
  maxContingencySteps: 2,
  maxLabelLength: 48,
} as const;

/** Officer Mode contact reports (`orders/contact_reports.rs`): the commander keeps one for `keptSeconds` after it reaches him. */
export const COMMANDER_REPORTS = { keptSeconds: 90 } as const;

/** Group hierarchy limits (`groups/mod.rs`): doctrine resolution walks at most `maxDepth` ancestors. */
export const GROUP_LIMITS = { maxDepth: 8 } as const;

/** Objective capture rules (`objectives/mod.rs`): a zone takes at least `minHoldSeconds` to capture, whatever shorter `holdSeconds` it authors (ADR 0031 §4). */
export const OBJECTIVE_RULES = { minHoldSeconds: 45 } as const;
