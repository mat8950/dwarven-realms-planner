<script lang="ts">
  // Bag, shared stash tabs and fort containers of the open character (Container2), with the gain of each
  // equipment item measured in its slot by the v2 engine.
  import { onDestroy } from 'svelte'
  import { asset } from '../../lib/game'
  import { fmtDate, rarityName, slotName, t } from '../../lib/i18n.svelte'
  import ImpactBadge from '../../components/ImpactBadge.svelte'
  import { formatValue2, rarityColor } from '../format2'
  import { planner2 } from '../store2.svelte'
  import type { Attr, Container2, InvItem2 } from '../types2'

  let tab = $state<string | null>(null)
  let picked = $state<string | null>(null)
  let sortByGain = $state(false)
  let onlyGear = $state(false)
  // Runeforge Move: '' = the tab's grid; 'donor' = items a line can be taken from, best first, all containers;
  // 'target' = legendaries a line can go onto.
  let moveMode = $state<'' | 'donor' | 'target'>('')
  let moveStat = $state('')

  // Search filter: equipment types (weapon family or armour slot, any of them) and stats (all of them, or any).
  // When one is set the grid lists the matches of every container. Kept between sessions.
  const FILTER_KEY = 'dr-planner.inventory2Filter'
  const saved = (() => {
    try {
      return JSON.parse(localStorage.getItem(FILTER_KEY) ?? '{}') as { types?: string[]; stats?: string[]; any?: boolean }
    } catch {
      return {}
    }
  })()
  let wantTypes = $state<string[]>(saved.types ?? [])
  let wantStats = $state<string[]>(saved.stats ?? [])
  let anyStat = $state(saved.any ?? false)
  $effect(() => localStorage.setItem(FILTER_KEY, JSON.stringify({ types: wantTypes, stats: wantStats, any: anyStat })))
  const toggle = (list: string[], v: string) => (list.includes(v) ? list.filter((x) => x !== v) : [...list, v])

  void planner2.loadInventory()
  const poll = setInterval(() => void planner2.refreshInventory(), 5000)
  let now = $state(Date.now() / 1000)
  const clock = setInterval(() => (now = Date.now() / 1000), 1000)
  onDestroy(() => (clearInterval(poll), clearInterval(clock)))
  const age = (saved: number) => {
    const s = Math.max(0, Math.round(now - saved))
    return s < 60 ? t('inv.ageSeconds', { n: s }) : s < 3600 ? t('inv.ageMinutes', { n: Math.floor(s / 60) }) : fmtDate(saved)
  }

  const tabs = $derived(planner2.inventory.filter((c) => c.kind !== 'fort' || c.items.length))
  const current = $derived(tabs.find((c) => c.id === tab) ?? tabs[0])
  const info = (tag: string) => planner2.catalog?.attributes[tag]
  const owner = $derived(new Map(planner2.inventory.flatMap((c) => c.items.map((it) => [it, c.id] as const))))
  const key = (it: InvItem2) => `${owner.get(it) ?? current?.id}#${it.index}`
  const gainOf = (it: InvItem2) => planner2.gainOf(planner2.itemGains[key(it)]?.impact)
  const isGear = (it: InvItem2) => it.weapon || it.slots.length > 0
  const evaluated = $derived(Object.keys(planner2.itemGains).length > 0)
  const stale = $derived(planner2.itemGainsFor !== '' && planner2.itemGainsFor !== planner2.buildKey())

  // Quality of a movable line: its value over the median of the same stat at the same roll (value / typical roll
  // of the tag at the item's tier) among every donor. Lucky lines come out near ×2: they are the exceptional ones.
  const EXCEPTIONAL = 1.5
  const ratio = (it: InvItem2, a: Attr) => {
    const r = planner2.roll(a.tag, Math.max(1, it.tier))
    return r && r > 0 ? a.value / r : a.value
  }
  const medians = $derived.by(() => {
    const by = new Map<string, number[]>()
    for (const c of planner2.inventory) for (const it of c.items) for (const a of it.movable ?? []) if (!it.lucky.includes(a.tag)) by.set(a.tag, [...(by.get(a.tag) ?? []), ratio(it, a)])
    const out = new Map<string, number>()
    for (const [tag, v] of by) out.set(tag, v.sort((x, y) => x - y)[Math.floor(v.length / 2)])
    return out
  })
  const quality = (it: InvItem2, a: Attr) => {
    const m = medians.get(a.tag)
    return m && m > 0 ? ratio(it, a) / m : it.lucky.includes(a.tag) ? 2 : 1
  }
  const exceptional = (it: InvItem2, a: Attr) => it.lucky.includes(a.tag) || quality(it, a) >= EXCEPTIONAL
  const lines = (it: InvItem2) => (it.movable ?? []).filter((a) => !moveStat || a.tag === moveStat)
  /** Move score of a donor: the sum of the qualities of its movable lines (1 per normal line, ~2 per lucky one). */
  const moveScore = (it: InvItem2) => lines(it).reduce((s, a) => s + quality(it, a), 0)
  const moveTier = (it: InvItem2) => {
    const l = lines(it)
    return !l.length ? 'none' : l.some((a) => exceptional(it, a)) ? 'top' : l.length >= 2 ? 'many' : 'one'
  }
  /** Gain of a line on the objective, from the stat analysis (its typical roll), scaled to the line's value. */
  const lineGain = (a: Attr) => {
    const g = planner2.impact(a.tag)
    const r = planner2.roll(a.tag)
    return g === undefined || Number.isNaN(g) || !r ? undefined : (g * a.value) / r
  }
  const moveStats = $derived(planner2.catalog?.movable_lines ?? [])
  const all = $derived(planner2.inventory.flatMap((c) => c.items))
  const donors = $derived(all.filter((it) => it.donor && lines(it).length).sort((a, b) => moveScore(b) - moveScore(a)))
  const targets = $derived(all.filter((it) => it.move_target))
  const wornTargets = $derived((planner2.character?.items ?? []).filter((i) => i.rarity === 3 && i.slot !== null && i.slot !== 10 && i.slot !== 14))
  const top = $derived(donors[0])

  /** Type ids of an item: `w<stance>` for a weapon, `s<slot>` per armour slot (both rings are `s6`). */
  const typesOf = (it: InvItem2) => (it.weapon ? [`w${it.stance ?? -1}`] : it.slots.map((x) => `s${x === 7 ? 6 : x}`))
  const typeLabel = (id: string) => {
    const n = Number(id.slice(1))
    if (id[0] === 'w') return planner2.catalog?.stances.find((x) => x.stance === n)?.name ?? t('slot.weapon')
    return slotName(planner2.catalog?.slots.find((x) => x.slot === n)?.key ?? String(n))
  }
  const typeChoices = $derived([...new Set(all.flatMap(typesOf))].sort((a, b) => (a[0] === b[0] ? Number(a.slice(1)) - Number(b.slice(1)) : a[0] === 'w' ? -1 : 1)))
  const statName = (tag: string) => info(tag)?.name || tag.split('.').pop() || tag
  const ofTypes = (it: InvItem2) => !wantTypes.length || typesOf(it).some((x) => wantTypes.includes(x))
  /** Stats on the items of the checked types (all items when no type is checked), with how many items carry each. */
  const statCounts = $derived.by(() => {
    const n = new Map<string, number>()
    for (const it of all) if (ofTypes(it)) for (const tag of new Set(it.attributes.map((a) => a.tag))) n.set(tag, (n.get(tag) ?? 0) + 1)
    return n
  })
  const statChoices = $derived([...statCounts.keys()].filter((tag) => !wantStats.includes(tag)).sort((a, b) => statName(a).localeCompare(statName(b))))
  const hasStat = (it: InvItem2, tag: string) => it.attributes.some((a) => a.tag === tag)
  const statHits = (it: InvItem2) => wantStats.filter((tag) => hasStat(it, tag)).length
  const filtering = $derived(wantTypes.length > 0 || wantStats.length > 0)
  const matches = (it: InvItem2) =>
    ofTypes(it) && (!wantStats.length || (anyStat ? statHits(it) > 0 : statHits(it) === wantStats.length))
  const found = $derived(filtering ? all.filter(matches) : all)

  const grid = $derived.by(() => {
    if (moveMode === 'donor') return donors.filter(matches).map((it) => ({ i: key(it), it }))
    if (moveMode === 'target') return targets.filter(matches).map((it) => ({ i: key(it), it }))
    if (!current) return []
    if (filtering) {
      const items = found.filter((it) => !onlyGear || isGear(it))
      const rank = (it: InvItem2) => (sortByGain ? (gainOf(it) ?? -Infinity) : statHits(it))
      return [...items].sort((a, b) => rank(b) - rank(a)).map((it) => ({ i: key(it), it }))
    }
    let items = current.items.filter((it) => !onlyGear || isGear(it))
    if (sortByGain) return [...items].filter((it) => gainOf(it) !== undefined).sort((a, b) => (gainOf(b) ?? -1) - (gainOf(a) ?? -1)).map((it) => ({ i: key(it), it }))
    if (onlyGear) return items.map((it) => ({ i: key(it), it }))
    const byIndex = new Map(current.items.map((it) => [it.index, it]))
    return Array.from({ length: current.size }, (_, i) => ({ i: String(i), it: byIndex.get(i) ?? null }))
  })
  const sel = $derived(all.find((it) => key(it) === picked) ?? null)
  const selGain = $derived(sel ? planner2.itemGains[key(sel)] : undefined)
  const slotLabel = (it: InvItem2) =>
    it.weapon ? t('slot.weapon') : it.slots.map((s) => slotName(planner2.catalog?.slots.find((x) => x.slot === s)?.key ?? String(s))).join(' / ') || t('inv.notEquipment')
  const tabLabel = (c: Container2) => (c.kind === 'inventory' ? t('inv.inventory') : c.kind === 'stash' ? t('inv.stash', { n: c.number }) : t('v2.inv.fort', { n: c.number, id: c.id.split('_C_')[0].replace(/^BP_/, '').replace(/_/g, ' ') }))
  const rune = (row: string | null) => (row ? planner2.catalog?.runes.find((r) => r.row === row) : undefined)
  // Row names are case-insensitive in the game (the save writes `fireDamage` for the `FireDamage` row).
  const affixTag = $derived(new Map((planner2.catalog?.affixes ?? []).map((a) => [a.row.toLowerCase(), a.tag])))
