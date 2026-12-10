// State of the v2 screens (oath generation): the character read from a save, the edits made to it, and the
// stats, DPS and gains the v2 engine computes for them. Mirrors lib/store.svelte.ts where the concepts match.
import { debug } from '../lib/debug.svelte'
import { i18n, t } from '../lib/i18n.svelte'
import { api2 } from './api2'
import type {
  Attr,
  BuildInput2,
  Candidate2,
  Catalog2,
  CharacterView2,
  Container2,
  Impact2,
  InvItem2,
  ItemEdit,
  ItemView2,
  Objective2,
  OathState,
  OptObjective2,
  OptResult2,
  Optimize2,
  OathTree,
  Probe2,
  SaveEntry,
  Situation2,
  StatsView2,
} from './types2'

export type Selection = number | 'weapon' | null
/** Overlays of the main screen. */
export type View = 'oath' | 'tree' | 'progress' | 'inventory' | 'optimize' | null
export type ProgressTab = 'cards' | 'elven' | 'characteristics' | 'sigils'

export const CHAR_PREFIX = 'EasyRPG.Attributes.Characteristics.'
/** Characteristics a point can go to (stats.rs CHARACTERISTIC_NAMES; Fortitude is `Stamina`, Endurance
 *  `Intelligence`, Foresight `Wisdom` in the tags). */
export const CHARACTERISTICS = ['Strength', 'Agility', 'Stamina', 'Intelligence', 'Wisdom', 'Luck'].map((n) => CHAR_PREFIX + n)
const MOD_PREFIX = 'EasyRPG.Items.Modifiers.'
const OBJECTIVE_KEY = 'dr-planner.v2.objective'
const FELLOWSHIP_KEY = 'dr-planner.v2.fellowship'

/** Fellowship ranks: account-wide and not in the save, so the planner keeps the last ones entered. */
function loadFellowship(): { fellowship_vigor: number; fellowship_steadfast: number } {
  try {
    const o = JSON.parse(localStorage.getItem(FELLOWSHIP_KEY) ?? '{}')
    const n = (v: unknown) => Math.max(0, Math.round(Number(v) || 0))
    return { fellowship_vigor: n(o.vigor), fellowship_steadfast: n(o.steadfast) }
  } catch {
    return { fellowship_vigor: 0, fellowship_steadfast: 0 }
  }
}

export const probeKey = (tag: string, value: number) => `${tag}|${value}`
const sameKey = (a: string, b: string) => a.toLowerCase() === b.toLowerCase()

/** Oath state helpers. The save writes some node keys in another case than the table (`Q` for `q`). */
export function rankOf(s: OathState | null | undefined, node: string): number {
  if (!s) return 0
  for (const [k, v] of Object.entries(s.ranks)) if (sameKey(k, node)) return v
  return 0
}
export function choiceOf(s: OathState | null | undefined, node: string): string | undefined {
  if (!s) return undefined
  for (const [k, v] of Object.entries(s.choices)) if (sameKey(k, node)) return v
  return undefined
}
/** Points spent in a tree: ranks of the nodes that cost points (free nodes come with the oath). */
export function oathSpent(tree: OathTree | undefined, s: OathState | null | undefined): number {
  if (!tree || !s) return 0
  return tree.nodes.filter((n) => !n.free).reduce((sum, n) => sum + Math.min(rankOf(s, n.id), n.ranks), 0)
}
/** Learned like the engine counts it (dps.rs OathView::learned): ranks, a choice, free, or a ranked node on it. */
export function learned(tree: OathTree, s: OathState | null | undefined, id: string): boolean {
  const n = tree.nodes.find((x) => x.id === id)
  if (!n || !s) return false
  const ranked = tree.nodes.filter((x) => rankOf(s, x.id) > 0)
  return (
    n.free ||
    rankOf(s, n.id) > 0 ||
    choiceOf(s, n.id) !== undefined ||
    ranked.some((x) => x.requires && sameKey(x.requires, n.id)) ||
    (n.kind === 'Attack' && ranked.some((x) => x.slot === n.slot && x.kind === 'Stat'))
  )
}

function loadObjective(): Objective2 {
  try {
    const o = localStorage.getItem(OBJECTIVE_KEY)
    if (o === 'dps' || o === 'dps_boss' || o === 'effective_health' || o === 'max_health') return o
  } catch {
    // no storage: the default
  }
  return 'dps_boss'
}

