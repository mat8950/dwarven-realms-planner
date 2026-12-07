<script lang="ts">
  // Bag, shared stash tabs and fort containers of the open character (Container2), with the gain of each
  // equipment item measured in its slot by the v2 engine.
  import { onDestroy } from 'svelte'
  import { asset } from '../../lib/game'
  import { fmtDate, rarityName, slotName, t } from '../../lib/i18n.svelte'
  import ImpactBadge from '../../components/ImpactBadge.svelte'
  import { formatValue2, rarityColor } from '../format2'
  import { planner2 } from '../store2.svelte'
  import type { Container2, InvItem2 } from '../types2'

  let tab = $state<string | null>(null)
  let picked = $state<string | null>(null)
  let sortByGain = $state(false)
  let onlyGear = $state(false)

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
  const key = (it: InvItem2) => `${current?.id}#${it.index}`
  const gainOf = (it: InvItem2) => planner2.gainOf(planner2.itemGains[key(it)]?.impact)
  const isGear = (it: InvItem2) => it.weapon || it.slots.length > 0
  const evaluated = $derived(Object.keys(planner2.itemGains).length > 0)
  const stale = $derived(planner2.itemGainsFor !== '' && planner2.itemGainsFor !== planner2.buildKey())

  const grid = $derived.by(() => {
    if (!current) return []
    let items = current.items.filter((it) => !onlyGear || isGear(it))
    if (sortByGain) return [...items].filter((it) => gainOf(it) !== undefined).sort((a, b) => (gainOf(b) ?? -1) - (gainOf(a) ?? -1)).map((it) => ({ i: it.index, it }))
    if (onlyGear) return items.map((it) => ({ i: it.index, it }))
    const byIndex = new Map(current.items.map((it) => [it.index, it]))
    return Array.from({ length: current.size }, (_, i) => ({ i, it: byIndex.get(i) ?? null }))
  })
  const sel = $derived(current?.items.find((it) => key(it) === picked) ?? null)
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
        <button class="tab" class:on={c.id === current?.id} onclick={() => ((tab = c.id), (picked = null))}>{tabLabel(c)} <small>{c.items.length}/{c.size}</small></button>
      {/each}
      {#if planner2.inventoryLoading}<span class="muted">{t('app.loading')}</span>{/if}
      {#if current?.saved}<span class="saved" class:old={now - current.saved > 120} title={t('inv.savedTitle')}>{t('inv.savedAgo', { age: age(current.saved) })}</span>{/if}
    </div>

    <div class="body">
      <div class="grid-wrap scroll">
        <div class="grid">
          {#each grid as { i, it } (i)}
            {#if it}
              <button class="slot" class:picked={picked === key(it)} style:--frame={rarityColor(it.rarity)} title={it.name} onclick={() => (picked = picked === key(it) ? null : key(it))}>
                {#if it.icon}<img class="icon" src={asset(it.icon)} alt="" />{:else}<span class="noicon">{it.name}</span>{/if}
                {#if it.tier > 0}<span class="lv">{it.tier}</span>{/if}
                {#if it.amount > 1}<span class="amount">{it.amount}</span>{/if}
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

        {#if sel}
          <section class="detail">
            <div class="dname" style:color={rarityColor(sel.rarity)}>{#if sel.icon}<img class="dicon" src={asset(sel.icon)} alt="" style:border-color={rarityColor(sel.rarity)} />{/if}{sel.name}</div>
            <div class="muted">{slotLabel(sel)} · {rarityName(sel.rarity)} · {t('inv.tier', { n: sel.tier })}{sel.locked ? ` · ${t('inv.locked')}` : ''}</div>
            {#if sel.attributes.length}
              <ul class="attrs">
                {#each sel.attributes as a, k (k)}<li><span>{info(a.tag)?.name || a.tag.split('.').pop()}</span><span class="v">{formatValue2(a.value, info(a.tag))}</span></li>{/each}
              </ul>
            {/if}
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
  .pa {
    border: 1px solid var(--line);
    border-radius: 8px;
    padding: 0 6px;
  }
</style>
