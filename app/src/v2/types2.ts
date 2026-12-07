// JSON shapes of the v2 engine (crates/dr-core/src/v2: catalog.rs, planner.rs, stats.rs, dps.rs), oath
// generation of the game (data FORMAT 4). Field names are the Rust ones (snake_case).
import type { Attr, SaveEntry } from '../lib/types'

export type { Attr, SaveEntry }

export interface AttrInfo2 {
  name: string
  desc: string
  /** `percent`, `integer`, `flat`, `multiplier` or `none` (flags and texts). */
  format: string
  digits: number
  icon: string | null
  visible: boolean
}

export interface PanelSection {
  key: string
  /** English title; the UI translates `v2.panel.<key>`. */
  title: string
  tags: string[]
}

export interface SlotInfo2 {
  slot: number
  /** Item tag name (`Head`, `Ring1`...). */
  key: string
  name: string
  icon: string | null
}

export interface StanceInfo {
  stance: number
  /** Weapon family (`Axes`). */
  key: string
  name: string
  icon: string | null
  oaths: string[]
}

export interface WeaponInfo2 {
  row: string
  name: string
  icon: string | null
  stance: number
}

export interface Affix2 {
  row: string
  tag: string
  value: number
  per_level: number
  rollable: boolean
  min_item_level: number
}

export interface Modifier2 {
  tag: string
  name: string
  desc: string
  slots: number[]
  weapon: boolean
}

export interface RuneInfo {
  row: string
  name: string
  icon: string | null
  band: string
  element: string
  ladder: number
}

export interface OathwordInfo {
  id: string
  /** `Weapon`, `Chest` or `Gloves`. */
  slot: string
  runes: string[]
  name: string
  rule_text: string
}

export interface NodeEffect {
  target: string
  tag: string
  per_rank: number
}

export interface OathNode {
  id: string
  /** `Stat`, `Attack`, `Sigil`, `Modifier`, `Notable`, `Capstone`. */
  kind: string
  /** `Primary`, `Secondary` or `None`. */
  slot: string
  /** Points spent in the tree before the node's row opens. */
  row_points: number
  column: number
  ranks: number
  free: boolean
  requires: string | null
  name: string
  text: string
  cap: string | null
  effects: NodeEffect[]
  attack_options: string[]
  sigil_options: string[]
  icon: string | null
}

export interface OathTree {
  id: string
  stance: number
  name: string
  theme: string
  fantasy: string
  icon: string | null
  background: string | null
  basic_attack_multiplier: number
  nodes: OathNode[]
}

export interface SigilMod {
  tag: string
  name: string
  desc: string
}

export interface SigilInfo {
  id: string
  name: string
  element: string
  families: string[]
  icon: string | null
  desc: string
  damage_mult: number
  modifiers: SigilMod[]
}

export interface AttackInfo2 {
  id: string
  name: string
  desc: string
  icon: string | null
  stance: number
  primary: boolean
  energy: number
  damage_mult: number
  oath_cast_scale: number
  damage_bonus_tag: string
  energy_reduction_tag: string
}

/** A skill-like row: main tree option, elven node, card. */
export interface SkillNode2 {
  row: string
  name: string
  title: string
  desc: string
  icon: string | null
  /** 0: no cap. */
  max_level: number
  /** Skill points a level costs (`RequiredSkillPoints`). */
  points: number
  /** Bonus per level. */
  bonuses: [string, number][]
}

export interface TreeNode2 {
  id: string
  /** `Start`, `Small`, `Large`, `Choice`, `Endless` (any case). */
  kind: string
  x: number
  y: number
  size?: number
  // The extractor's skill_tree.json gives w/h; the engine gives `size`.
  w?: number
  h?: number
  icon: string | null
  /** The node's own row (none for choice nodes, whose rows are `options`). */
  skill: SkillNode2 | null
  options: SkillNode2[]
}

export interface SkillTree2 {
  canvas: [number, number]
  start: string
  nodes: TreeNode2[]
  links: [string, string][]
}

export interface ElvenBranch {
  key: string
  name: string
  nodes: SkillNode2[]
}

export interface CardInfo {
  id: string
  /** `Common`, `Rare`, `Lord`, `Mark`. */
  kind: string
  name: string
  desc: string
  icon: string | null
  max: number
  bonuses: [string, number][]
  complete: [string, number][]
}

export interface StatusEffectInfo2 {
  row: string
  name: string
  desc: string
  icon: string | null
  max_stack: number
  positive: boolean
  attributes: [string, number][]
}

