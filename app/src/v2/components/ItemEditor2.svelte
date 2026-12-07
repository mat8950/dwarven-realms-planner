<script lang="ts">
  // Editor of the selected item, oath generation: lines (affixes), rune sockets and the oathword they spell,
  // monogram. Rarity and tier are shown; the tier sets the roll a new line gets.
  import { asset } from '../../lib/game'
  import { rarityName, slotName, t } from '../../lib/i18n.svelte'
  import ImpactBadge from '../../components/ImpactBadge.svelte'
  import { ELEMENT, formatValue2, fromDisplay2, isPercent, rarityColor, toDisplay2 } from '../format2'
  import { planner2 } from '../store2.svelte'

  const sel = $derived(planner2.selected)
  const item = $derived(planner2.item(sel))
  const edit = $derived(planner2.itemEdit(sel))
  const tried = $derived(planner2.tried[String(sel)])
  const swapped = $derived(sel === 'weapon' && planner2.weaponRow ? planner2.catalog?.weapons.find((w) => w.row === planner2.weaponRow) : undefined)
  const name = $derived(tried?.name ?? swapped?.name ?? item?.name ?? '')
  const icon = $derived(tried?.icon ?? swapped?.icon ?? item?.icon)
  const rarity = $derived(tried?.rarity ?? item?.rarity ?? 0)
  const info = (tag: string) => planner2.catalog?.attributes[tag]
  const slotLabel = $derived(sel === 'weapon' ? t('slot.weapon') : slotName(planner2.catalog?.slots.find((s) => s.slot === sel)?.key ?? ''))
  const objective = $derived(planner2.objectiveLabel())

  // Tier of new lines: the item's own, changeable (a line rolls value + per level x item level).
  let tier = $state(0)
  $effect(() => {
    tier = tried?.tier ?? item?.tier ?? 0
  })

  let adding = $state(false)
  let search = $state('')
  const norm = (s: string) => s.normalize('NFD').replace(/\p{Diacritic}/gu, '').toLowerCase()
  const affixChoices = $derived.by(() => {
    const q = norm(search.trim())
    return [...planner2.rollableTags]
      .map((tag) => ({ tag, name: info(tag)?.name || tag.split('.').pop() || tag, value: planner2.roll(tag, tier) ?? 0 }))
      .filter((c) => !q || norm(c.name).includes(q))
      .sort((a, b) => (planner2.impact(b.tag) ?? -1) - (planner2.impact(a.tag) ?? -1) || a.name.localeCompare(b.name))
  })

  // Weapon swap: another DT_Items row, the lines stay.
  let swapping = $state(false)
  let wsearch = $state('')
  const weaponChoices = $derived.by(() => {
    const q = norm(wsearch.trim())
    return (planner2.catalog?.weapons ?? []).filter((w) => !q || norm(w.name).includes(q)).slice(0, 60)
  })
  const stanceName = (s: number) => t(`v2.stance.${planner2.catalog?.stances.find((x) => x.stance === s)?.key}`, {}, String(s))

  // Runes: sockets of weapons, chests and gloves (oathwords are written for those).
  const wordSlot = $derived(sel === 'weapon' ? 'Weapon' : sel === 1 ? 'Chest' : sel === 3 ? 'Gloves' : null)
  const sockets = $derived(edit.sockets ?? [])
  const canSocket = $derived(wordSlot !== null || sockets.length > 0)
  const rune = (row: string | null) => (row ? planner2.catalog?.runes.find((r) => r.row === row) : undefined)
  const runeBands = $derived([...new Set((planner2.catalog?.runes ?? []).map((r) => r.band))])
  const placed = $derived(sockets.filter((s): s is string => !!s))
  /** Oathword the socketed runes spell, in order. */
  const word = $derived((planner2.catalog?.oathwords ?? []).find((o) => o.slot === wordSlot && o.runes.length > 0 && o.runes.length === placed.length && o.runes.every((r, i) => r === placed[i])))
  /** Oathwords of this slot still reachable from the runes placed (prefix). */
  const reachable = $derived((planner2.catalog?.oathwords ?? []).filter((o) => o.slot === wordSlot && o.runes.length > placed.length && placed.every((r, i) => o.runes[i] === r)))
  /** Two runes side by side form a word; the save lists the ones found. */
  const pairs = $derived(placed.slice(1).map((r, i) => ({ key: `${wordSlot}/${placed[i]}+${r}`, a: placed[i], b: r })))
  const found = $derived(new Set(planner2.character?.found_rune_words ?? []))

  const monograms = $derived((planner2.catalog?.modifiers ?? []).filter((m) => (sel === 'weapon' ? m.weapon : typeof sel === 'number' && m.slots.includes(sel))))
  const mono = $derived(edit.monogram ? (planner2.catalog?.modifiers.find((m) => m.tag === edit.monogram) ?? null) : null)

  function onNumber(e: Event, cur: number, set: (v: number) => void) {
    const v = parseFloat((e.currentTarget as HTMLInputElement).value)
    if (Number.isFinite(v) && v !== cur) set(v)
  }