class Planner2 {
  catalog = $state<Catalog2 | null>(null)
  saves = $state<SaveEntry[]>([])
  character = $state<CharacterView2 | null>(null)

  /** Edited items per equipment slot (lines, sockets, monogram). */
  edits = $state<Record<number, ItemEdit>>({})
  weaponEdit = $state<ItemEdit | null>(null)
  /** Replacement weapon (DT_Items row); keeps the lines unless edited. */
  weaponRow = $state<string | null>(null)
  /** Inventory items tried in a slot: shown instead of the equipped item. */
  tried = $state<Record<string, { name: string; icon: string | null; rarity: number; tier: number }>>({})
  /** Main tree rows (null: the save's) and Endless ranks above 1. */
  tree = $state<string[] | null>(null)
  treeRanks = $state<Record<string, number> | null>(null)
  /** Oaths edited per stance. */
  oaths = $state<Record<number, OathState>>({})
  /** Stance the build plays (null: the weapon's). */
  stance = $state<number | null>(null)
  characteristics = $state<Record<string, number> | null>(null)
  cards = $state<Record<string, number> | null>(null)
  elvenNodes = $state<Record<string, number> | null>(null)
  /** Active status effects (null: the save's). */
  statusEffects = $state<Record<string, number> | null>(null)
  effects = $state<Attr[]>([])
  situation = $state<Situation2>({ oath_mastery: 0, heart_stoneskin: 0, distance: 'neither', ...loadFellowship() })

  stats = $state<StatsView2 | null>(null)
  /** The save as it is, same situation: what the changes compare against. */
  baseline = $state<StatsView2 | null>(null)
  selected = $state<Selection>(null)
  error = $state<string | null>(null)
  loading = $state(true)
  view = $state<View>(null)
  progressTab = $state<ProgressTab>('cards')
  /** Stance shown by the oath view. */
  oathStance = $state<number | null>(null)

  objective = $state<Objective2>(loadObjective())
  /** Gain of one typical roll of each rollable stat (by tag). */
  impacts = $state<Record<string, Impact2>>({})
  analyzing = $state(false)
  analyzeError = $state<string | null>(null)
  analyzeStarted = $state(0)
  /** Gains of the open view's choices (tree options, elven ranks, cards, characteristics), by probeKey. */
  viewImpacts = $state<Record<string, Impact2>>({})
  viewAnalyzing = $state(false)

  inventory = $state<Container2[]>([])
  inventoryLoading = $state(false)
  /** Gain of each equipment item if equipped (key = container id + index), and the build it was measured on. */
  itemGains = $state<Record<string, { impact: Impact2; slot: number | null }>>({})
  itemGainsFor = $state('')
  evaluating = $state(false)

  /** Build search: parts switched on, objective (damage only), last result and the build it started from. */
  optParts = $state({ oaths: true, oath_points: true, sigils: true, tree: true, stat_priorities: true })
  optObjective = $state<OptObjective2>('dps_boss')
  /** Oath points the search may place: the full tree (the build to aim for, default), a number, or the save's. */
  optHorizon = $state<'full' | 'custom' | 'save'>('full')
  optBudget = $state<number>(20)
  /** Outer points the search places: the save's earned ones placed again (default), a number, or none moved. */
  optOuter = $state<'earned' | 'custom' | 'keep'>('earned')
  optOuterPoints = $state<number>(50)
  /** Rupture limits: enemy hit multiplier, hits to take, time to kill (calibrated on the best rupture or set). */
  optRupture = $state({ hit_mult: 1, hits: 2, kill: 'best' as 'best' | 'custom', kill_seconds: 10, deepened: false, stoneward: false })
  optimized = $state<Optimize2 | null>(null)
  optimizedFor = $state('')
  optimizing = $state(false)
  optimizeStarted = $state(0)
  optimizeError = $state<string | null>(null)
  /** Label of the search result loaded as a what-if (cleared by any reset). */
  appliedLabel = $state<string | null>(null)

  async init() {
    this.loading = true
    try {
      this.catalog = await api2.catalog(i18n.language.game)
      this.saves = await api2.saves()
      if (this.saves.length) await this.open(this.saves[0].path)
      else this.error = t('v2.noSave')
    } catch (e) {
      this.error = String(e)
    } finally {
      this.loading = false
    }
  }

