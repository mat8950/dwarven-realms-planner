<script lang="ts">
  // Top bar of the oath generation. Session, runs and history are not offered for this generation yet.
  import { asset } from '../../lib/game'
  import { LANGUAGES, i18n, t } from '../../lib/i18n.svelte'
  import { updater } from '../../lib/update.svelte'
  import { ZOOMS, zoom } from '../../lib/zoom.svelte'
  import { debug } from '../../lib/debug.svelte'
  import { formatValue2, fromDisplay2, isPercent, toDisplay2 } from '../format2'
  import { oathSpent, planner2 } from '../store2.svelte'
  import type { Distance2, Objective2 } from '../types2'

  const OBJECTIVES: Objective2[] = ['dps_boss', 'dps', 'effective_health', 'max_health']
  const stance = $derived(planner2.activeStance())
  const weaponStance = $derived(planner2.weaponRow ? planner2.catalog?.weapons.find((w) => w.row === planner2.weaponRow)?.stance : planner2.character?.stance)
  const oath = $derived(planner2.oathState(stance))
  const oathTree = $derived(planner2.oathTree(oath?.subclass))
  const edited = $derived(planner2.editedCount())
  const info = (tag: string) => planner2.catalog?.attributes[tag]

  let open = $state<'situation' | null>(null)
  let statusRow = $state('')
  let statusQuery = $state('')
  let effectTag = $state('')
  let effectValue = $state(0)
  const statusInfo = (row: string) => planner2.catalog?.status_effects?.find((e) => e.row === row)
  const statusBonus = (row: string, stacks: number) => (statusInfo(row)?.attributes ?? []).map(([tg, v]) => `${formatValue2(v * stacks, info(tg))} ${info(tg)?.name || tg.split('.').pop()}`).join(' · ')
  const statusChoices = $derived.by(() => {
    const q = statusQuery.trim().toLowerCase()
    const active = planner2.activeStatus()
    return (planner2.catalog?.status_effects ?? [])
      .filter((e) => e.positive && !(e.row in active) && e.attributes.length)
      .filter((e) => !q || `${e.name} ${e.row} ${e.desc}`.toLowerCase().includes(q))
      .sort((a, b) => (a.name || a.row).localeCompare(b.name || b.row))
  })
  const effectChoices = $derived(
    Object.entries(planner2.catalog?.attributes ?? {})
      .filter(([tg, a]) => a.name && a.format !== 'none' && !tg.startsWith('EasyRPG.Items.Modifiers.'))
      .map(([tag, a]) => ({ tag, name: a.name }))
      .sort((a, b) => a.name.localeCompare(b.name)),
  )
  const activeCount = $derived(Object.keys(planner2.activeStatus()).length + planner2.effects.length + Number(planner2.situation.heart_stoneskin > 0) + Number(planner2.situation.oath_mastery > 0) + Number(planner2.situation.fellowship_vigor > 0) + Number(planner2.situation.fellowship_steadfast > 0) + Number(planner2.situation.distance !== 'neither'))
  function addEffect() {
    if (!effectTag || !Number.isFinite(effectValue)) return
    planner2.effects = [...planner2.effects.filter((e) => e.tag !== effectTag), { tag: effectTag, value: fromDisplay2(effectValue, info(effectTag)) }]
    effectValue = 0
  }
  function keepInView(node: HTMLElement) {
    const fit = () => {
      node.style.left = '0px'
      const r = node.getBoundingClientRect()
      const over = r.right - (window.innerWidth - 12)
      if (over > 0) node.style.left = `${-Math.min(over, Math.max(0, r.left - 12))}px`
      node.style.maxHeight = `${Math.max(200, window.innerHeight - r.top - 12)}px`
    }
    fit()
    window.addEventListener('resize', fit)
    return { destroy: () => window.removeEventListener('resize', fit) }
  }
  const stanceLabel = (key: string) => t(`v2.stance.${key}`, {}, key)
  /** Where the hits land: Close Quarters bonuses within 5 m, Long Shot ones past 6 m. */
  const DISTANCES: Distance2[] = ['neither', 'near', 'far']
  const setSituation = (k: 'oath_mastery' | 'heart_stoneskin', v: number) => (planner2.situation = { ...planner2.situation, [k]: Math.max(0, Math.round(v || 0)) })
</script>