export interface Catalog2 {
  generation: number
  build: string
  lang: string
  languages: string[]
  attributes: Record<string, AttrInfo2>
  panel: PanelSection[]
  slots: SlotInfo2[]
  rarities: [number, string][]
  stances: StanceInfo[]
  weapons: WeaponInfo2[]
  affixes: Affix2[]
  modifiers: Modifier2[]
  runes: RuneInfo[]
  oathwords: OathwordInfo[]
  oaths: OathTree[]
  sigils: SigilInfo[]
  attacks: AttackInfo2[]
  skill_tree: SkillTree2
  elven_tree: ElvenBranch[]
  cards: CardInfo[]
  /** Sigil progression trees (DT_SigilTrees; empty before build 27112094). Not shown yet. */
  sigil_trees?: SigilTreeRow[]
  status_effects?: StatusEffectInfo2[]
}

export interface SigilAnswerRow {
  id: string
  name: string
  text: string
  tag: string
  kit: string
}

export interface SigilQuestionRow {
  key: string
  question: string
  /** Rune band that opens the question. */
  rune: string
  answers: SigilAnswerRow[]
  leaf: SigilAnswerRow | null
}

export interface SigilTreeRow {
  sigil: string
  name: string
  spirit: string
  deep_tag: string
  questions: SigilQuestionRow[]
}

export interface ItemView2 {
  /** Equipment slot; null for the weapon. */
  slot: number | null
  row: string
  name: string
  rarity: number
  tier: number
  icon: string | null
  /** Lines of the item, the monogram aside. */
  attributes: Attr[]
  sockets: (string | null)[]
  /** Monogram modifier tag (`EasyRPG.Items.Modifiers.<X>`). */
  monogram: string | null
  temper: number
  /** Gamble upgrades (already in the line values). */
  hearts: number
  /** Tags of the lines that rolled lucky. */
  lucky: string[]
}

export interface OathState {
  subclass: string
  ranks: Record<string, number>
  choices: Record<string, string>
}

export interface SigilTreeState {
  kills: number
  answers: unknown[]
  order: unknown[]
}

export interface SkillLevel {
  table: string
  row: string
  level: number
}

export interface CharacterView2 {
  save: string
  name: string
  level: number
  race: string
  /** Stance of the weapon in hand (`E_DR_Stance`). */
  stance: number
  /** Allocated points per characteristic tag. */
  characteristics: Record<string, number>
  items: ItemView2[]
  weapon: ItemView2 | null
  /** Owned rows of the main tree; rows above level 1 (Endless nodes) in `tree_ranks`. */
  tree: string[]
  tree_ranks: Record<string, number>
  /** Main tree points left once the save's nodes are paid (each level costs its node's `points`). */
  skill_points: number
  /** Oath tree points the character has; null while the engine can't read them. */
  oath_points: number | null
  /** Oath per stance (keys are stance numbers). */
  oaths: Record<string, OathState>
  sigil_kills: Record<string, number>
  sigil_trees: Record<string, SigilTreeState>
  /** Card id -> copies held. */
  cards: Record<string, number>
  rolled_cards: string[]
  /** Elven branch -> flowers planted. */
  elven: Record<string, number>
  /** Elven tree node -> rank. */
  elven_nodes: Record<string, number>
  skills: SkillLevel[]
  status_effects: Record<string, number>
  found_rune_words: string[]
  health: number
  energy: number
}

/** New values of an item. `monogram` absent keeps the item's, null removes it. */
export interface ItemEdit {
  attributes: Attr[]
  sockets?: (string | null)[]
  monogram?: string | null
}

/** Where the hits land, for the distance bonuses (Close Quarters within 5 m, Long Shot past 6 m). */
export type Distance2 = 'neither' | 'near' | 'far'

export interface Situation2 {
  oath_mastery: number
  heart_stoneskin: number
  distance: Distance2
}

/** Edits of the loaded character; every absent or null field keeps the save's value. */
export interface BuildInput2 {
  items: Record<number, ItemEdit>
  weapon: ItemEdit | null
  weapon_row: string | null
  tree: string[] | null
  tree_ranks: Record<string, number> | null
  oaths: Record<number, OathState>
  stance: number | null
  characteristics: Record<string, number> | null
  cards: Record<string, number> | null
  elven_nodes: Record<string, number> | null
  status_effects: Record<string, number> | null
  effects: Attr[]
  situation: Situation2
  /** Other skill rows (stance skills, crafting); absent: the save's. */
  skills?: SkillLevel[] | null
}

export interface Derived {
  max_health: number
  health_regen: number
  recovery_limit: number
  armor: number
  armor_reduction: number
  damage_reduction: number
  effective_health: number
  max_energy: number
  energy_regen: number
  crit_chance: number
  crit_damage: number
  attack_speed: number
  boss_mult: number
  sigil_crit_chance: number
  sigil_crit_damage: number
  sigil_charge_speed: number
  sigil_damage: number
  damage: number
  more: number
  choice: number
  endless: number
}

export interface AttackDps2 {
  id: string
  name: string
  /** `primary`, `secondary` or `basic`. */
  slot: string
  damage_mult: number
  /** `OathCastScale` of the attack row (1 for the basic attack). */
  oath_cast_scale: number
  bonus: number
  energy: number
  cast_time: number
  hit: number
  hit_boss: number
  extra: number
  extra_boss: number
  casts_per_sec: number
  dps: number
  dps_boss: number
}

