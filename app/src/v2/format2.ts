// Number formatting of the v2 catalog's attribute formats (AttrInfo2.format), like lib/format.ts for v1.
import { linearToCss } from '../lib/format'
import type { AttrInfo2 } from './types2'

const nf = new Map<number, Intl.NumberFormat>()
function fmt(n: number, maxFrac: number): string {
  let f = nf.get(maxFrac)
  if (!f) {
    f = new Intl.NumberFormat('en-US', { maximumFractionDigits: maxFrac, minimumFractionDigits: 0 })
    nf.set(maxFrac, f)
  }
  return f.format(n)
}

/** Percent-like formats: stored as 0.35, shown as 35 %. Multipliers on items are bonuses of the same kind. */
export const isPercent = (info: AttrInfo2 | undefined) => info?.format === 'percent' || info?.format === 'multiplier'

export function formatValue2(v: number, info: AttrInfo2 | undefined, alwaysSign = true): string {
  if (info?.format === 'none') return ''
  const pct = isPercent(info)
  const shown = pct ? v * 100 : v
  const digits = Math.max(0, Math.min(4, info?.digits ?? 2))
  const text = info?.format === 'integer' ? fmt(Math.round(shown), 0) : fmt(shown, pct ? Math.max(1, digits) : digits)
  return (alwaysSign && shown > 0 ? '+' : '') + text + (pct ? '%' : '')
}

export function formatDelta2(d: number, info: AttrInfo2 | undefined): string {
  if (Math.abs(d) < 1e-9) return ''
  return (d > 0 ? '+' : '−') + formatValue2(Math.abs(d), info, false)
}

export const toDisplay2 = (v: number, info: AttrInfo2 | undefined) => (isPercent(info) ? v * 100 : v)
export const fromDisplay2 = (v: number, info: AttrInfo2 | undefined) => (isPercent(info) ? v / 100 : v)

/** Rarity frame colours (UI_ItemSlot linear colours, as in v1). The new build has no rarity background
 *  textures: the slot is tinted with the frame colour instead. */
export const RARITY2 = [
  linearToCss(0.098958, 0.098958, 0.098958),
  linearToCss(0.0, 0.195801, 1.0),
  linearToCss(0.981097, 1.0, 0.5625),
  linearToCss(0.659387, 0.059963, 0.885417),
  linearToCss(1.0, 0.114967, 0.015308),
]
export const rarityColor = (r: number) => RARITY2[r] ?? RARITY2[0]

/** Element colours of sigils and runes. */
export const ELEMENT: Record<string, string> = { Fire: '#ff8a4c', Lightning: '#8fc8ff', Arcane: '#c58cff', Normal: '#c9a24a' }

export const pctText = (g: number | undefined, digits = 2) => (g === undefined || !Number.isFinite(g) ? '' : `${g > 0 ? '+' : ''}${(g * 100).toFixed(digits)}%`)
