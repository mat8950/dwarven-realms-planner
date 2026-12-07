<script lang="ts">
  // Stats of the oath generation: the stats that move the objective most ("keys"), the derived values of the
  // engine (health, armor, crit, sigils...), then the catalog's panel sections; each with its change vs the save.
  import { onDestroy } from 'svelte'
  import { asset } from '../../lib/game'
  import { debug } from '../../lib/debug.svelte'
  import { raceName, t } from '../../lib/i18n.svelte'
  import ImpactBadge from '../../components/ImpactBadge.svelte'
  import { formatDelta2, formatValue2 } from '../format2'
  import { planner2 } from '../store2.svelte'
  import type { AttrInfo2, Derived } from '../types2'
  import DpsView2 from './DpsView2.svelte'

  let tab = $state<'stats' | 'dps'>('stats')
  let hovered = $state<string | null>(null)
  let now = $state(Date.now())
  const tick = setInterval(() => (now = Date.now()), 1000)
  onDestroy(() => clearInterval(tick))
  const elapsed = $derived(planner2.analyzing ? Math.max(0, Math.floor((now - planner2.analyzeStarted) / 1000)) : 0)

  const info = (tag: string) => planner2.catalog?.attributes[tag]
  const label = (tag: string) => info(tag)?.name || tag.split('.').pop() || tag
  const value = (tag: string, s = planner2.stats) => s?.attributes[tag] ?? 0

  const F = (format: string, digits = 1): AttrInfo2 => ({ name: '', desc: '', format, digits, icon: null, visible: true })
  /** Derived values of the engine (stats.rs Derived), in the order of the game's character sheet. */
  const DERIVED: [keyof Derived, AttrInfo2][] = [
    ['max_health', F('integer')],
    ['health_regen', F('flat')],
    ['recovery_limit', F('flat')],
    ['armor', F('integer')],
    ['armor_reduction', F('percent')],
    ['damage_reduction', F('percent')],
    ['effective_health', F('integer')],
    ['max_energy', F('flat')],
    ['energy_regen', F('flat', 2)],
    ['damage', F('flat')],
    ['crit_chance', F('percent')],
    ['crit_damage', F('percent')],
    ['attack_speed', F('percent')],
    ['boss_mult', F('flat', 3)],
    ['sigil_damage', F('percent')],
    ['sigil_charge_speed', F('percent')],
    ['sigil_crit_chance', F('percent')],
    ['sigil_crit_damage', F('flat', 2)],
  ]
  const dval = (k: keyof Derived, s = planner2.stats) => s?.derived[k] ?? 0

  /** Panel sections without rows at zero in both builds. */
  const sections = $derived(
    (planner2.catalog?.panel ?? []).map((s) => ({ ...s, tags: s.tags.filter((tag) => value(tag) !== 0 || value(tag, planner2.baseline) !== 0) })).filter((s) => s.tags.length),
  )

  /** Rollable stats that move the objective most. */
  const keyStats = $derived(
    [...planner2.rollableTags]
      .map((tag) => [tag, planner2.impact(tag) ?? 0] as const)
      .filter(([, v]) => v > 1e-7)
      .sort((a, b) => b[1] - a[1])
      .slice(0, 8)
      .map(([tag]) => tag),
  )
  const stanceKey = $derived(planner2.catalog?.stances.find((s) => s.stance === planner2.activeStance())?.key ?? '')
  const oathName = $derived(planner2.oathTree(planner2.oathState(planner2.activeStance())?.subclass)?.name ?? '')
</script>