export interface SigilDps {
  id: string
  name: string
  slot: string
  element: string
  skill_mult: number
  crit_chance: number
  crit_mult: number
  hit: number
  hit_boss: number
  charges_per_sec: number
  fires_per_sec: number
  dps: number
  dps_boss: number
}

export interface Dps2 {
  attacks: AttackDps2[]
  basic: AttackDps2
  sigils: SigilDps[]
  player_hit: number
  attack_time_share: number
  basic_share: number
  total: number
  total_boss: number
}

export interface SourceLine {
  source: string
  tag: string
  value: number
}

export interface StatsView2 {
  attributes: Record<string, number>
  derived: Derived
  groups: Record<string, number>
  cards: Record<string, number>
  dps: Dps2
  sources: SourceLine[]
  assumptions: string[]
  elapsed_ms: number
}

/** Relative changes (0.01 = +1 %) of a probe or of an item swap. */
export interface Impact2 {
  tag: string
  delta: number
  dps: number
  dps_boss: number
  max_health: number
  armor: number
  damage_reduction: number
  effective_health: number
  /** Attributes that moved, the probed one aside (0: invisible to the engine). */
  changed: number
}

export interface When2 {
  status?: [string, number][]
  attrs?: [string, number][]
  stance?: number | null
  grants?: boolean
}

export type Probe2 = [string, number] | { tag: string; delta: number; when: When2 }

export interface Candidate2 {
  row: string
  attributes: Attr[]
  rarity: number
  tier: number
  /** Equipment slot; null for a weapon. */
  slot: number | null
  monogram: string | null
}

export interface InvItem2 extends ItemView2 {
  index: number
  amount: number
  locked: boolean
  inherent: string[]
  pools: string[][]
  slots: number[]
  weapon: boolean
  stance: number | null
}

export interface Container2 {
  id: string
  /** `inventory`, `stash` or `fort`. */
  kind: string
  number: number
  size: number
  items: InvItem2[]
  saved: number
}

/** What the gains rank: DPS (normal or boss), or survival. */
export type Objective2 = 'dps' | 'dps_boss' | 'effective_health' | 'max_health'

// ---- build search (optimize.rs) ----

/** What the build search maximises. */
export type OptObjective2 = 'dps' | 'dps_boss'

/** Options of a search (all optional: the engine's defaults are every part on, top 10, 40000 evaluations). */
export interface OptimizeOpts {
  objective?: OptObjective2
  /** Other stances (with a weapon the character owns) and every oath of each. */
  oaths?: boolean
  /** Place the oath points again (off: the current oath keeps the save's ranks). */
  oath_points?: boolean
  /** Sigil and modifier picks of the oath's choice nodes. */
  sigils?: boolean
  /** Main tree choice nodes. */
  tree?: boolean
  /** Gain of one typical roll of each stat. */
  stat_priorities?: boolean
  /** Oath points to place; null: the points spent in the save's current oath. */
  oath_budget?: number | null
  top_n?: number
  max_evaluations?: number
  lang?: string | null
}

/** One attack of a rotation: how often it is used and what it deals. */
export interface RotationLine2 {
  attack: string
  slot: 'primary' | 'secondary' | 'basic'
  casts_per_sec: number
  /** Share of the time spent in it, in %. */
  time_share_pct: number
  dps: number
  dps_boss: number
}

/** One damage source of a build. */
export interface DpsLine2 {
  source: string
  kind: 'attack' | 'basic' | 'sigil'
  dps: number
  dps_boss: number
  /** Share of the objective's total, in %. */
  share_pct: number
}

export interface OptResult2 {
  label: string
  stance: number
  stance_name: string
  weapon: string
  oath: string
  oath_name: string
  primary_sigil: string | null
  secondary_sigil: string | null
  /** Objective value and its change over the current build, in %. */
  value: number
  delta_pct: number
  /** The build to compute as a what-if. */
  build: BuildInput2
  /** What to change, in game names ("Oath: …", "Primary sigil: …"). */
  changes: string[]
  /** Where the damage comes from compared with the current build. */
  why: string[]
  /** Open assumptions the result leans on. */
  notes: string[]
  rotation: RotationLine2[]
  dps_split: DpsLine2[]
}

export interface StatPriority2 {
  tag: string
  name: string
  /** The probed roll. */
  delta: number
  gain_pct: number
}

export interface Optimize2 {
  objective: OptObjective2
  baseline_value: number
  baseline: OptResult2
  results: OptResult2[]
  stat_priorities: StatPriority2[]
  assumptions: string[]
  evaluated: number
  /** The evaluation cap stopped the search before its end. */
  truncated: boolean
  elapsed_ms: number
}