  private lseq = 0
  /** Switches the planner and game texts; the build being edited is kept (stats do not depend on the language). */
  async setLanguage(code: string) {
    i18n.set(code)
    const n = ++this.lseq
    try {
      const catalog = await api2.catalog(i18n.language.game)
      if (n === this.lseq) this.catalog = catalog
    } catch (e) {
      this.error = String(e)
    }
  }

  async open(path: string) {
    this.error = null
    try {
      this.character = await api2.open(path)
    } catch (e) {
      this.error = t('app.openFailed', { path, error: String(e) })
      return
    }
    debug.log('info', 'open', `${this.character.name} lvl ${this.character.level} — ${path} (v2)`)
    this.resetEdits()
    this.impacts = {}
    this.viewImpacts = {}
    this.inventory = []
    this.itemGains = {}
  }

  async reloadSave() {
    if (!this.character) return
    const path = this.character.save
    try {
      this.saves = await api2.saves()
    } catch (e) {
      debug.log('warn', 'open', `save list failed: ${e}`)
    }
    await this.open(path)
  }

  resetEdits() {
    this.edits = {}
    this.weaponEdit = null
    this.weaponRow = null
    this.tried = {}
    this.tree = null
    this.treeRanks = null
    this.oaths = {}
    this.stance = null
    this.characteristics = null
    this.cards = null
    this.elvenNodes = null
    this.statusEffects = null
    this.effects = []
    this.situation = { oath_mastery: 0, heart_stoneskin: 0, distance: 'neither', ...loadFellowship() }
    this.selected = null
    this.appliedLabel = null
  }

  /** Number of edited parts of the build (items, trees, progression). */
  editedCount(): number {
    const c = this.character
    if (!c) return 0
    const items = [...c.items.map((i) => i.slot!), 'weapon' as const].filter((s) => this.isEdited(s)).length
    const others = [this.tree, this.treeRanks, this.characteristics, this.cards, this.elvenNodes].filter((x) => x !== null).length
    return items + others + Object.keys(this.oaths).length + (this.stance !== null ? 1 : 0)
  }

  setFellowship(k: 'fellowship_vigor' | 'fellowship_steadfast', v: number) {
    this.situation = { ...this.situation, [k]: Math.max(0, Math.round(v || 0)) }
    try {
      localStorage.setItem(FELLOWSHIP_KEY, JSON.stringify({ vigor: this.situation.fellowship_vigor, steadfast: this.situation.fellowship_steadfast }))
    } catch {
      // no storage: the ranks last for this session
    }
  }

  setObjective(o: Objective2) {
    this.objective = o
    try {
      localStorage.setItem(OBJECTIVE_KEY, o)
    } catch {
      // no storage: the choice lasts for this session
    }
  }

  // ---- items ----

  item(sel: Selection): ItemView2 | null {
    const c = this.character
    if (!c || sel === null) return null
    return sel === 'weapon' ? c.weapon : (c.items.find((i) => i.slot === sel) ?? null)
  }

  /** The item's current values: edited, else the save's. */
  itemEdit(sel: Selection): ItemEdit {
    const it = this.item(sel)
    const e = sel === 'weapon' ? this.weaponEdit : sel !== null ? this.edits[sel] : undefined
    return {
      attributes: e?.attributes ?? it?.attributes ?? [],
      sockets: e?.sockets ?? it?.sockets ?? [],
      monogram: e && 'monogram' in e ? (e.monogram ?? null) : (it?.monogram ?? null),
    }
  }

  attrs(sel: Selection): Attr[] {
    return this.itemEdit(sel).attributes
  }

  /** Changes part of an item; the edit always carries the lines (the engine replaces them with it). */
  patchItem(sel: Selection, patch: Partial<ItemEdit>) {
    if (sel === null) return
    const cur = sel === 'weapon' ? this.weaponEdit : this.edits[sel]
    const next: ItemEdit = { ...$state.snapshot(cur ?? { attributes: this.attrs(sel) }), ...patch }
    if (!next.attributes) next.attributes = $state.snapshot(this.attrs(sel))
    if (sel === 'weapon') this.weaponEdit = next
    else this.edits = { ...this.edits, [sel]: next }
  }

  setAttrs(sel: Selection, attributes: Attr[]) {
    this.patchItem(sel, { attributes })
  }

