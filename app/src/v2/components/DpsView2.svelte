<script lang="ts">
  // DPS of the oath generation as the engine computes it (dps.rs Dps2): each weapon attack of the oath, the
  // basic attack and each sigil, on normal enemies and on elites/bosses. The total is their sum; the
  // assumptions the engine made are listed below it.
  import { asset } from '../../lib/game'
  import { shortNumber } from '../../lib/format'
  import { t } from '../../lib/i18n.svelte'
  import { ELEMENT } from '../format2'
  import { planner2 } from '../store2.svelte'

  const dps = $derived(planner2.stats?.dps)
  const base = $derived(planner2.baseline?.dps)
  let showAssumptions = $state(false)
  let detail = $state<string | null>(null)

  const attackIcon = (id: string) => planner2.catalog?.attacks.find((a) => a.id === id)?.icon
  const sigilIcon = (id: string) => planner2.catalog?.sigils.find((s) => s.id === id)?.icon
  const slotText = (slot: string) => (slot === 'primary' ? t('common.primary') : slot === 'secondary' ? t('common.secondary') : t('v2.dps.basic'))
  const rel = (a: number, b: number | undefined) => (b ? a / b - 1 : 0)
  const pct = (x: number) => `${(x * 100).toFixed(1)}%`
  const share = (x: number, boss: boolean) => (dps ? x / Math.max(1e-9, boss ? dps.total_boss : dps.total) : 0)
</script>

