// Commands of the v2 engine: Tauri `v2_<name>`, or `/api/v2/<name>` of the HTTP bridge (crates/dr-cli serve).
import { call, inTauri } from '../lib/api'
import type { BuildInput2, Candidate2, Catalog2, CharacterView2, Container2, Impact2, Optimize2, OptimizeOpts, Probe2, SaveEntry, StatsView2 } from './types2'

const v2 = <T>(cmd: string, args: Record<string, unknown> = {}) => call<T>(inTauri ? `v2_${cmd}` : `v2/${cmd}`, args)

export const api2 = {
  /** Catalog in a game language (locres folder name); the backend's planner switches to it. */
  catalog: (lang: string) => v2<Catalog2>('catalog', { lang }),
  saves: () => v2<SaveEntry[]>('saves'),
  open: (path: string) => v2<CharacterView2>('open_save', { path }),
  compute: (save: string, build: BuildInput2) => v2<StatsView2>('compute', { save, build }),
  analyze: (save: string, build: BuildInput2, probes: Probe2[]) => v2<Impact2[]>('analyze', { save, build, probes }),
  /** Bag, shared stash tabs and fort containers of a save (used slots only). */
  inventory: (save: string) => v2<Container2[]>('inventory', { save }),
  /** What each item would change if it replaced the one in its slot. */
  evaluateItems: (save: string, build: BuildInput2, items: Candidate2[]) => v2<Impact2[]>('evaluate_items', { save, build, items }),
  /** Build search from the current build: stance, oath, points, sigils, tree choices (gear fixed). */
  optimize: (save: string, build: BuildInput2, opts: OptimizeOpts) => v2<Optimize2>('optimize', { save, build, opts }),
}