  setValue(sel: Selection, index: number, value: number) {
    if (!Number.isFinite(value)) return
    this.setAttrs(
      sel,
      this.attrs(sel).map((a, i) => (i === index ? { tag: a.tag, value } : a)),
    )
  }

  addAttr(sel: Selection, tag: string, value: number) {
    if (!Number.isFinite(value)) return
    this.setAttrs(sel, [...this.attrs(sel), { tag, value }])
  }

  removeAttr(sel: Selection, index: number) {
    this.setAttrs(
      sel,
      this.attrs(sel).filter((_, i) => i !== index),
    )
  }

  setSocket(sel: Selection, index: number, rune: string | null) {
    const sockets = [...(this.itemEdit(sel).sockets ?? [])]
    sockets[index] = rune
    this.patchItem(sel, { sockets })
  }

  setSocketCount(sel: Selection, n: number) {
    const sockets = [...(this.itemEdit(sel).sockets ?? [])]
    while (sockets.length < n) sockets.push(null)
    this.patchItem(sel, { sockets: sockets.slice(0, n) })
  }

  setMonogram(sel: Selection, tag: string | null) {
    this.patchItem(sel, { monogram: tag })
  }

  resetItem(sel: Selection) {
    if (sel === 'weapon') {
      this.weaponEdit = null
      this.weaponRow = null
    } else if (sel !== null) {
      const { [sel]: _, ...rest } = this.edits
      this.edits = rest
    }
    const { [String(sel)]: _t, ...tried } = this.tried
    this.tried = tried
  }

  isEdited(sel: Selection): boolean {
    if (sel === 'weapon') return this.weaponEdit !== null || this.weaponRow !== null
    return sel !== null && sel in this.edits
  }

  /** Stance the build plays: chosen, else the swapped weapon's, else the save's. */
  activeStance(): number {
    if (this.stance !== null) return this.stance
    const w = this.weaponRow ? this.catalog?.weapons.find((x) => x.row === this.weaponRow) : undefined
    return w?.stance ?? this.character?.stance ?? 0
  }

  // ---- oaths ----

  oathTree(id: string | undefined): OathTree | undefined {
    return id ? this.catalog?.oaths.find((o) => o.id === id) : undefined
  }

  savedOath(stance: number): OathState | null {
    return this.character?.oaths[String(stance)] ?? null
  }

  oathState(stance: number): OathState | null {
    return this.oaths[stance] ?? this.savedOath(stance)
  }

  private putOath(stance: number, s: OathState) {
    this.oaths = { ...this.oaths, [stance]: s }
  }

  /** Swears another oath of a stance (its tree starts empty), or back to the save's. */
  setSubclass(stance: number, id: string) {
    const saved = this.savedOath(stance)
    if (saved?.subclass === id) {
      const { [stance]: _, ...rest } = this.oaths
      this.oaths = rest
    } else this.putOath(stance, { subclass: id, ranks: {}, choices: {} })
  }

  setRank(stance: number, node: string, rank: number) {
    const s = $state.snapshot(this.oathState(stance))
    if (!s) return
    const ranks = Object.fromEntries(Object.entries(s.ranks).filter(([k]) => !sameKey(k, node)))
    if (rank > 0) ranks[node] = rank
    this.putOath(stance, { ...s, ranks })
  }

  setChoice(stance: number, node: string, value: string | null) {
    const s = $state.snapshot(this.oathState(stance))
    if (!s) return
    const choices = Object.fromEntries(Object.entries(s.choices).filter(([k]) => !sameKey(k, node)))
    if (value) choices[node] = value
    this.putOath(stance, { ...s, choices })
  }

  resetOath(stance: number) {
    const { [stance]: _, ...rest } = this.oaths
    this.oaths = rest
  }

  // ---- main tree ----

  treeRows(): string[] {
    return this.tree ?? this.character?.tree ?? []
  }

  treeRank(row: string): number {
    return (this.treeRanks ?? this.character?.tree_ranks ?? {})[row] ?? 1
  }

  setTreeRank(row: string, rank: number) {
    const cur = { ...(this.treeRanks ?? this.character?.tree_ranks ?? {}) }
    if (rank > 1) cur[row] = rank
    else delete cur[row]
    this.treeRanks = cur
  }

  /** Skill points one level of each main tree row costs (`RequiredSkillPoints`, choice options included). */
  treeCosts = $derived(
    new Map(
      (this.catalog?.skill_tree.nodes ?? []).flatMap((n) => [...(n.skill ? [n.skill] : []), ...n.options]).map((s) => [s.row, s.points ?? 1] as const),
    ),
  )