<section class="panel frame">
  <header>
    <div class="tabs">
      <button class="tab title" class:active={tab === 'stats'} onclick={() => (tab = 'stats')}>{t('tab.stats')}</button>
      <button class="tab title" class:active={tab === 'dps'} onclick={() => (tab = 'dps')}>{t('tab.dps')}</button>
    </div>
    {#if planner2.character}
      <div class="who">
        <div class="name title">{planner2.character.name}</div>
        <div class="lvl label">
          {t('v2.stats.level', { n: planner2.character.level, race: raceName(planner2.character.race), stance: t(`v2.stance.${stanceKey}`, {}, stanceKey) })}{oathName ? ` · ${oathName}` : ''}
        </div>
      </div>
    {/if}
    <hr class="gold-rule" />
  </header>

  {#if tab === 'stats'}
    <div class="rows scroll">
      {#if planner2.character}
        <div class="key">
          <div class="key-title label" title={t('stats.keysTitle')}>
            {t('stats.keys', { obj: planner2.objectiveLabel() })}
            {#if planner2.analyzing}<span class="spin" title={t('stats.keysLoading')}>◌</span>{/if}
          </div>
          {#if planner2.analyzeError}
            <button class="kmsg err" title={planner2.analyzeError} onclick={() => (debug.open = true)}>{t('stats.keysError')}</button>
          {/if}
          {#each keyStats as tag (tag)}
            <div class="krow">
              {#if info(tag)?.icon}<img src={asset(info(tag)?.icon)} alt="" />{:else}<span class="noicon"></span>{/if}
              <span class="lbl">{label(tag)}</span>
              <span class="roll">{formatValue2(planner2.roll(tag) ?? 0, info(tag))}</span>
              <ImpactBadge value={planner2.impact(tag)} title={t('v2.item.rollGain', { obj: planner2.objectiveLabel() })} />
            </div>
          {:else}
            {#if planner2.analyzing || (!planner2.analyzeError && !Object.keys(planner2.impacts).length)}
              <p class="kmsg">{t('stats.keysLoading')}{#if elapsed >= 5} · {t('stats.keysSlow', { s: elapsed })}{/if}</p>
            {:else if !planner2.analyzeError}
              <p class="kmsg">{t('stats.keysNone')}</p>
            {/if}
          {/each}
          <p class="kmsg">{t('v2.stats.keysRoll', { n: planner2.rollLevel() })}</p>
        </div>
        <hr class="gold-rule sep" />
      {/if}

      <h3 class="label">{t('v2.stats.derived')}</h3>
      {#each DERIVED as [k, f] (k)}
        {@const v = dval(k)}
        {@const d = v - dval(k, planner2.baseline)}
        <div class="row">
          <span class="noicon"></span>
          <span class="lbl" title={t(`v2.derivedTitle.${k}`, {}, '')}>{t(`v2.derived.${k}`, {}, k)}</span>
          <span class="val">{formatValue2(v, f, false)}</span>
          <span class="delta" class:good={d > 0} class:bad={d < 0}>{planner2.baseline ? formatDelta2(d, f) : ''}</span>
        </div>
      {/each}

      {#each sections as s (s.key)}
        <hr class="gold-rule sep" />
        <h3 class="label">{t(`v2.panel.${s.key}`, {}, s.title)}</h3>
        {#each s.tags as tag (tag)}
          {@const v = value(tag)}
          {@const d = v - value(tag, planner2.baseline)}
          <div class="row" role="listitem" onmouseenter={() => (hovered = tag)} onmouseleave={() => (hovered = null)}>
            {#if info(tag)?.icon}<img src={asset(info(tag)?.icon)} alt="" />{:else}<span class="noicon"></span>{/if}
            <span class="lbl">{label(tag)}</span>
            <span class="val">{formatValue2(v, info(tag))}</span>
            <span class="delta" class:good={d > 0} class:bad={d < 0}>{planner2.baseline ? formatDelta2(d, info(tag)) : ''}</span>
            {#if hovered === tag && info(tag)?.desc}<div class="desc parchment">{info(tag)?.desc}</div>{/if}
          </div>
        {/each}
      {/each}
    </div>
  {:else}
    <DpsView2 />
  {/if}
</section>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    min-height: 0;
    padding: 14px 16px 10px;
  }
  .tabs {
    display: flex;
    justify-content: center;
    gap: 6px;
    padding-bottom: 6px;
  }
  .tab {
    background: none;
    border: none;
    border-bottom: 2px solid transparent;
    padding: 0 16px 4px;
    font-size: 18px;
    cursor: pointer;
    opacity: 0.55;
  }
  .tab.active {
    opacity: 1;
    border-bottom-color: var(--gold);
  }
  .who {
    padding: 8px 4px 0;
  }
  .name {
    font-size: 22px;
  }
  .lvl {
    font-size: 13px;
    margin-top: 2px;
  }
  .rows {
    flex: 1;
    min-height: 0;
    padding-right: 6px;
  }
  .key {
    padding: 4px 6px 2px;
    background: linear-gradient(180deg, rgba(127, 211, 107, 0.06), transparent);
    border-left: 2px solid rgba(127, 211, 107, 0.45);
  }
  .key-title {
    font-size: 11px;
    margin-bottom: 4px;
  }
  .krow {
    display: grid;
    grid-template-columns: 20px minmax(0, 1fr) auto auto;
    gap: 8px;
    align-items: center;
    font-size: 15px;
    padding: 1px 0;
  }
  .krow img,
  .krow .noicon {
    width: 18px;
    height: 18px;
  }
  .roll {
    font-family: var(--font-ui);
    font-size: 12px;
    color: var(--text-faint);
  }
  .kmsg {
    margin: 2px 0 4px;
    font-family: var(--font-ui);
    font-size: 12px;
    color: var(--text-dim);
  }
  .kmsg.err {
    display: block;
    width: 100%;
    border: none;
    background: none;
    color: var(--bad);
    text-align: left;
    cursor: pointer;
  }
  .spin {
    display: inline-block;
    margin-left: 6px;
    color: var(--gold);
    animation: spin 1s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  h3 {
    font-size: 12px;
    margin: 6px 0 4px;
  }
  .row {
    position: relative;
    display: grid;
    grid-template-columns: 22px minmax(0, 1fr) auto auto;
    align-items: center;
    column-gap: 8px;
    padding: 2px 4px;
    font-size: 15.5px;
    border-radius: 2px;
  }
  .row:hover {
    background: rgba(201, 162, 74, 0.07);
  }
  .row img,
  .noicon {
    width: 22px;
    height: 22px;
    border-radius: 50%;
  }
  .lbl {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .val {
    font-variant-numeric: tabular-nums;
    text-align: right;
  }
  .delta {
    font-family: var(--font-ui);
    font-size: 12px;
    min-width: 54px;
    text-align: right;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .sep {
    margin: 8px 0;
  }
  .desc {
    position: absolute;
    right: calc(100% + 12px);
    top: -4px;
    width: 260px;
    padding: 8px 10px;
    font-size: 13px;
    z-index: 40;
    pointer-events: none;
  }
</style>