</script>

<section class="editor frame">
  {#if sel !== null && item}
    <header>
      <div class="ico" style:--frame={rarityColor(rarity)}>{#if icon}<img src={asset(icon)} alt="" />{/if}</div>
      <div class="head">
        <div class="iname" style:color={rarityColor(rarity)}>{name}</div>
        <div class="sub">
          {slotLabel} · {rarityName(rarity)}
          · <label class="tier" title={t('v2.item.tierTitle')}>{t('v2.item.tier')} <input class="field num small" type="number" min="0" step="1" bind:value={tier} /></label>
          {#if item.temper}· {t('v2.item.temper', { n: item.temper })}{/if}
          {#if item.hearts}· ♥{item.hearts}{/if}
        </div>
      </div>
      {#if sel === 'weapon'}<button class="btn ghost" onclick={() => (swapping = !swapping)}>{t('editor.swapWeapon')}</button>{/if}
    </header>

    <div class="body scroll">
      {#if swapping && sel === 'weapon'}
        <div class="picker">
          <input class="field" placeholder={t('editor.searchWeapon')} bind:value={wsearch} />
          <div class="choices scroll">
            {#each weaponChoices as w (w.row)}
              <button class="choice" class:cur={(planner2.weaponRow ?? item.row) === w.row} onclick={() => ((planner2.weaponRow = w.row === item.row ? null : w.row), (swapping = false))}>
                {#if w.icon}<img src={asset(w.icon)} alt="" />{/if}
                <span>{w.name}</span>
                <span class="hint">{stanceName(w.stance)}</span>
              </button>
            {/each}
          </div>
          <p class="hint">{t('editor.swapNote')}</p>
        </div>
      {/if}

      <h3 class="label">{t('editor.affixes')} <span class="count">{edit.attributes.length}</span></h3>
      {#each edit.attributes as a, k (k)}
        {@const i = info(a.tag)}
        <div class="affix">
          {#if i?.icon}<img src={asset(i.icon)} alt="" />{:else}<span class="noicon"></span>{/if}
          <span class="aname" title={a.tag}>{i?.name || a.tag.split('.').pop()}{#if item.lucky.includes(a.tag)}<em class="lucky" title={t('v2.item.luckyTitle')}>★</em>{/if}</span>
          <ImpactBadge value={planner2.impact(a.tag)} title={t('v2.item.rollGain', { obj: objective })} />
          <input class="field num" type="number" step="any" value={+toDisplay2(a.value, i).toFixed(3)} onchange={(e) => onNumber(e, +toDisplay2(a.value, i).toFixed(3), (v) => planner2.setValue(sel, k, fromDisplay2(v, i)))} />
          <span class="unit">{isPercent(i) ? '%' : ''}</span>
          <button class="btn ghost x" title={t('common.remove')} onclick={() => planner2.removeAttr(sel, k)}>✕</button>
        </div>
      {/each}
      {#if adding}
        <div class="picker">
          <!-- svelte-ignore a11y_autofocus -->
          <input class="field" placeholder={t('editor.searchAffix', { obj: objective })} bind:value={search} autofocus />
          <div class="choices scroll">
            {#each affixChoices as c (c.tag)}
              <button class="choice" onclick={() => (planner2.addAttr(sel, c.tag, c.value), (adding = false), (search = ''))}>
                {#if info(c.tag)?.icon}<img src={asset(info(c.tag)?.icon)} alt="" />{/if}
                <span>{c.name}</span>
                <ImpactBadge value={planner2.impact(c.tag)} title={t('v2.item.rollGain', { obj: objective })} />
                <span class="hint">{formatValue2(c.value, info(c.tag))}</span>
              </button>
            {/each}
          </div>
          <button class="btn ghost" onclick={() => (adding = false)}>{t('editor.closeList')}</button>
        </div>
      {:else}
        <button class="btn add" onclick={() => (adding = true)}>{t('editor.addAffix')}</button>
      {/if}

      {#if canSocket}
        <h3 class="label">{t('v2.item.sockets')} <span class="count">{sockets.length}</span></h3>
        <div class="sockets">
          {#each sockets as s, k (k)}
            {@const r = rune(s)}
            <label class="socket" style:--el={ELEMENT[r?.element ?? ''] ?? 'var(--line)'} title={r ? `${r.name} · ${r.band}` : t('v2.item.emptySocket')}>
              <span class="gem">{#if r?.icon}<img src={asset(r.icon)} alt="" />{/if}</span>
              <select class="field" value={s ?? ''} onchange={(e) => planner2.setSocket(sel, k, e.currentTarget.value || null)}>
                <option value="">{t('v2.item.emptySocket')}</option>
                {#each runeBands as band (band)}
                  <optgroup label={band}>
                    {#each (planner2.catalog?.runes ?? []).filter((x) => x.band === band) as x (x.row)}<option value={x.row}>{x.name}</option>{/each}
                  </optgroup>
                {/each}
              </select>
            </label>
          {/each}
          <div class="sock-ctl">
            <button class="btn ghost" disabled={sockets.length >= 4} onclick={() => planner2.setSocketCount(sel, sockets.length + 1)} title={t('v2.item.addSocket')}>＋</button>
            <button class="btn ghost" disabled={!sockets.length} onclick={() => planner2.setSocketCount(sel, sockets.length - 1)} title={t('v2.item.removeSocket')}>－</button>
          </div>
        </div>
        {#if word}
          <div class="word"><span class="wname">{word.name}</span><span class="wtext">{word.rule_text}</span></div>
        {:else if placed.length && reachable.length}
          <p class="hint">{t('v2.item.wordsReachable', { list: reachable.map((o) => `${o.name} (${o.runes.map((r) => rune(r)?.name ?? r).join(' · ')})`).join(', ') })}</p>
        {/if}
        {#if pairs.length}
          <div class="pairs">
            <!-- Keyed by position: the same pair can appear twice (Ember, Ember, Ember). -->
            {#each pairs as p, k (k)}
              <span class="pair" class:found={found.has(p.key)} title={found.has(p.key) ? t('v2.item.pairFound') : t('v2.item.pairNew')}>{rune(p.a)?.name ?? p.a} + {rune(p.b)?.name ?? p.b}</span>
            {/each}
          </div>
        {/if}
        <p class="fine">{t('v2.item.runesNote')}</p>
      {/if}

      <h3 class="label">{t('v2.item.monogram')}</h3>
      <select class="field wide" value={edit.monogram ?? ''} onchange={(e) => planner2.setMonogram(sel, e.currentTarget.value || null)}>
        <option value="">{t('v2.item.noMonogram')}</option>
        {#if edit.monogram && !monograms.some((m) => m.tag === edit.monogram)}<option value={edit.monogram}>{info(edit.monogram)?.name || edit.monogram.split('.').pop()}</option>{/if}
        {#each monograms as m (m.tag)}<option value={m.tag}>{m.name || m.tag.split('.').pop()}</option>{/each}
      </select>
      {#if mono?.desc || (edit.monogram && info(edit.monogram)?.desc)}<p class="mtext">{mono?.desc || info(edit.monogram ?? '')?.desc}</p>{/if}
    </div>

    <footer>
      <button class="btn" disabled={!planner2.isEdited(sel)} onclick={() => planner2.resetItem(sel)}>{t('editor.resetItem')}</button>
    </footer>
  {:else}
    <div class="empty">
      <div class="title">{t('editor.emptyTitle')}</div>
      <p>{t('v2.item.emptyText')}</p>
    </div>
  {/if}
</section>

<style>
  .editor {
    display: flex;
    flex-direction: column;
    min-height: 0;
    padding: 14px 16px;
  }
  header {
    display: flex;
    gap: 12px;
    align-items: center;
    padding-bottom: 10px;
    border-bottom: 1px solid var(--line);
  }
  .ico {
    flex: none;
    width: 64px;
    height: 64px;
    border: 3px solid var(--frame);
    background: radial-gradient(circle at 50% 35%, color-mix(in srgb, var(--frame) 30%, #1a1712), #0e0d0a 75%);
  }
  .ico img {
    width: 100%;
    height: 100%;
    object-fit: contain;
  }
  .head {
    flex: 1;
    min-width: 0;
  }
  .iname {
    font-family: var(--font-title);
    font-size: 20px;
    font-weight: 700;
  }
  .sub {
    font-family: var(--font-ui);
    font-size: 13px;
    color: var(--text-dim);
  }
  .tier {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  .body {
    flex: 1;
    min-height: 0;
    padding: 4px 6px 8px 0;
  }
  h3 {
    font-size: 13px;
    margin: 14px 0 6px;
  }
  .count {
    color: var(--text-faint);
    margin-left: 4px;
  }
  .affix {
    display: grid;
    grid-template-columns: 22px minmax(0, 1fr) auto 100px 14px 28px;
    gap: 6px;
    align-items: center;
    padding: 2px 0;
  }
  .affix img,
  .noicon {
    width: 22px;
    height: 22px;
    border-radius: 50%;
  }
  .aname {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .lucky {
    font-style: normal;
    color: var(--gold-bright);
    margin-left: 4px;
  }
  .num {
    width: 100%;
    text-align: right;
  }
  .num.small {
    width: 54px;
    padding: 1px 4px;
  }
  .unit {
    font-family: var(--font-ui);
    color: var(--text-dim);
  }
  .x {
    padding: 2px 6px;
  }
  .add {
    margin-top: 6px;
  }
  .picker {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin: 6px 0;
  }
  .choices {
    max-height: 260px;
    border: 1px solid var(--line);
  }
  .choice {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    padding: 3px 8px;
    background: none;
    border: none;
    border-left: 2px solid transparent;
    color: var(--text);
    text-align: left;
    cursor: pointer;
  }
  .choice:hover {
    background: rgba(201, 162, 74, 0.08);
  }
  .choice.cur {
    border-left-color: var(--gold);
  }
  .choice img {
    width: 22px;
    height: 22px;
    border-radius: 50%;
  }
  .choice span:nth-of-type(1) {
    flex: 1;
  }
  .hint,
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
  .sockets {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
  }
  .socket {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 3px 6px 3px 3px;
    border: 1px solid color-mix(in srgb, var(--el) 50%, var(--line));
    border-radius: 18px;
    background: rgba(0, 0, 0, 0.25);
  }
  .socket select {
    max-width: 130px;
    padding: 2px 4px;
  }
  .gem {
    width: 28px;
    height: 28px;
    border-radius: 50%;
    border: 2px solid var(--el);
    background: #0e0d0a;
    overflow: hidden;
  }
  .gem img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .sock-ctl {
    display: flex;
    gap: 2px;
  }
  .word {
    margin-top: 8px;
    padding: 6px 10px;
    border: 1px solid var(--gold);
    background: rgba(201, 162, 74, 0.1);
    display: flex;
    flex-direction: column;
  }
  .wname {
    font-family: var(--font-title);
    color: var(--gold-bright);
    font-size: 16px;
  }
  .wtext {
    font-size: 13.5px;
  }
  .pairs {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 6px;
  }
  .pair {
    font-family: var(--font-ui);
    font-size: 12px;
    padding: 1px 8px;
    border: 1px dashed var(--line);
    border-radius: 10px;
    color: var(--text-dim);
  }
  .pair.found {
    border-style: solid;
    border-color: var(--gold-dim);
    color: var(--gold);
  }
  .wide {
    width: 100%;
  }
  .mtext {
    font-size: 13.5px;
    font-style: italic;
    color: #d3a8e0;
    margin: 6px 0;
  }
  footer {
    padding-top: 8px;
    border-top: 1px solid var(--line);
  }
  .empty {
    margin: auto;
    text-align: center;
    color: var(--text-dim);
    max-width: 320px;
  }
</style>