  /** Outer tree rows: they cost outer points, a pool apart from skill points. */
  outerRows = $derived(
    new Set(
      (this.catalog?.skill_tree.nodes ?? [])
        .filter((n) => n.outer)
        .flatMap((n) => [...(n.skill ? [n.skill.row] : []), ...n.options.map((o) => o.row)]),
    ),
  )

  /** Points a set of rows costs at the given ranks (rows unknown to the catalog cost 1, as in the engine). */
  private treeCost(rows: string[], rank: (row: string) => number, outer = false): number {
    return rows.filter((r) => this.outerRows.has(r) === outer).reduce((s, r) => s + (this.treeCosts.get(r) ?? 1) * rank(r), 0)
  }

  /** Skill points the character has for the core tree: what the save's core nodes cost plus what is left. Shown
   *  as is, even when the engine finds the save over budget (`skill_points` < 0): that points at a counting error. */
  treeBudget(): number {
    const c = this.character
    if (!c) return 0
    return this.treeCost(c.tree, (r) => c.tree_ranks[r] ?? 1) + c.skill_points
  }

  treeSpent(): number {
    return this.treeCost(this.treeRows(), (r) => this.treeRank(r))
  }

  /** Outer points the character has earned (one a level past the last skill point level). */
  outerBudget(): number {
    const c = this.character
    return c ? (c.outer_spent ?? 0) + (c.outer_points ?? 0) : 0
  }

  outerSpent(): number {
    return this.treeCost(this.treeRows(), (r) => this.treeRank(r), true)
  }

  // ---- progression ----

  charPoints(tag: string): number {
    return (this.characteristics ?? this.character?.characteristics ?? {})[tag] ?? 0
  }

  setCharPoints(tag: string, n: number) {
    if (!Number.isFinite(n)) return
    this.characteristics = { ...(this.characteristics ?? this.character?.characteristics ?? {}), [tag]: Math.max(0, Math.round(n)) }
  }

  cardCount(id: string): number {
    return (this.cards ?? this.character?.cards ?? {})[id] ?? 0
  }

  setCardCount(id: string, n: number, max: number) {
    if (!Number.isFinite(n)) return
    const v = Math.max(0, Math.min(Math.round(n), max > 0 ? max : Infinity))
    const cur = { ...(this.cards ?? this.character?.cards ?? {}) }
    if (v > 0) cur[id] = v
    else delete cur[id]
    this.cards = cur
  }

  elvenRank(row: string): number {
    return (this.elvenNodes ?? this.character?.elven_nodes ?? {})[row] ?? 0
  }

  setElvenRank(row: string, n: number, max: number) {
    if (!Number.isFinite(n)) return
    const v = Math.max(0, Math.min(Math.round(n), max > 0 ? max : Infinity))
    const cur = { ...(this.elvenNodes ?? this.character?.elven_nodes ?? {}) }
    if (v > 0) cur[row] = v
    else delete cur[row]
    this.elvenNodes = cur
  }

  activeStatus(): Record<string, number> {
    return this.statusEffects ?? this.character?.status_effects ?? {}
  }

  setStatus(row: string, stacks: number, max: number) {
    if (!Number.isFinite(stacks)) return
    const n = Math.max(0, Math.min(Math.round(stacks), Math.max(1, max)))
    const { [row]: _, ...rest } = this.activeStatus()
    this.statusEffects = n > 0 ? { ...rest, [row]: n } : rest
  }

  // ---- computation ----

  /** The build sent to the engine; without edits, the save with the same situation (what deltas compare to). */
  buildInput(withEdits: boolean): BuildInput2 {
    const snap = <T>(v: T): T => $state.snapshot(v) as T
    const situation = { situation: snap(this.situation), status_effects: this.statusEffects ? snap(this.statusEffects) : null, effects: snap(this.effects) }
    if (!withEdits)
      return { items: {}, weapon: null, weapon_row: null, tree: null, tree_ranks: null, oaths: {}, stance: null, characteristics: null, cards: null, elven_nodes: null, ...situation }
    return {
      items: snap(this.edits),
      weapon: this.weaponEdit ? snap(this.weaponEdit) : null,
      weapon_row: this.weaponRow,
      tree: this.tree ? snap(this.tree) : null,
      tree_ranks: this.treeRanks ? snap(this.treeRanks) : null,
      oaths: snap(this.oaths),
      stance: this.stance,
      characteristics: this.characteristics ? snap(this.characteristics) : null,
      cards: this.cards ? snap(this.cards) : null,
      elven_nodes: this.elvenNodes ? snap(this.elvenNodes) : null,
      ...situation,
    }
  }