</script>

<div class="overlay">
  <div class="panel">
    <header>
      <span class="title">{t('inv.title')}<span class="who">{planner2.character?.name}</span></span>
      <span class="actions">
        <button class="btn ghost" disabled={planner2.inventoryLoading} onclick={() => planner2.loadInventory()} title={t('inv.reloadTitle')}>{t('inv.reload')}</button>
        <button class="btn" onclick={() => (planner2.view = null)}>{t('common.close')}</button>
      </span>
    </header>

    <div class="tabs">
      {#each tabs as c (c.id)}
        <button class="tab" class:on={!moveMode && c.id === current?.id} onclick={() => ((tab = c.id), (picked = null), (moveMode = ''))}>{tabLabel(c)} <small>{c.items.length}/{c.size}</small></button>
      {/each}
      {#if planner2.inventoryLoading}<span class="muted">{t('app.loading')}</span>{/if}
      {#if current?.saved}<span class="saved" class:old={now - current.saved > 120} title={t('inv.savedTitle')}>{t('inv.savedAgo', { age: age(current.saved) })}</span>{/if}
    </div>

    <div class="body">
      <div class="grid-wrap scroll">
        <div class="grid">
          {#each grid as { i, it } (i)}
            {#if it}
              <button class="slot" class:picked={picked === key(it)} style:--frame={rarityColor(it.rarity)} title={filtering || moveMode ? `${it.name} · ${tabLabel(tabs.find((c) => key(it).startsWith(`${c.id}#`)) ?? current!)}` : it.name} onclick={() => (picked = picked === key(it) ? null : key(it))}>
                {#if it.icon}<img class="icon" src={asset(it.icon)} alt="" />{:else}<span class="noicon">{it.name}</span>{/if}
                {#if it.tier > 0}<span class="lv">{it.tier}</span>{/if}
                {#if it.amount > 1}<span class="amount">{it.amount}</span>{/if}
                {#if it.donor && it.movable?.length}<span class="move {moveTier(it)}" title={t('v2.inv.moveDot', { n: lines(it).length, s: moveScore(it).toFixed(1) })}>{lines(it).length || ''}{#if it === top && moveMode === 'donor'}★{/if}</span>{/if}
                {#if it.move_target}<span class="target" title={t('v2.inv.targetDot', { n: it.line_moves ?? 0, c: (it.line_moves ?? 0) + 1 })}>⇣{(it.line_moves ?? 0) + 1}</span>{/if}
                {#if isGear(it) && gainOf(it) !== undefined}<span class="gain"><ImpactBadge value={gainOf(it)} title={t('v2.inv.gainTitle', { obj: planner2.objectiveLabel() })} /></span>{/if}
              </button>
            {:else}
              <span class="slot empty"></span>
            {/if}
          {:else}
            <p class="muted">{t('inv.none')}</p>
          {/each}
        </div>
      </div>

      <aside class="side scroll">
        <section>
          <div class="label">{t('v2.inv.filter')}{#if filtering}<span class="count"> · {t('v2.inv.found', { n: found.length })}</span>{/if}</div>
          <div class="chips">
            {#each typeChoices as id (id)}
              <button class="chip" class:on={wantTypes.includes(id)} onclick={() => (wantTypes = toggle(wantTypes, id))}>{typeLabel(id)}</button>
            {/each}
          </div>
          <div class="row">
            <select
              value=""
              onchange={(e) => {
                const v = e.currentTarget.value
                if (v) wantStats = [...wantStats, v]
                e.currentTarget.value = ''
              }}
            >
              <option value="">{t('inv.search')}</option>
              <optgroup label={t('v2.inv.movableGroup')}>
                {#each statChoices.filter((tag) => moveStats.includes(tag)) as tag (tag)}<option value={tag}>⇄ {statName(tag)} ({statCounts.get(tag)})</option>{/each}
              </optgroup>
              <optgroup label={t('v2.inv.otherGroup')}>
                {#each statChoices.filter((tag) => !moveStats.includes(tag)) as tag (tag)}<option value={tag}>{statName(tag)} ({statCounts.get(tag)})</option>{/each}
              </optgroup>
            </select>
            <label title={t('v2.inv.anyStatTitle')}><input type="checkbox" bind:checked={anyStat} /> {t('v2.inv.anyStat')}</label>
            {#if filtering}<button class="btn ghost" onclick={() => ((wantTypes = []), (wantStats = []))}>{t('inv.clear')}</button>{/if}
          </div>
          {#if wantStats.length}
            <div class="chips">
              {#each wantStats as tag (tag)}
                {@const g = planner2.impact(tag)}
                <button class="chip on" title={t('v2.inv.removeStat')} onclick={() => (wantStats = wantStats.filter((x) => x !== tag))}>
                  {#if moveStats.includes(tag)}⇄ {/if}{statName(tag)}{#if g !== undefined && !Number.isNaN(g)} <ImpactBadge value={g} title={t('v2.inv.rollGain', { obj: planner2.objectiveLabel() })} />{/if} ✕
                </button>
              {/each}
            </div>
          {/if}
          <p class="hint">{t('v2.inv.filterHint')}</p>
          <p class="hint reminder">⇄ {t('v2.inv.movableReminder')} <b>{moveStats.map(statName).join(', ')}</b></p>
        </section>

        <section>
          <div class="label">{t('inv.build')}</div>
          <div class="row">
            <button class="btn" disabled={planner2.evaluating || !planner2.inventory.length} onclick={() => planner2.evaluateInventory()}>
              {planner2.evaluating ? t('common.analyzing') : evaluated ? t('inv.reevaluate') : t('inv.evaluate')}
            </button>
            <label><input type="checkbox" bind:checked={sortByGain} disabled={!evaluated} /> {t('inv.sortGain')}</label>
            <label><input type="checkbox" bind:checked={onlyGear} /> {t('v2.inv.onlyGear')}</label>
          </div>
          <p class="hint">{stale ? t('inv.stale') : t('v2.inv.evaluateHint', { obj: planner2.objectiveLabel() })}</p>
        </section>

        <section>
          <div class="label">{t('v2.inv.move')}</div>
          <div class="row">
            <select bind:value={moveMode} onchange={() => (picked = null)}>
              <option value="">{t('v2.inv.moveOff')}</option>
              <option value="donor">{t('v2.inv.moveDonors', { n: donors.length })}</option>
              <option value="target">{t('v2.inv.moveTargets', { n: targets.length })}</option>
            </select>
          </div>
          <div class="chips">
            <button class="chip" class:on={!moveStat} onclick={() => (moveStat = '')}>{t('v2.inv.moveAll')}</button>
            {#each moveStats as tag (tag)}
              {@const g = planner2.impact(tag)}
              <button class="chip" class:on={moveStat === tag} onclick={() => (moveStat = moveStat === tag ? '' : tag)}>
                {info(tag)?.name || tag.split('.').pop()}{#if g !== undefined && !Number.isNaN(g)} <ImpactBadge value={g} title={t('v2.inv.rollGain', { obj: planner2.objectiveLabel() })} />{/if}
              </button>
            {/each}
          </div>
          <p class="hint">{t('v2.inv.moveHint')}</p>
          <div class="legend"><span class="move one">1</span> {t('v2.inv.moveOne')} <span class="move many">2</span> {t('v2.inv.moveMany')} <span class="move top">1</span> {t('v2.inv.moveTop')}</div>
          {#if wornTargets.length}
            <ul class="attrs">
              {#each wornTargets as w (w.slot)}<li><span style:color={rarityColor(w.rarity)}>{w.name}</span><span class="v">{t('v2.inv.nextCost', { c: (w.line_moves ?? 0) + 1 })}</span></li>{/each}
            </ul>
          {:else}
            <p class="hint warn">{t('v2.inv.noWornTarget')}</p>
          {/if}
        </section>

        {#if sel}
          <section class="detail">
            <div class="dname" style:color={rarityColor(sel.rarity)}>{#if sel.icon}<img class="dicon" src={asset(sel.icon)} alt="" style:border-color={rarityColor(sel.rarity)} />{/if}{sel.name}</div>
            <div class="muted">{slotLabel(sel)} · {rarityName(sel.rarity)} · {t('inv.tier', { n: sel.tier })}{sel.locked ? ` · ${t('inv.locked')}` : ''}</div>
            {#if sel.attributes.length}
              <ul class="attrs">
                {#each sel.attributes as a, k (k)}
                  {@const mv = sel.donor && sel.movable?.some((m) => m.tag === a.tag && m.value === a.value)}
                  <li class:mv class:ex={mv && exceptional(sel, a)} class:want={wantStats.includes(a.tag)}>
                    <span>{#if mv}<span class="mark" title={t('v2.inv.movable')}>⇄</span>{/if}{info(a.tag)?.name || a.tag.split('.').pop()}{#if sel.lucky.includes(a.tag)} <span class="lucky">{t('v2.inv.lucky')}</span>{/if}</span>
                    <span class="v">{formatValue2(a.value, info(a.tag))}{#if mv}<small> ×{quality(sel, a).toFixed(2)}</small>{#if lineGain(a) !== undefined} <ImpactBadge value={lineGain(a)} title={t('v2.inv.lineGain', { obj: planner2.objectiveLabel() })} />{/if}{/if}</span>
                  </li>
                {/each}
              </ul>
            {/if}
            {#if sel.donor}<p class="hint">{sel.movable?.length ? t('v2.inv.donorHint', { n: sel.movable.length }) : t('v2.inv.donorNone')}</p>{/if}
            {#if sel.move_target}<p class="hint">{t('v2.inv.targetHint', { n: sel.line_moves ?? 0, c: (sel.line_moves ?? 0) + 1 })}</p>{/if}
            {#if sel.sockets.length}
              <div class="runes">{#each sel.sockets as s, k (k)}<span class="rune">{#if rune(s)?.icon}<img src={asset(rune(s)?.icon)} alt="" />{/if}{rune(s)?.name ?? t('v2.item.emptySocket')}</span>{/each}</div>
            {/if}
            {#if sel.monogram}<p class="mono">{info(sel.monogram)?.desc || info(sel.monogram)?.name || sel.monogram.split('.').pop()}</p>{/if}
            {#if sel.pools.some((p) => p.length)}
              <div class="label">{t('inv.pools')}</div>
              {#each sel.pools as pool, k (k)}
                {#if pool.length}<div class="pool"><span class="pn">{k + 1}</span>{#each pool as r, j (j)}<span class="pa">{info(affixTag.get(r.toLowerCase()) ?? r)?.name || r}</span>{/each}</div>{/if}
              {/each}
            {/if}
            {#if isGear(sel)}
              <div class="row">
                {#if selGain}<span>{t('inv.gain')} <ImpactBadge value={planner2.gainOf(selGain.impact)} title={t('v2.inv.gainTitle', { obj: planner2.objectiveLabel() })} /></span>{/if}
                <button class="btn" onclick={() => planner2.tryItem(sel, sel.weapon ? null : (selGain?.slot ?? sel.slots[0]))}>{t('inv.try')}</button>
              </div>
            {/if}
          </section>
        {/if}
      </aside>
    </div>
  </div>
</div>

<style>
  .overlay {
    position: fixed;
    inset: 0;
    z-index: 600;
    display: flex;
    padding: 24px;
    background: rgba(8, 7, 5, 0.86);
  }
  .panel {
    flex: 1;
    min-height: 0;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 14px 18px;
    background: var(--panel);
  }
  header {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  .title {
    font-family: var(--font-title);
    font-size: 20px;
    color: var(--gold-bright);
  }
  .who {
    margin-left: 12px;
    color: var(--text-dim);
    font-size: 16px;
  }
  .actions,
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    font-family: var(--font-ui);
    font-size: 13px;
  }
  .tabs {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
  }
  .tab {
    font-family: var(--font-ui);
    font-size: 13px;
    color: var(--text-dim);
    background: var(--panel-2);
    border: 1px solid var(--line);
    padding: 4px 10px;
    cursor: pointer;
  }
  .tab.on {
    color: var(--gold-bright);
    border-color: var(--gold);
  }
  .tab small,
  .muted {
    color: var(--text-faint);
    font-family: var(--font-ui);
    font-size: 12.5px;
  }
  .saved {
    margin-left: auto;
    font-family: var(--font-ui);
    font-size: 12px;
    color: var(--text-dim);
  }
  .saved.old {
    color: #f0c46b;
  }
  .body {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: minmax(0, 1fr) 340px;
    gap: 14px;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, 64px);
    gap: 6px;
  }
  .slot {
    position: relative;
    width: 64px;
    height: 64px;
    padding: 0;
    border: 2px solid var(--frame, var(--line));
    background: radial-gradient(circle at 50% 35%, color-mix(in srgb, var(--frame, #333) 25%, #1a1712), #0e0d0a 75%);
    cursor: pointer;
  }
  .slot.empty {
    border-color: #2a251c;
    background: #12100c;
  }
  .slot.picked {
    outline: 2px solid var(--gold-bright);
    outline-offset: 1px;
  }
  .icon {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: contain;
    padding: 4px;
  }
  .noicon {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 3px;
    font-family: var(--font-ui);
    font-size: 9.5px;
    line-height: 1.05;
    color: var(--text-dim);
    overflow: hidden;
  }
  .lv,
  .amount {
    position: absolute;
    top: 1px;
    left: 3px;
    font-family: var(--font-ui);
    font-size: 11px;
    color: #f3e3b3;
    text-shadow: 0 0 3px #000;
  }
  .amount {
    left: auto;
    right: 3px;
    top: auto;
    bottom: 1px;
  }
  .gain {
    position: absolute;
    left: 50%;
    bottom: -6px;
    transform: translateX(-50%) scale(0.85);
    background: #12100c;
    border-radius: 9px;
  }
  .side {
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-height: 0;
  }
  section {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .label {
    font-size: 11px;
  }
  .hint {
    margin: 0;
    font-family: var(--font-ui);
    font-size: 12px;
    color: var(--text-dim);
  }
  .detail {
    border: 1px solid var(--gold-dim);
    padding: 8px 10px;
  }
  .dname {
    display: flex;
    align-items: center;
    gap: 10px;
    font-family: var(--font-title);
    font-size: 17px;
  }
  .dicon {
    width: 48px;
    height: 48px;
    object-fit: contain;
    border: 2px solid;
    background: #0e0d0a;
  }
  .attrs {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .attrs li {
    display: flex;
    justify-content: space-between;
    gap: 8px;
    font-size: 14px;
  }
  .attrs .v {
    font-variant-numeric: tabular-nums;
  }
  .runes {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .rune {
    display: flex;
    align-items: center;
    gap: 4px;
    font-family: var(--font-ui);
    font-size: 12px;
    border: 1px solid var(--line);
    border-radius: 10px;
    padding: 1px 8px 1px 2px;
  }
  .rune img {
    width: 18px;
    height: 18px;
    border-radius: 50%;
  }
  .mono {
    margin: 0;
    font-size: 13px;
    font-style: italic;
    color: #d3a8e0;
  }
  .pool {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    font-family: var(--font-ui);
    font-size: 11.5px;
    color: var(--text-dim);
  }
  .pn {
    color: var(--gold);
  }
  .move,
  .target {
    position: absolute;
    top: 1px;
    right: 2px;
    min-width: 16px;
    height: 16px;
    padding: 0 3px;
    border-radius: 8px;
    font-family: var(--font-ui);
    font-size: 10.5px;
    line-height: 16px;
    text-align: center;
    color: #0e0d0a;
    font-weight: 700;
    box-shadow: 0 0 3px #000;
  }
  .legend .move {
    position: static;
    display: inline-block;
  }
  .move.one {
    background: #6aa6e8;
  }
  .move.many {
    background: #6fcf7a;
  }
  .move.top {
    background: #f0b43c;
    box-shadow: 0 0 6px #f0b43c;
  }
  .target {
    right: auto;
    left: 2px;
    top: auto;
    bottom: 1px;
    background: #c77dff;
  }
  .legend {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    font-family: var(--font-ui);
    font-size: 11.5px;
    color: var(--text-dim);
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .chip {
    font-family: var(--font-ui);
    font-size: 12px;
    color: var(--text-dim);
    background: var(--panel-2);
    border: 1px solid var(--line);
    border-radius: 10px;
    padding: 1px 8px;
    cursor: pointer;
  }
  .chip.on {
    color: var(--gold-bright);
    border-color: var(--gold);
  }
  .reminder {
    color: #9fd3ff;
  }
  .warn {
    color: #f0c46b;
  }
  .attrs li.want {
    background: color-mix(in srgb, var(--gold) 18%, transparent);
  }
  .count {
    color: var(--text-dim);
  }
  .attrs li.mv {
    color: #9fd3ff;
  }
  .attrs li.ex {
    color: #f0b43c;
  }
  .mark {
    margin-right: 4px;
  }
  .lucky {
    font-family: var(--font-ui);
    font-size: 10.5px;
    color: #f0b43c;
  }
  .attrs small {
    color: var(--text-faint);
  }
  .pa {
    border: 1px solid var(--line);
    border-radius: 8px;
    padding: 0 6px;
  }
</style>
