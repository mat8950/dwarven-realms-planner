// Visual rules taken from the game's widgets (names are in lib/locales).
import { convertFileSrc } from '@tauri-apps/api/core'
import { inTauri } from './api'
import { linearToCss } from './format'

/** UI_ItemSlot: rarity -> background texture and frame tint (linear colours from the blueprint). */
export const RARITY = [
  { bg: 'EasySurvivalRPG/Textures/UI/T_UI_Button_Frame_002.webp', frame: linearToCss(0.098958, 0.098958, 0.098958) },
  { bg: 'EasySurvivalRPG/Textures/UI/magic-bg.webp', frame: linearToCss(0.0, 0.195801, 1.0) },
  { bg: 'EasySurvivalRPG/Textures/UI/unique-bg.webp', frame: linearToCss(0.981097, 1.0, 0.5625) },
  { bg: 'EasySurvivalRPG/Textures/UI/epic-bg.webp', frame: linearToCss(0.659387, 0.059963, 0.885417) },
  { bg: 'EasySurvivalRPG/Textures/UI/flawless-bg.webp', frame: linearToCss(1.0, 0.114967, 0.015308) },
]
export const PET = { bg: 'EasySurvivalRPG/Textures/UI/pet-bg.webp', frame: linearToCss(0.0, 0.744792, 0.085906) }

/** Paperdoll layout of the in-game character screen (E_EquipmentSlot values). */
export const LEFT_SLOTS = [0, 1, 3, 15, 2, 4]
export const RIGHT_SLOTS = [8, 14, 9, 6, 7, 5]
export const TOP_SLOT = 10
export const WEAPON_CHILDREN = [11, 12, 13]
export const PET_SLOT = 14
/** Goblet, horn, trinket and belt: the offhand slots. */
export const OFFHAND_SLOTS = [11, 12, 13, 15]
/** The gambler's forge takes neither pets nor offhands: their hearts stay what the save says. */
export const noForge = (slot: number | string | null): boolean => slot === PET_SLOT || (typeof slot === 'number' && OFFHAND_SLOTS.includes(slot))

export const MOD_PREFIX = 'EasyRPG.Items.Modifiers.'
const ABILITY_MOD = /^EasyRPG\.Attributes\.Abilities\.[^.]+\.Modifier\./
/** Equipment mods / monograms, and offhand ability modifiers (AdditionalBeam...). */
export const isMod = (tag: string) => tag.startsWith(MOD_PREFIX) || ABILITY_MOD.test(tag)
export const abilityOfMod = (tag: string) => (ABILITY_MOD.test(tag) ? tag.split('.Modifier.')[0] : null)

/** URL of an extracted texture or font (`p` relative to data/assets). A built app serves them from the data
 *  extracted on this computer (`drassets` protocol). Under the Vite dev server (`tauri dev`, browser) the page is
 *  http, from which WebKitGTK does not load custom schemes: Vite serves them (vite.config.ts). */
const viaProtocol = inTauri && !import.meta.env.DEV
export const asset = (p: string | null | undefined) => (p ? (viaProtocol ? convertFileSrc(p, 'drassets') : '/' + p) : '')

/** The game's fonts (extracted with the textures), declared at run time since their URL depends on `asset`.
 *  Each family lists its files in order: the oath generation (FORMAT 4) dropped MasonSanAltBol and
 *  AlegreyaSans-Bold, so the labels fall back to Alegreya SC and the UI text to Lato. */
const FONTS: [family: string, files: string[], weight: string][] = [
  ['Cormorant Unicase', ['CormorantUnicase-Bold'], '700'],
  ['Mason', ['MasonSanAltBol', 'AlegreyaSC_Bold'], '700'],
  ['Petrona', ['Petrona-VariableFont_wght'], '100 900'],
  ['Alegreya Sans', ['AlegreyaSans-Bold', 'Lato_Bold'], '700'],
]

/** (Re)declares the game fonts: again after an extraction, so that fonts missing before load. */
export function loadFonts() {
  let el = document.getElementById('game-fonts')
  if (!el) {
    el = document.createElement('style')
    el.id = 'game-fonts'
    document.head.appendChild(el)
  }
  // A missing file of a `src` list makes the browser try the next one.
  el.textContent = FONTS.map(([family, files, weight]) => `@font-face { font-family: '${family}'; src: ${files.map((f) => `url('${asset(`fonts/${f}.ttf`)}') format('truetype')`).join(', ')}; font-weight: ${weight}; }`).join('\n')
}