  buildKey(): string {
    return JSON.stringify(this.buildInput(true))
  }

  private seq = 0
  async recompute() {
    const c = this.character
    if (!c) return
    const n = ++this.seq
    try {
      const [stats, baseline] = await Promise.all([api2.compute(c.save, this.buildInput(true)), api2.compute(c.save, this.buildInput(false))])
      if (n !== this.seq) return
      this.stats = stats
      this.baseline = baseline
      this.error = null
    } catch (e) {
      if (n === this.seq) this.error = String(e)
    }
  }

  /** Item level of the typical rolls the gains measure: the highest tier the character wears. */
  rollLevel(): number {
    const tiers = [...(this.character?.items ?? []), this.character?.weapon].map((i) => i?.tier ?? 0)
    return Math.max(1, ...tiers)
  }

  /** Typical roll of a stat at `level` (DT_Base_Item_Attributes value + per level); the best row of the tag. */
  roll(tag: string, level = this.rollLevel()): number | undefined {
    let best: number | undefined
    for (const a of this.catalog?.affixes ?? []) if (a.tag === tag) best = Math.max(best ?? -Infinity, a.value + a.per_level * level)
    return best
  }

  /** Stats an item roll can give. */
  rollableTags = $derived(new Set((this.catalog?.affixes ?? []).filter((a) => a.rollable && !a.tag.startsWith(MOD_PREFIX)).map((a) => a.tag)))

  /** One probe per rollable stat (typical roll) and per stat of the panel (a small step). */
  probes(): [string, number][] {
    const c = this.catalog
    if (!c) return []
    const out = new Map<string, number>()
    for (const tag of this.rollableTags) {
      const v = this.roll(tag)
      if (v && v > 0) out.set(tag, v)
    }
    for (const tag of c.panel.flatMap((s) => s.tags)) {
      if (out.has(tag)) continue
      const f = c.attributes[tag]?.format
      out.set(tag, f === 'percent' || f === 'multiplier' ? 0.05 : 10)
    }
    return [...out.entries()]
  }

  private aseq = 0
  async analyze() {
    const ch = this.character
    if (!ch) return
    const n = ++this.aseq
    this.analyzing = true
    this.analyzeStarted = Date.now()
    try {
      const probes = this.probes()
      const t0 = performance.now()
      const res = await api2.analyze(ch.save, this.buildInput(true), probes)
      if (n !== this.aseq) return
      debug.log('info', 'analyze', `${probes.length} stats analysed in ${(performance.now() - t0).toFixed(0)} ms (v2)`)
      this.impacts = Object.fromEntries(res.map((r, k) => [probes[k][0], r]))
      this.analyzeError = null
    } catch (e) {
      if (n !== this.aseq) return
      this.analyzeError = String(e)
      debug.log('error', 'analyze', `stat analysis failed: ${e}`)
    } finally {
      if (n === this.aseq) this.analyzing = false
    }
  }

  /** Probes of the open view: a tree option's bonus, one more elven rank, card copy or characteristic point. */
  viewProbes(): [string, number][] {
    const c = this.catalog
    if (!c) return []
    const out = new Map<string, [string, number]>()
    const add = (bonuses: [string, number][], scale = 1) => {
      for (const [tag, v] of bonuses) if (v) out.set(probeKey(tag, v * scale), [tag, v * scale])
    }
    if (this.view === 'tree') for (const n of c.skill_tree.nodes) for (const o of [...(n.skill ? [n.skill] : []), ...n.options]) add(o.bonuses)
    if (this.view === 'progress') {
      if (this.progressTab === 'elven') for (const b of c.elven_tree) for (const n of b.nodes) add(n.bonuses)
      if (this.progressTab === 'cards') for (const k of c.cards) add([...k.bonuses, ...k.complete])
      if (this.progressTab === 'characteristics') for (const tag of CHARACTERISTICS) out.set(probeKey(tag, 1), [tag, 1])
    }
    return [...out.values()]
  }