<header class="bar frame">
  <div class="brand">
    <span class="title">Dwarven Realms</span>
    <span class="label sub">Planner · {t('v2.top.generation')}</span>
  </div>

  <label class="group">
    <span class="label">{t('top.character')}</span>
    <select class="field" value={planner2.character?.save} onchange={(e) => planner2.open(e.currentTarget.value)}>
      {#each planner2.saves as s (s.path)}<option value={s.path}>{s.name} · {t('top.level', { n: s.level })}</option>{/each}
    </select>
  </label>

  <label class="group">
    <span class="label">{t('v2.top.weapon')}</span>
    <select class="field" value={stance} onchange={(e) => (planner2.stance = +e.currentTarget.value === weaponStance ? null : +e.currentTarget.value)}>
      {#each planner2.catalog?.stances ?? [] as s (s.stance)}
        <option value={s.stance}>{stanceLabel(s.key)}{s.stance === weaponStance ? t('top.weaponStance') : ''}{planner2.oathState(s.stance) ? ` · ${planner2.oathTree(planner2.oathState(s.stance)?.subclass)?.name ?? ''}` : ''}</option>
      {/each}
    </select>
  </label>

  <label class="group">
    <span class="label">{t('top.objective')}</span>
    <select class="field" value={planner2.objective} onchange={(e) => planner2.setObjective(e.currentTarget.value as Objective2)}>
      {#each OBJECTIVES as o (o)}<option value={o}>{t(`v2.objective.${o}`)}</option>{/each}
    </select>
    <span class="spin" class:on={planner2.analyzing} title={t('top.analyzing')}>◌</span>
  </label>

  <div class="group pop-anchor">
    <button class="btn" onclick={() => (open = open === 'situation' ? null : 'situation')}>{t('v2.top.situation')} {activeCount ? `(${activeCount})` : ''}</button>
    {#if open === 'situation'}
      <div class="pop frame" use:keepInView>
        <div class="label">{t('v2.sit.title')}</div>
        <label class="eff" title={t('v2.oath.masteryTitle')}><span>{t('v2.oath.mastery')}</span><input class="field stacks" type="number" min="0" value={planner2.situation.oath_mastery} onchange={(e) => setSituation('oath_mastery', +e.currentTarget.value)} /></label>
        <label class="eff" title={t('v2.sit.stoneskinTitle')}><span>{t('v2.sit.stoneskin')}</span><input class="field stacks" type="number" min="0" value={planner2.situation.heart_stoneskin} onchange={(e) => setSituation('heart_stoneskin', +e.currentTarget.value)} /></label>
        <label class="eff" title={t('v2.sit.vigorTitle')}><span>{t('v2.sit.vigor')}</span><input class="field stacks" type="number" min="0" value={planner2.situation.fellowship_vigor} onchange={(e) => planner2.setFellowship('fellowship_vigor', +e.currentTarget.value)} /></label>
        <label class="eff" title={t('v2.sit.steadfastTitle')}><span>{t('v2.sit.steadfast')}</span><input class="field stacks" type="number" min="0" value={planner2.situation.fellowship_steadfast} onchange={(e) => planner2.setFellowship('fellowship_steadfast', +e.currentTarget.value)} /></label>
        <div class="eff" title={t('v2.sit.distanceTitle')}>
          <span>{t('v2.sit.distance')}</span>
          <span class="seg3" role="radiogroup" aria-label={t('v2.sit.distance')}>
            {#each DISTANCES as d (d)}
              <button class="btn ghost" role="radio" aria-checked={planner2.situation.distance === d} class:on={planner2.situation.distance === d} title={t(`v2.sit.distanceTitle.${d}`)} onclick={() => (planner2.situation = { ...planner2.situation, distance: d })}>{t(`v2.sit.distance.${d}`)}</button>
            {/each}
          </span>
        </div>
        <hr class="gold-rule" />
        <div class="label">{t('fx.game')}</div>
        <p class="hint">{t('v2.sit.statusHint')}</p>
        {#each Object.entries(planner2.activeStatus()) as [row, stacks] (row)}
          {@const e = statusInfo(row)}
          <div class="eff status">
            {#if e?.icon}<img src={asset(e.icon)} alt="" />{/if}
            <span class="sname" title={e?.desc}>{e?.name || row}<small>{statusBonus(row, stacks) || e?.desc}</small></span>
            <input class="field stacks" type="number" min="1" max={e?.max_stack} value={stacks} onchange={(ev) => planner2.setStatus(row, parseFloat(ev.currentTarget.value), e?.max_stack ?? 1)} />
            <span class="v">/{e?.max_stack ?? '?'}</span>
            <button class="btn ghost" onclick={() => planner2.setStatus(row, 0, 1)}>✕</button>
          </div>
        {/each}
        <div class="eff-add">
          <input class="field" placeholder={t('fx.search')} bind:value={statusQuery} />
          <select class="field" bind:value={statusRow}>
            <option value="">{t('fx.pick')}</option>
            {#each statusChoices as e (e.row)}<option value={e.row}>{e.max_stack > 1 ? t('fx.option', { name: e.name || e.row, n: e.max_stack }) : e.name || e.row}</option>{/each}
          </select>
          <button class="btn" disabled={!statusRow} onclick={() => (planner2.setStatus(statusRow, statusInfo(statusRow)?.max_stack ?? 1, statusInfo(statusRow)?.max_stack ?? 1), (statusRow = ''))}>{t('common.add')}</button>
        </div>
        {#if planner2.statusEffects !== null}<button class="btn ghost" onclick={() => (planner2.statusEffects = null)}>{t('v2.sit.statusSave')}</button>{/if}
        <hr class="gold-rule" />
        <div class="label">{t('fx.free')}</div>
        <p class="hint">{t('fx.freeHint')}</p>
        {#each planner2.effects as e (e.tag)}
          <div class="eff">
            <span>{info(e.tag)?.name || e.tag}</span>
            <span class="v">{+toDisplay2(e.value, info(e.tag)).toFixed(3)}{isPercent(info(e.tag)) ? '%' : ''}</span>
            <button class="btn ghost" onclick={() => (planner2.effects = planner2.effects.filter((x) => x.tag !== e.tag))}>✕</button>
          </div>
        {/each}
        <div class="eff-add">
          <select class="field" bind:value={effectTag}>
            <option value="">{t('fx.attribute')}</option>
            {#each effectChoices as c (c.tag)}<option value={c.tag}>{c.name}</option>{/each}
          </select>
          <input class="field" type="number" step="any" bind:value={effectValue} />
          <button class="btn" onclick={addEffect} disabled={!effectTag}>{t('common.add')}</button>
        </div>
      </div>
    {/if}
  </div>

  <button class="btn" class:edited-view={Object.keys(planner2.oaths).length > 0} onclick={() => ((planner2.oathStance = stance), (planner2.view = 'oath'))} title={t('v2.top.oathTitle')}>
    {t('v2.top.oath', { name: oathTree?.name ?? t('v2.oath.none'), n: oathSpent(oathTree, oath) })}
  </button>
  <button class="btn" class:edited-view={planner2.appliedLabel !== null} disabled={!planner2.character} onclick={() => (planner2.view = 'optimize')} title={t('v2.opt.buttonTitle')}>
    {t('v2.opt.button')}
  </button>
  <button class="btn" class:edited-view={planner2.tree !== null} onclick={() => (planner2.view = 'tree')} title={t('top.treeTitle')}>{t('top.tree', { n: planner2.treeSpent(), max: planner2.treeBudget() })}{#if planner2.outerBudget() > 0 || planner2.outerSpent() > 0} · {t('top.outer', { n: planner2.outerSpent(), max: planner2.outerBudget() })}{/if}</button>
  <button class="btn" class:edited-view={planner2.cards !== null || planner2.elvenNodes !== null || planner2.characteristics !== null} onclick={() => (planner2.view = 'progress')} title={t('v2.top.progressTitle')}>{t('v2.top.progress')}</button>
  <button class="btn" disabled={!planner2.character} onclick={() => (planner2.view = 'inventory')} title={t('top.inventoryTitle')}>{t('top.inventory')}</button>

  <div class="spacer"></div>
  <button class="btn" title={t('top.reloadTitle')} onclick={() => void planner2.reloadSave()} disabled={!planner2.character}>{t('top.reload')}</button>
  <button class="btn" onclick={() => planner2.resetEdits()} disabled={!edited && !activeCount}>
    {t('top.reset')}{#if edited}<span class="edited">{t('top.edited', { n: edited })}</span>{/if}
  </button>
  {#if updater.available}
    <button class="btn update" disabled={updater.installing} title={t(updater.automatic ? 'top.updateTitle' : 'top.updateManualTitle', { v: updater.available.version })} onclick={() => updater.install()}>
      {updater.installing ? t('top.updating', { n: Math.round((updater.progress ?? 0) * 100) }) : t('top.update', { v: updater.available.version })}
    </button>
  {/if}
  <button class="btn ghost dbg" class:alert={debug.errors > 0} title={t('top.debugTitle')} onclick={() => (debug.open = !debug.open)}>
    Debug{#if debug.errors}<span class="nerr">{debug.errors}</span>{/if}
  </button>
  <label class="group zoom" title={t('top.zoomTitle')}>
    <select class="field" value={String(zoom.choice)} onchange={(e) => zoom.set(e.currentTarget.value === 'auto' ? 'auto' : Number(e.currentTarget.value))}>
      <option value="auto">{t('top.zoomAuto', { n: Math.round(zoom.applied * 100) })}</option>
      {#each ZOOMS as z (z)}<option value={String(z)}>{Math.round(z * 100)} %</option>{/each}
    </select>
  </label>
  <label class="group lang" title={t('top.language')}>
    <select class="field" value={i18n.lang} onchange={(e) => planner2.setLanguage(e.currentTarget.value)}>
      {#each LANGUAGES as l (l.code)}<option value={l.code}>{l.name}</option>{/each}
    </select>
  </label>
  <span class="build" title={t('top.buildTitle')}>{planner2.catalog?.build}</span>
</header>

<style>
  .bar {
    display: flex;
    align-items: center;
    gap: 8px 14px;
    flex-wrap: wrap;
    white-space: nowrap;
    padding: 10px 18px;
  }
  .brand {
    display: flex;
    flex-direction: column;
    line-height: 1;
    margin-right: 8px;
  }
  .brand .title {
    font-size: 21px;
  }
  .brand .sub {
    font-size: 11px;
    margin-top: 3px;
  }
  .group {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .group .label {
    font-size: 11px;
  }
  .pop-anchor {
    position: relative;
  }
  .pop {
    position: absolute;
    top: calc(100% + 10px);
    left: 0;
    width: 400px;
    max-width: calc(100vw - 24px);
    overflow-y: auto;
    white-space: normal;
    padding: 12px 14px;
    z-index: 100;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .hint {
    margin: 0;
    color: var(--text-dim);
    font-size: 13px;
  }
  .eff {
    display: flex;
    align-items: center;
    gap: 8px;
    font-family: var(--font-ui);
  }
  .eff span:first-child {
    flex: 1;
  }
  .eff .v {
    font-variant-numeric: tabular-nums;
  }
  .eff .stacks {
    width: 64px;
  }
  .seg3 {
    display: inline-flex;
    flex: none !important;
    border: 1px solid var(--line);
  }
  .seg3 .btn {
    padding: 2px 10px;
    font-size: 13px;
    border: none;
    border-radius: 0;
  }
  .seg3 .btn + .btn {
    border-left: 1px solid var(--line);
  }
  .seg3 .btn.on {
    background: rgba(201, 162, 74, 0.18);
    color: var(--gold-bright);
  }
  .eff.status img {
    width: 26px;
    height: 26px;
    border-radius: 4px;
  }
  .eff.status .sname {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    overflow-wrap: anywhere;
  }
  .eff.status small {
    font-size: 11.5px;
    color: var(--text-dim);
  }
  .eff-add {
    display: flex;
    gap: 6px;
  }
  .eff-add select,
  .eff-add input:first-child {
    flex: 1;
    min-width: 0;
  }
  .eff-add input[type='number'] {
    width: 80px;
  }
  .spacer {
    flex: 1;
  }
  .spin {
    color: var(--gold);
    opacity: 0;
    transition: opacity 0.2s;
  }
  .spin.on {
    opacity: 1;
    animation: spin 1s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  .edited-view {
    border-color: var(--gold-bright);
  }
  .edited {
    color: var(--gold-bright);
    font-family: var(--font-ui);
  }
  .dbg.alert {
    color: var(--bad);
    border-color: rgba(229, 115, 95, 0.5);
  }
  .nerr {
    margin-left: 6px;
    background: var(--bad);
    color: #1a0d0a;
    border-radius: 8px;
    padding: 0 6px;
    font-size: 12px;
  }
  .build {
    color: var(--text-faint);
    font-family: var(--font-ui);
    font-size: 12px;
  }
  .btn.update {
    border-color: var(--gold);
    background: rgba(201, 162, 74, 0.12);
  }
</style>
