<script lang="ts">
  // Paperdoll of the oath generation: the armour around, the fossil on top, the weapon in hand below with the
  // two sigils its oath binds to the primary and secondary attacks (the offhand slots are gone).
  import { asset } from '../../lib/game'
  import { slotName, t } from '../../lib/i18n.svelte'
  import { shortNumber } from '../../lib/format'
  import { ELEMENT } from '../format2'
  import { planner2 } from '../store2.svelte'
  import ItemSlot2 from './ItemSlot2.svelte'

  const LEFT = [0, 1, 3, 2, 4]
  const RIGHT = [8, 9, 6, 7, 5]
  const TOP = 10
  const PET = 14

  const item = (v: number) => planner2.character?.items.find((i) => i.slot === v) ?? null
  const label = (v: number) => slotName(planner2.catalog?.slots.find((s) => s.slot === v)?.key ?? String(v))
  const boss = $derived(planner2.objective !== 'dps')
  const total = $derived((boss ? planner2.stats?.dps.total_boss : planner2.stats?.dps.total) ?? 0)
  const base = $derived((boss ? planner2.baseline?.dps.total_boss : planner2.baseline?.dps.total) ?? 0)
  const delta = $derived(base ? total / base - 1 : 0)

  /** Sigil bound to each attack slot, from the DPS lines (what the engine counts). */
  const sigils = $derived(
    ['primary', 'secondary'].map((slot) => {
      const d = planner2.stats?.dps.sigils.find((s) => s.slot === slot)
      const info = d ? planner2.catalog?.sigils.find((s) => s.id === d.id) : undefined
      return { slot, d, info }
    }),
  )
  const openOath = () => ((planner2.oathStance = planner2.activeStance()), (planner2.view = 'oath'))
</script>

<section class="doll frame">
  <div class="col">
    {#each LEFT as v (v)}<ItemSlot2 sel={v} item={item(v)} label={label(v)} />{/each}
  </div>

  <div class="center">
    <div class="top"><ItemSlot2 sel={TOP} item={item(TOP)} label={label(TOP)} size={80} /></div>

    <div class="hero">
      {#if planner2.character}
        <div class="emblem">
          <div class="ring"></div>
          <div class="cr-label label">{boss ? t('v2.doll.dpsBoss') : t('v2.doll.dps')}</div>
          <div class="cr">{shortNumber(total)}</div>
          {#if Math.abs(delta) > 1e-6}
            <div class="cr-delta" class:good={delta > 0} class:bad={delta < 0}>{delta > 0 ? '+' : ''}{(delta * 100).toFixed(2)}%</div>
          {/if}
        </div>
      {/if}
    </div>

    <div class="weapon">
      <div class="wrow">
        <ItemSlot2 sel="weapon" item={planner2.character?.weapon ?? null} label={t('slot.weapon')} size={84} />
        <ItemSlot2 sel={PET} item={item(PET)} label={label(PET)} size={64} tipLeft />
      </div>
      <svg class="links" viewBox="0 0 300 30" preserveAspectRatio="none">
        <path d="M150 0 V14 M80 14 H220 M80 14 V30 M220 14 V30" stroke="var(--gold-dim)" stroke-width="2" fill="none" />
      </svg>
      <div class="sigils">
        {#each sigils as s (s.slot)}
          <button class="sigil" style:--el={ELEMENT[s.d?.element ?? ''] ?? 'var(--line)'} onclick={openOath} title={s.info?.desc ?? t('v2.doll.noSigil')}>
            <span class="disc">{#if s.info?.icon}<img src={asset(s.info.icon)} alt="" />{/if}</span>
            <span class="sname">
              <small>{s.slot === 'primary' ? t('common.primary') : t('common.secondary')}</small>
              {s.d?.name ?? t('v2.doll.noSigil')}
            </span>
          </button>
        {/each}
      </div>
    </div>
  </div>

  <div class="col">
    {#each RIGHT as v (v)}<ItemSlot2 sel={v} item={item(v)} label={label(v)} tipLeft />{/each}
  </div>
</section>

<style>
  .doll {
    display: grid;
    grid-template-columns: auto 1fr auto;
    gap: 18px;
    padding: 22px 26px;
    min-width: 560px;
  }
  .col {
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    gap: 12px;
  }
  .center {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: space-between;
    min-width: 300px;
  }
  .hero {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    width: 100%;
  }
  .emblem {
    position: relative;
    width: 220px;
    height: 220px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    text-align: center;
  }
  .ring {
    position: absolute;
    inset: 0;
    border-radius: 50%;
    border: 2px solid var(--gold-dim);
    background:
      radial-gradient(circle, rgba(201, 162, 74, 0.12), transparent 62%),
      repeating-conic-gradient(from 0deg, rgba(201, 162, 74, 0.18) 0 2deg, transparent 2deg 15deg);
    box-shadow: inset 0 0 40px rgba(0, 0, 0, 0.8), 0 0 30px rgba(201, 162, 74, 0.08);
  }
  .cr-label {
    position: relative;
    font-size: 12px;
  }
  .cr {
    position: relative;
    font-family: var(--font-title);
    font-size: 34px;
    color: var(--gold-bright);
    text-shadow: 0 0 14px rgba(236, 198, 107, 0.35);
    font-variant-numeric: tabular-nums;
  }
  .cr-delta {
    position: relative;
    font-family: var(--font-ui);
    font-size: 16px;
    font-variant-numeric: tabular-nums;
  }
  .weapon {
    display: flex;
    flex-direction: column;
    align-items: center;
  }
  .wrow {
    display: flex;
    align-items: flex-end;
    gap: 14px;
    margin-left: 78px;
  }
  .links {
    width: 268px;
    height: 22px;
  }
  .sigils {
    display: flex;
    gap: 16px;
  }
  .sigil {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 150px;
    padding: 4px 8px 4px 4px;
    background: rgba(0, 0, 0, 0.3);
    border: 1px solid color-mix(in srgb, var(--el) 60%, transparent);
    border-radius: 30px;
    color: var(--text);
    text-align: left;
    cursor: pointer;
  }
  .sigil:hover {
    background: color-mix(in srgb, var(--el) 12%, transparent);
  }
  .disc {
    flex: none;
    width: 40px;
    height: 40px;
    border-radius: 50%;
    border: 2px solid var(--el);
    background: #0e0d0a;
    overflow: hidden;
  }
  .disc img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .sname {
    display: flex;
    flex-direction: column;
    min-width: 0;
    font-size: 13.5px;
    line-height: 1.15;
  }
  .sname small {
    font-family: var(--font-label);
    color: var(--gold);
    font-size: 10px;
    letter-spacing: 0.12em;
    text-transform: uppercase;
  }
</style>