  private vseq = 0
  async analyzeView() {
    const ch = this.character
    if (!ch || !this.view) return
    const probes = this.viewProbes()
    if (!probes.length) return
    const n = ++this.vseq
    this.viewAnalyzing = true
    try {
      const res = await api2.analyze(ch.save, this.buildInput(true), probes)
      if (n !== this.vseq) return
      this.viewImpacts = Object.fromEntries(res.map((r, k) => [probeKey(...probes[k]), r]))
    } catch (e) {
      if (n === this.vseq) debug.log('error', 'analyze', `view analysis failed: ${e}`)
    } finally {
      if (n === this.vseq) this.viewAnalyzing = false
    }
  }

  /** Gain of an impact on the objective; NaN when the engine sees no effect at all (combat-only effect). */
  gainOf(i: Impact2 | undefined): number | undefined {
    if (!i) return undefined
    const all = [i.dps, i.dps_boss, i.max_health, i.armor, i.damage_reduction, i.effective_health]
    if (i.changed === 0 && all.every((x) => Math.abs(x) < 1e-9)) return NaN
    return i[this.objective]
  }

  impact(tag: string): number | undefined {
    return this.gainOf(this.impacts[tag])
  }

  /** Gain of a bonus list (tree option, elven rank, card), from the view's probes. */
  bonusGain(bonuses: [string, number][], scale = 1): number | undefined {
    let sum = 0
    let known = false
    for (const [tag, v] of bonuses) {
      if (!v) continue
      const g = this.gainOf(this.viewImpacts[probeKey(tag, v * scale)])
      if (g === undefined) return undefined
      if (Number.isNaN(g)) continue
      sum += g
      known = true
    }
    return known || !bonuses.length ? sum : NaN
  }

  objectiveLabel(): string {
    return t(`v2.objective.${this.objective}`)
  }

  // ---- inventory ----

  async loadInventory() {
    if (!this.character) return
    this.inventoryLoading = true
    try {
      this.inventory = await api2.inventory(this.character.save)
      this.itemGains = {}
      this.itemGainsFor = ''
    } catch (e) {
      this.error = String(e)
    } finally {
      this.inventoryLoading = false
    }
  }

  /** Reads the saves again and takes them only when the game wrote one since (the view polls). */
  async refreshInventory() {
    if (!this.character || this.inventoryLoading) return
    try {
      const fresh = await api2.inventory(this.character.save)
      const stamp = (cs: Container2[]) => cs.map((c) => `${c.id}:${c.saved}`).join(',')
      if (stamp(fresh) === stamp(this.inventory)) return
      this.inventory = fresh
      this.itemGains = {}
      debug.log('info', 'inventory', 'the game saved: inventory read again')
    } catch (e) {
      debug.log('warn', 'inventory', `refresh failed: ${e}`)
    }
  }

  /** Measures every equipment item of the containers in its slot (rings: the better ring slot). */
  async evaluateInventory() {
    if (!this.character || this.evaluating) return
    this.evaluating = true
    try {
      const cands: { key: string; c: Candidate2 }[] = []
      for (const tab of this.inventory) {
        for (const it of tab.items) {
          const key = `${tab.id}#${it.index}`
          const base = { row: it.row, attributes: $state.snapshot(it.attributes), rarity: it.rarity, tier: it.tier, monogram: it.monogram }
          if (it.weapon) cands.push({ key, c: { ...base, slot: null } })
          else for (const slot of it.slots) if (this.character.items.some((i) => i.slot === slot) || slot < 16) cands.push({ key, c: { ...base, slot } })
        }
      }
      const build = this.buildInput(true)
      const res = cands.length ? await api2.evaluateItems(this.character.save, build, cands.map((x) => x.c)) : []
      const gains: Record<string, { impact: Impact2; slot: number | null }> = {}
      cands.forEach(({ key, c }, i) => {
        const prev = gains[key]
        const g = (x: Impact2) => (Number.isFinite(this.gainOf(x)) ? this.gainOf(x)! : -Infinity)
        if (!prev || g(res[i]) > g(prev.impact)) gains[key] = { impact: res[i], slot: c.slot }
      })
      this.itemGains = gains
      this.itemGainsFor = JSON.stringify(build)
    } catch (e) {
      this.error = String(e)
    } finally {
      this.evaluating = false
    }
  }

