<script lang="ts">
  // Equipment slot of the v2 paperdoll: like the v1 ItemSlot, without the rarity textures the new build dropped.
  import { asset } from '../../lib/game'
  import { rarityName, t } from '../../lib/i18n.svelte'
  import { formatValue2, rarityColor } from '../format2'
  import { planner2, type Selection } from '../store2.svelte'
  import type { ItemView2 } from '../types2'

  let { sel, item, size = 84, tipLeft = false, label }: { sel: Selection; item: ItemView2 | null; size?: number; tipLeft?: boolean; label?: string } = $props()

  const tried = $derived(planner2.tried[String(sel)])
  const swapped = $derived(sel === 'weapon' && planner2.weaponRow ? planner2.catalog?.weapons.find((w) => w.row === planner2.weaponRow) : undefined)
  const rarity = $derived(tried?.rarity ?? item?.rarity ?? 0)
  const tier = $derived(tried?.tier ?? item?.tier ?? 0)
  const frame = $derived(item?.row ? rarityColor(rarity) : 'var(--line)')
  const icon = $derived(tried?.icon ?? swapped?.icon ?? item?.icon)
  const name = $derived(tried?.name ?? swapped?.name ?? item?.name ?? '')
  const selected = $derived(planner2.selected === sel)
  const edited = $derived(planner2.isEdited(sel))
  const edit = $derived(planner2.itemEdit(sel))
  const runes = $derived((edit.sockets ?? []).length)
  const info = (tag: string) => planner2.catalog?.attributes[tag]
  let hover = $state(false)
</script>

<button
  class="slot"
  class:selected
  class:empty={!item?.row}
  style:--size="{size}px"
  style:--frame={frame}
  onclick={() => (planner2.selected = selected ? null : sel)}
  onmouseenter={() => (hover = true)}
  onmouseleave={() => (hover = false)}
>
  {#if item?.row}
    {#if icon}<img class="icon" src={asset(icon)} alt={name} />{:else}<span class="noicon">{name}</span>{/if}
    {#if tier > 0}<span class="lv">LV.{tier}</span>{/if}
    {#if edited}<span class="edited" title={t('item.edited')}>✦</span>{/if}
    {#if runes}<span class="runes" title={t('v2.item.sockets')}>{'◆'.repeat(Math.min(runes, 4))}</span>{/if}
  {:else}
    <span class="sil">{label ?? ''}</span>
  {/if}

  {#if hover && item?.row}
    <div class="tip parchment" class:left={tipLeft}>
      <div class="tip-name" style:color={frame}>{name}</div>
      <div class="tip-sub">{label ? `${label} · ` : ''}{rarityName(rarity)}{tier ? ` · ${t('item.level', { n: tier })}` : ''}</div>
      <hr />
      {#each edit.attributes as a, i (i)}
        <div class="tip-row">
          <span>{info(a.tag)?.name || a.tag.split('.').pop()}</span>
          <span class="v">{formatValue2(a.value, info(a.tag))}</span>
        </div>
      {/each}
      {#if edit.monogram}<div class="tip-mod">{info(edit.monogram)?.desc || info(edit.monogram)?.name || edit.monogram.split('.').pop()}</div>{/if}
    </div>
  {/if}
</button>
<style>
  .slot {
    position: relative;
    width: var(--size);
    height: var(--size);
    padding: 0;
    border: 3px solid var(--frame);
    background: radial-gradient(circle at 50% 35%, color-mix(in srgb, var(--frame) 30%, #1a1712), #0e0d0a 75%);
    cursor: pointer;
    box-shadow: inset 0 0 12px rgba(0, 0, 0, 0.8), 0 0 0 1px #000;
    transition: transform 0.08s ease, box-shadow 0.15s ease;
  }
  .slot:hover {
    transform: translateY(-1px);
    box-shadow: inset 0 0 12px rgba(0, 0, 0, 0.6), 0 0 10px color-mix(in srgb, var(--frame) 60%, transparent);
    z-index: 5;
  }
  .slot.selected {
    outline: 2px solid var(--gold-bright);
    outline-offset: 2px;
    box-shadow: 0 0 18px rgba(236, 198, 107, 0.55);
  }
  .slot.empty {
    border-color: var(--line);
    background: radial-gradient(circle, #23201a, #12100c);
  }
  .icon {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: contain;
    padding: 4%;
    pointer-events: none;
  }
  .noicon,
  .sil {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 6px;
    font-family: var(--font-ui);
    font-size: calc(var(--size) * 0.13);
    line-height: 1.1;
    color: var(--text-dim);
    overflow: hidden;
    pointer-events: none;
  }
  .sil {
    opacity: 0.4;
    text-transform: uppercase;
    letter-spacing: 0.05em;
  }
  .lv {
    position: absolute;
    top: 2px;
    left: 4px;
    font-family: var(--font-label);
    font-size: calc(var(--size) * 0.17);
    color: #f3e3b3;
    text-shadow: 0 0 3px #000, 0 1px 2px #000;
    pointer-events: none;
  }
  .edited {
    position: absolute;
    right: 3px;
    bottom: 1px;
    color: var(--gold-bright);
    text-shadow: 0 0 4px #000;
    font-size: 15px;
  }
  .runes {
    position: absolute;
    left: 3px;
    bottom: 1px;
    font-size: calc(var(--size) * 0.13);
    color: #8fc8ff;
    text-shadow: 0 0 3px #000;
    pointer-events: none;
  }
  .tip {
    position: absolute;
    left: calc(100% + 10px);
    top: 0;
    width: 290px;
    padding: 10px 12px;
    text-align: left;
    z-index: 50;
    pointer-events: none;
  }
  .tip.left {
    left: auto;
    right: calc(100% + 10px);
  }
  .tip-name {
    font-family: var(--font-title);
    font-size: 18px;
    font-weight: 700;
    filter: brightness(0.6) saturate(1.4);
  }
  .tip-sub {
    font-size: 13px;
    opacity: 0.75;
  }
  hr {
    border: none;
    border-top: 1px solid rgba(90, 60, 30, 0.35);
    margin: 6px 0;
  }
  .tip-row {
    display: flex;
    justify-content: space-between;
    gap: 10px;
    font-size: 14px;
  }
  .tip-row .v {
    font-variant-numeric: tabular-nums;
    font-weight: 600;
  }
  .tip-mod {
    margin-top: 5px;
    font-size: 13px;
    font-style: italic;
    color: #6b2a7a;
  }
</style>
