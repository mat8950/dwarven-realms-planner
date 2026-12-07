// Headless check of the oath-generation screens: node tests/shots-v2.mjs <outDir>
// Needs the bridge on FORMAT 4 data (`DR_PLANNER_ROOT=<v2 root> cargo run --release --bin serve`) and
// `DR_PLANNER_ROOT=<v2 root> npx vite` (the game textures and fonts of that root, under <root>/data/assets).
import { chromium } from 'playwright-core'
import { homedir } from 'node:os'

const out = process.argv[2] ?? '.'
const exe = `${homedir()}/.cache/ms-playwright/chromium_headless_shell-1248/chrome-headless-shell-linux64/chrome-headless-shell`
const browser = await chromium.launch({ executablePath: exe, args: ['--no-sandbox'] })
const page = await browser.newPage({ viewport: { width: 1600, height: 960 } })
page.on('console', (m) => m.type() === 'error' && console.log('console:', m.text()))
page.on('pageerror', (e) => console.log('pageerror:', e.message))
const shot = async (name) => {
  await page.waitForTimeout(700)
  await page.screenshot({ path: `${out}/${name}.png` })
  console.log('shot', name)
}

// No ?gen=2: the bridge's /api/generation route picks the oath screens.
await page.goto('http://localhost:5173/')
await page.waitForSelector('.row', { timeout: 60000 })
await page.waitForTimeout(2500)
await shot('v2-main')
console.log('dps', await page.locator('.cr').textContent())

// Best build: the search runs when the panel opens; the top result is then loaded as a what-if and reset.
await page.locator('.bar .btn', { hasText: /Meilleur build|Best build/ }).first().click()
await page.waitForSelector('.card:not(.current)', { timeout: 120000 })
await shot('v2-optimizer')
console.log('optimizer', await page.locator('.top .hint').first().textContent(), '| #1', await page.locator('.card:not(.current) .clabel').first().textContent(), await page.locator('.card:not(.current) .gain').first().textContent())
await page.locator('.results').evaluate((el) => (el.scrollTop = 420))
await shot('v2-optimizer-method')
await page.locator('.card:not(.current) footer .btn').first().click()
await page.waitForTimeout(1500)
await shot('v2-optimizer-applied')
console.log('dps applied', await page.locator('.cr').textContent(), await page.locator('.cr-delta').textContent().catch(() => ''))
await page.locator('.bar .btn', { hasText: /^\s*(Reset|Réinitialiser)/ }).first().click()
await page.waitForTimeout(1200)

// Item editor: the weapon (lines, runes, monogram), then bump its first line.
await page.locator('.weapon .slot').first().click()
await page.waitForSelector('.affix')
await shot('v2-weapon')
const input = page.locator('.affix input').first()
const v = parseFloat(await input.inputValue())
await input.fill(String(v * 1.5))
await input.press('Enter')
await page.waitForTimeout(1200)
await shot('v2-weapon-edited')
console.log('dps after edit', await page.locator('.cr').textContent(), await page.locator('.cr-delta').textContent().catch(() => ''))

// Chest (sockets and oathwords).
await page.locator('.doll .col').first().locator('.slot').nth(1).click()
await shot('v2-chest')

// DPS tab with the assumptions open.
await page.getByRole('button', { name: /^DPS$/ }).first().click()
await page.locator('.dps .wide').click()
await shot('v2-dps')

// Oath view.
await page.locator('.bar .btn', { hasText: /Serment|Oath/ }).first().click()
await page.waitForSelector('.node')
await shot('v2-oath')
await page.keyboard.press('Escape')

// Main tree.
await page.locator('.bar .btn', { hasText: /Arbre|Tree/ }).first().click()
await shot('v2-tree')
await page.keyboard.press('Escape')

// Progression: cards, elven tree, characteristics.
await page.locator('.bar .btn', { hasText: /Progression/ }).first().click()
await page.waitForTimeout(1500)
await shot('v2-cards')
await page.locator('.panel .tabs .tab').nth(1).click()
await page.waitForTimeout(1500)
await shot('v2-elven')
await page.locator('.panel .tabs .tab').nth(2).click()
await page.waitForTimeout(1500)
await shot('v2-characteristics')
if ((await page.locator('.panel .tabs .tab').count()) > 3) {
  await page.locator('.panel .tabs .tab').nth(3).click()
  await shot('v2-sigil-trees')
}
await page.keyboard.press('Escape')

// Situation popup.
await page.locator('.bar .btn', { hasText: /Situation/ }).first().click()
await shot('v2-situation')
// Distance bonuses: hits landing near, then back to neither.
await page.locator('.seg3 .btn').nth(1).click()
await page.waitForTimeout(1500)
await shot('v2-situation-near')
console.log('dps near', await page.locator('.cr').textContent(), await page.locator('.cr-delta').textContent().catch(() => ''))
await page.locator('.seg3 .btn').nth(0).click()
await page.locator('.bar .btn', { hasText: /Situation/ }).first().click()

// Inventory with the gains.
await page.locator('.bar .btn', { hasText: /Inventaire|Inventory/ }).first().click()
await page.waitForSelector('.grid .slot')
await page.locator('.side .btn').first().click()
await page.waitForTimeout(3000)
await page.locator('.grid .slot:not(.empty)').first().click()
await shot('v2-inventory')
// Every container in turn, the first item with a gain badge selected (the bag may hold only consumables).
const tabs = page.locator('.tabs .tab:has(small)')
for (let i = 1; i < (await tabs.count()); i++) {
  await tabs.nth(i).click()
  await page.waitForTimeout(400)
  const gain = page.locator('.grid .slot:has(.gain)')
  if (await gain.count()) {
    await gain.first().click()
    await shot('v2-inventory-gain')
    break
  }
}
await browser.close()