  /** Puts a container item in the build: its lines, sockets and monogram in its slot (a weapon also swaps the row). */
  tryItem(it: InvItem2, slot: number | null) {
    const edit: ItemEdit = { attributes: $state.snapshot(it.attributes), sockets: $state.snapshot(it.sockets), monogram: it.monogram }
    const look = { name: it.name, icon: it.icon, rarity: it.rarity, tier: it.tier }
    if (slot === null) {
      this.weaponRow = it.row
      this.weaponEdit = edit
      this.tried = { ...this.tried, weapon: look }
    } else {
      this.edits = { ...this.edits, [slot]: edit }
      this.tried = { ...this.tried, [slot]: look }
    }
    this.selected = slot === null ? 'weapon' : slot
    this.view = null
  }

  // ---- build search ----

  /** Searches the best stance, oath, points, sigils and tree choices from the current build (gear fixed). */
  async optimize() {
    const c = this.character
    if (!c || this.optimizing) return
    this.optimizing = true
    this.optimizeStarted = Date.now()
    this.optimizeError = null
    const build = this.buildInput(true)
    try {
      // The search stops placing points when no node can take more, so a large budget fills the whole tree.
      const budget =
        this.optHorizon === 'full' ? 999 : this.optHorizon === 'custom' && Number.isFinite(this.optBudget) && this.optBudget > 0 ? Math.round(this.optBudget) : null
      const outer =
        this.optOuter === 'earned'
          ? this.outerBudget()
          : this.optOuter === 'custom' && Number.isFinite(this.optOuterPoints) && this.optOuterPoints >= 0
            ? Math.round(this.optOuterPoints)
            : null
      const r = this.optRupture
      const num = (v: number, d: number, min: number) => (Number.isFinite(v) && v >= min ? v : d)
      const rupture = {
        hit_mult: num(r.hit_mult, 1, 0),
        hits: num(r.hits, 2, 0.1),
        kill_seconds: r.kill === 'custom' ? num(r.kill_seconds, 10, 0.01) : null,
        deepened: r.deepened,
        stoneward: r.stoneward,
      }
      const opts = {
        ...$state.snapshot(this.optParts),
        objective: this.optObjective,
        oath_budget: budget,
        outer_points: outer,
        rupture,
        lang: i18n.language.game,
      }
      this.optimized = await api2.optimize(c.save, build, opts)
      this.optimizedFor = JSON.stringify(build)
    } catch (e) {
      this.optimizeError = String(e)
      debug.log('error', 'optimize', `build search failed: ${e}`)
    } finally {
      this.optimizing = false
    }
  }

  /** Loads a search result as a what-if, like manual edits: every panel follows, Reset goes back to the save.
   *  The search spells out the whole main tree and the stance: parts equal to the save's stay unedited. */
  applyBuild(r: OptResult2) {
    const c = this.character
    if (!c) return
    const b = r.build
    const same = <T>(x: T, y: T) => JSON.stringify(x) === JSON.stringify(y)
    const savedRanks = Object.fromEntries(Object.entries(c.tree_ranks).filter(([, v]) => v !== 1))
    const ranks = b.tree_ranks ? Object.fromEntries(Object.entries(b.tree_ranks).filter(([, v]) => v !== 1)) : null
    this.edits = b.items ?? {}
    this.weaponEdit = b.weapon ?? null
    this.weaponRow = b.weapon_row ?? null
    this.tree = b.tree && !same([...b.tree].sort(), [...c.tree].sort()) ? b.tree : null
    this.treeRanks = ranks && !same(Object.entries(ranks).sort(), Object.entries(savedRanks).sort()) ? ranks : null
    this.oaths = Object.fromEntries(Object.entries(b.oaths ?? {}).filter(([k, v]) => !same(v, c.oaths[k]))) as Record<number, OathState>
    this.stance = b.stance !== null && b.stance !== undefined && b.stance !== c.stance ? b.stance : null
    if (b.characteristics) this.characteristics = b.characteristics
    if (b.cards) this.cards = b.cards
    if (b.elven_nodes) this.elvenNodes = b.elven_nodes
    this.appliedLabel = r.label
    this.oathStance = null
    this.view = null
  }
}

export const planner2 = new Planner2()

// Dev server: this module holds app-wide state, so an edit reloads the page instead of swapping the module (a
// swapped copy would leave the views on two different states).
if (import.meta.hot) import.meta.hot.accept(() => location.reload())