<div class="dps scroll">
  {#if dps}
    <div class="totals">
      <div class="tot">
        <span class="label">{t('v2.dps.total')}</span>
        <span class="big">{shortNumber(dps.total)}</span>
        {#if Math.abs(rel(dps.total, base?.total)) > 1e-6}<span class="d" class:good={dps.total > (base?.total ?? 0)} class:bad={dps.total < (base?.total ?? 0)}>{rel(dps.total, base?.total) > 0 ? '+' : ''}{pct(rel(dps.total, base?.total))}</span>{/if}
      </div>
      <div class="tot">
        <span class="label">{t('v2.dps.totalBoss')}</span>
        <span class="big">{shortNumber(dps.total_boss)}</span>
        {#if Math.abs(rel(dps.total_boss, base?.total_boss)) > 1e-6}<span class="d" class:good={dps.total_boss > (base?.total_boss ?? 0)} class:bad={dps.total_boss < (base?.total_boss ?? 0)}>{rel(dps.total_boss, base?.total_boss) > 0 ? '+' : ''}{pct(rel(dps.total_boss, base?.total_boss))}</span>{/if}
      </div>
    </div>
    <p class="note">{t('v2.dps.rotation', { a: pct(dps.attack_time_share), b: pct(dps.basic_share), hit: shortNumber(dps.player_hit) })}</p>

    <div class="table">
      <div class="th">
        <span></span><span>{t('v2.dps.line')}</span><span>{t('v2.dps.hit')}</span><span>{t('v2.dps.rate')}</span><span>{t('v2.dps.normal')}</span><span>{t('v2.dps.boss')}</span>
      </div>
      {#each [...dps.attacks, dps.basic] as a (a.slot + a.id)}
        <button class="tr" class:off={a.dps_boss <= 0} onclick={() => (detail = detail === a.slot + a.id ? null : a.slot + a.id)}>
          <span class="ic">{#if attackIcon(a.id)}<img src={asset(attackIcon(a.id))} alt="" />{/if}</span>
          <span class="nm">{a.name || t('v2.dps.basic')}<small>{slotText(a.slot)}{a.energy ? ` · ${t('v2.dps.energy', { n: a.energy.toFixed(0) })}` : ''}{a.slot !== 'basic' ? ` · ${t('v2.dps.oathCast', { n: (a.oath_cast_scale ?? 1).toFixed(2) })}` : ''}</small></span>
          <span class="n">{shortNumber(a.hit + a.extra)}</span>
          <span class="n">{a.casts_per_sec.toFixed(2)}/s</span>
          <span class="n">{shortNumber(a.dps)}</span>
          <span class="n strong">{shortNumber(a.dps_boss)}<small>{pct(share(a.dps_boss, true))}</small></span>
        </button>
        {#if detail === a.slot + a.id}
          <div class="detail">
            {t('v2.dps.attackDetail', { mult: a.damage_mult.toFixed(2), bonus: pct(a.bonus), time: a.cast_time.toFixed(2), hit: shortNumber(a.hit), boss: shortNumber(a.hit_boss), extra: shortNumber(a.extra), extraBoss: shortNumber(a.extra_boss) })}
          </div>
        {/if}
      {/each}
      {#each dps.sigils as s (s.slot + s.id)}
        <button class="tr sigil" style:--el={ELEMENT[s.element] ?? 'var(--gold)'} onclick={() => (detail = detail === s.slot + s.id ? null : s.slot + s.id)}>
          <span class="ic">{#if sigilIcon(s.id)}<img src={asset(sigilIcon(s.id))} alt="" />{/if}</span>
          <span class="nm">{s.name}<small>{t('v2.dps.sigil', { slot: slotText(s.slot), el: s.element })}</small></span>
          <span class="n">{shortNumber(s.hit)}</span>
          <span class="n">{s.fires_per_sec.toFixed(2)}/s</span>
          <span class="n">{shortNumber(s.dps)}</span>
          <span class="n strong">{shortNumber(s.dps_boss)}<small>{pct(share(s.dps_boss, true))}</small></span>
        </button>
        {#if detail === s.slot + s.id}
          <div class="detail">
            {t('v2.dps.sigilDetail', { mult: s.skill_mult.toFixed(2), cc: pct(s.crit_chance), cm: s.crit_mult.toFixed(2), charges: s.charges_per_sec.toFixed(2), hit: shortNumber(s.hit), boss: shortNumber(s.hit_boss) })}
          </div>
        {/if}
      {:else}
        <p class="note">{t('v2.dps.noSigil')}</p>
      {/each}
    </div>
    <p class="fine">{t('v2.dps.fine')}</p>

    <button class="btn ghost wide" onclick={() => (showAssumptions = !showAssumptions)}>
      {showAssumptions ? '▾' : '▸'} {t('v2.dps.assumptions', { n: planner2.stats?.assumptions.length ?? 0 })}
    </button>
    {#if showAssumptions}
      <ul class="assumptions">
        {#each planner2.stats?.assumptions ?? [] as a, i (i)}<li>{a}</li>{/each}
      </ul>
    {/if}
  {:else}
    <p class="note">{t('common.analyzing')}</p>
  {/if}
</div>

<style>
  .dps {
    flex: 1;
    min-height: 0;
    padding-right: 6px;
  }
  .totals {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
    margin: 4px 0 6px;
  }
  .tot {
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: 6px;
    border: 1px solid var(--gold-dim);
    background: rgba(201, 162, 74, 0.06);
  }
  .tot .label {
    font-size: 11px;
  }
  .big {
    font-family: var(--font-title);
    font-size: 26px;
    color: var(--gold-bright);
  }
  .d {
    font-family: var(--font-ui);
    font-size: 13px;
  }
  .note,
  .fine {
    font-family: var(--font-ui);
    font-size: 12.5px;
    color: var(--text-dim);
    margin: 4px 0;
  }
  .fine {
    font-size: 11.5px;
    color: var(--text-faint);
  }
  .th,
  .tr {
    display: grid;
    grid-template-columns: 28px minmax(0, 1fr) 58px 52px 58px 66px;
    gap: 6px;
    align-items: center;
  }
  .th {
    font-family: var(--font-label);
    font-size: 10px;
    letter-spacing: 0.1em;
    text-transform: uppercase;
    color: var(--gold);
    padding: 4px 4px;
    border-bottom: 1px solid var(--line);
  }
  .th span:nth-child(n + 3) {
    text-align: right;
  }
  .tr {
    width: 100%;
    padding: 4px;
    background: none;
    border: none;
    border-bottom: 1px solid rgba(74, 63, 40, 0.4);
    color: var(--text);
    text-align: left;
    cursor: pointer;
  }
  .tr:hover {
    background: rgba(201, 162, 74, 0.06);
  }
  .tr.off {
    opacity: 0.5;
  }
  .tr.sigil {
    border-left: 2px solid var(--el);
  }
  .ic img {
    width: 26px;
    height: 26px;
    border-radius: 4px;
  }
  .nm {
    display: flex;
    flex-direction: column;
    min-width: 0;
    font-size: 14px;
  }
  .nm small,
  .n small {
    font-family: var(--font-ui);
    font-size: 11px;
    color: var(--text-dim);
  }
  .n {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    font-family: var(--font-ui);
    font-size: 13px;
    font-variant-numeric: tabular-nums;
  }
  .n.strong {
    color: var(--gold-bright);
  }
  .detail {
    font-family: var(--font-ui);
    font-size: 12px;
    color: var(--text-dim);
    padding: 4px 8px 6px 38px;
    background: rgba(0, 0, 0, 0.2);
  }
  .wide {
    width: 100%;
    text-align: left;
    margin-top: 6px;
  }
  .assumptions {
    margin: 4px 0 8px;
    padding-left: 18px;
    font-family: var(--font-ui);
    font-size: 12px;
    color: var(--text-dim);
  }
  .assumptions li {
    margin: 2px 0;
  }
</style>
