<script lang="ts">
  // Oath trees (DT_SubclassTrees): one sworn oath per weapon stance, 22 nodes laid out by the points a row needs
  // (row_points) and a column. Ranks, the attack and sigil bound to the primary and secondary slots, and the
  // sigil modifier picked are edited here; the engine reads them from the build's `oaths`.
  import { asset } from '../../lib/game'
  import { t } from '../../lib/i18n.svelte'
  import { ELEMENT } from '../format2'
  import { choiceOf, learned, oathSpent, planner2, rankOf } from '../store2.svelte'
  import type { OathNode } from '../types2'

  const stances = $derived(planner2.catalog?.stances ?? [])
  const stance = $derived(planner2.oathStance ?? planner2.activeStance())
  const stanceInfo = $derived(stances.find((s) => s.stance === stance))
  const ostate = $derived(planner2.oathState(stance))
  const saved = $derived(planner2.savedOath(stance))
  const tree = $derived(planner2.oathTree(ostate?.subclass))
  const spent = $derived(oathSpent(tree, ostate))
  const savedSpent = $derived(saved?.subclass === ostate?.subclass ? oathSpent(tree, saved) : 0)
  const max = $derived((tree?.nodes ?? []).filter((n) => !n.free).reduce((s, n) => s + n.ranks, 0))
  /** Oath points the character has (oath XP buys them on a curve the engine does not read yet: often null). */
  const budget = $derived(planner2.character?.oath_points ?? null)
  const full = $derived(!!tree && spent >= max)
  const rows = $derived([...new Set((tree?.nodes ?? []).map((n) => n.row_points))].sort((a, b) => a - b))
  const cols = $derived(Math.max(4, ...(tree?.nodes ?? []).map((n) => n.column + 1)))
  const nodeAt = (row: number, col: number) => tree?.nodes.find((n) => n.row_points === row && n.column === col)
  const stanceLabel = (key: string) => t(`v2.stance.${key}`, {}, key)

  const attackName = (id: string) => planner2.catalog?.attacks.find((a) => a.id === id)?.name ?? id
  const sigil = (id: string | undefined) => (id ? planner2.catalog?.sigils.find((s) => s.id === id) : undefined)
  /** The sigil node's pick in a slot: its choice, or its only option. */
  function slotSigil(slot: string): string | undefined {
    const n = tree?.nodes.find((x) => x.kind === 'Sigil' && x.slot === slot)
    if (!n) return undefined
    return choiceOf(ostate, n.id) ?? (n.sigil_options.length === 1 ? n.sigil_options[0] : undefined)
  }
  /** Options of a choice node: attacks, sigils, or the modifiers of the slot's sigil. */
  function options(n: OathNode): { value: string; label: string; title?: string }[] {
    if (n.kind === 'Attack') return n.attack_options.map((id) => ({ value: id, label: attackName(id) }))
    if (n.kind === 'Sigil') return n.sigil_options.map((id) => ({ value: id, label: `${sigil(id)?.name ?? id} (${sigil(id)?.element ?? '?'})`, title: sigil(id)?.desc }))
    if (n.kind === 'Modifier') return (sigil(slotSigil(n.slot))?.modifiers ?? []).map((m) => ({ value: m.tag, label: m.desc || m.name || m.tag.split('.').pop()!, title: m.desc }))
    return []
  }
  const hasChoice = (n: OathNode) => n.kind === 'Modifier' || (n.kind === 'Attack' && n.attack_options.length > 1) || (n.kind === 'Sigil' && n.sigil_options.length > 0)
  /** A node is open once the tree has its row's points and the node it requires is learned. */
  const open = (n: OathNode) => !!tree && (n.free || ((spent - rankOf(ostate, n.id) >= n.row_points || n.row_points === 0) && (!n.requires || learned(tree, ostate, n.requires))))
  const edited = $derived(stance in planner2.oaths)

  let focus = $state<string | null>(null)
  const focused = $derived(tree?.nodes.find((n) => n.id === focus))
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && (planner2.view = null)} />

<div class="overlay">
  <aside class="side frame">
    <header>
      <span class="title">{t('v2.oath.title')}</span>
      <button class="btn ghost" title={t('common.close')} onclick={() => (planner2.view = null)}>✕</button>
    </header>
    <div class="stances">
      {#each stances as s (s.stance)}
        <button class="btn" class:on={s.stance === stance} class:sworn={!!planner2.oathState(s.stance)} onclick={() => (planner2.oathStance = s.stance)}>
          {stanceLabel(s.key)}{s.stance === planner2.activeStance() ? ' ⚔' : ''}
        </button>
      {/each}
    </div>
    <label class="field-row">
      {t('v2.oath.sworn')}
      <select class="field" value={ostate?.subclass ?? ''} onchange={(e) => planner2.setSubclass(stance, e.currentTarget.value)}>
        {#if !ostate}<option value="">{t('v2.oath.none')}</option>{/if}
        {#each stanceInfo?.oaths ?? [] as id (id)}<option value={id}>{planner2.oathTree(id)?.name ?? id}{saved?.subclass === id ? t('v2.oath.saved') : ''}</option>{/each}
      </select>
    </label>
    {#if tree}
      <div class="points" class:over={budget !== null ? spent > budget : savedSpent > 0 && spent > savedSpent}>
        <span class="big">{spent}</span> / {max}
        <span class="rest">{saved?.subclass === tree.id ? t('v2.oath.savedSpent', { n: savedSpent }) : t('v2.oath.notSaved')}</span>
      </div>
      <p class="budget" title={budget === null ? t('v2.oath.budgetUnknownTitle') : ''}>
        {budget === null ? t('v2.oath.budgetUnknown') : t('v2.oath.budget', { n: budget })}
      </p>
      {#if tree.icon}<img class="oicon" src={asset(tree.icon)} alt="" />{/if}
      <p class="theme">{tree.theme}</p>
      <p class="fantasy">{tree.fantasy}</p>
      <label class="field-row" title={t('v2.oath.masteryTitle')}>
        {t('v2.oath.mastery')}
        <input class="field num" type="number" min="0" step="1" value={planner2.situation.oath_mastery} onchange={(e) => (planner2.situation = { ...planner2.situation, oath_mastery: Math.max(0, Math.round(+e.currentTarget.value || 0)) })} />
      </label>
      {#if !full && planner2.situation.oath_mastery > 0}<p class="warn">{t('v2.oath.masteryIgnored')}</p>{/if}
      <div class="actions">
        <button class="btn" disabled={!edited} onclick={() => planner2.resetOath(stance)}>{t('v2.oath.reset')}</button>
        {#if stance !== planner2.activeStance()}<button class="btn" onclick={() => (planner2.stance = stance)}>{t('v2.oath.play')}</button>{/if}
      </div>
      {#if focused}
        <div class="detail">
          <div class="dname">{focused.name}</div>
          <div class="dtext">{focused.text}</div>
          {#if focused.cap}<div class="cap">{t('v2.oath.cap', { text: focused.cap })}</div>{/if}
          {#if focused.requires}<div class="req">{t('v2.oath.requires', { node: tree.nodes.find((n) => n.id.toLowerCase() === focused.requires?.toLowerCase())?.name ?? focused.requires })}</div>{/if}
        </div>
      {/if}
      <p class="fine">{t('v2.oath.fine')}</p>
    {:else}
      <p class="fine">{t('v2.oath.pick')}</p>
    {/if}
  </aside>

  <div class="board scroll" style:--bg={tree?.background ? `url('${asset(tree.background)}')` : 'none'}>
    {#if tree}
      <div class="grid" style:grid-template-columns="64px repeat({cols}, minmax(170px, 1fr))">
        {#each rows as row (row)}
          <div class="rowgate" class:reached={spent >= row}>{row}</div>
          {#each Array.from({ length: cols }, (_, c) => c) as c (c)}
            {@const n = nodeAt(row, c)}
            {#if n}
              {@const r = rankOf(ostate, n.id)}
              {@const ok = open(n)}
              {@const isLearned = learned(tree, ostate, n.id)}
              {@const choice = choiceOf(ostate, n.id)}
              {@const sg = n.kind === 'Sigil' ? sigil(choice ?? (n.sigil_options.length === 1 ? n.sigil_options[0] : undefined)) : undefined}
              <div
                class="node {n.kind.toLowerCase()}"
                class:learned={isLearned}
                class:locked={!ok && !isLearned}
                class:focus={focus === n.id}
                style:--el={sg ? (ELEMENT[sg.element] ?? 'var(--gold)') : 'var(--gold-dim)'}
                role="button"
                tabindex="-1"
                onmouseenter={() => (focus = n.id)}
              >
                <div class="nhead">
                  {#if n.icon || sg?.icon}<img src={asset(sg?.icon ?? n.icon)} alt="" />{/if}
                  <span class="nname">{n.name}<small>{t(`v2.oath.kind.${n.kind}`, {}, n.kind)}{n.slot !== 'None' ? ` · ${n.slot === 'Primary' ? t('common.primary') : t('common.secondary')}` : ''}</small></span>
                </div>
                {#if n.free}
                  <div class="ranks"><span class="free">{t('v2.oath.free')}</span></div>
                {:else}
                  <div class="ranks">
                    <button class="btn ghost pm" disabled={r <= 0} onclick={() => planner2.setRank(stance, n.id, r - 1)}>−</button>
                    <span class="pips">{#each Array.from({ length: n.ranks }, (_, i) => i) as i (i)}<span class="pip" class:on={i < r}></span>{/each}</span>
                    <span class="rk">{r}/{n.ranks}</span>
                    <button class="btn ghost pm" disabled={r >= n.ranks || !ok} title={ok ? '' : t('v2.oath.locked', { n: n.row_points })} onclick={() => planner2.setRank(stance, n.id, r + 1)}>+</button>
                  </div>
                {/if}
                {#if hasChoice(n)}
                  {@const opts = options(n)}
                  <select class="field pick" value={choice ?? ''} onchange={(e) => planner2.setChoice(stance, n.id, e.currentTarget.value || null)}>
                    <option value="">{opts.length ? t('v2.oath.choose') : t('v2.oath.noOption')}</option>
                    {#each opts as o (o.value)}<option value={o.value} title={o.title}>{o.label}</option>{/each}
                  </select>
                {:else if n.kind === 'Attack' && n.attack_options.length === 1}
                  <div class="fixed">{attackName(n.attack_options[0])}</div>
                {/if}
                <div class="ntext">{n.text}</div>
              </div>
            {:else}
              <div class="hole"></div>
            {/if}
          {/each}
        {/each}
      </div>
    {:else}
      <p class="empty">{t('v2.oath.pick')}</p>
    {/if}
  </div>
</div>

<style>
  .overlay {
    position: fixed;
    inset: 0;
    z-index: 600;
    display: grid;
    grid-template-columns: 330px minmax(0, 1fr);
    background: radial-gradient(ellipse at center, #1a1712 0%, #0a0907 75%);
  }
  .side {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 12px;
    min-height: 0;
    overflow-y: auto;
    background: var(--panel);
  }
  header {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  header .title {
    font-size: 19px;
  }
  .stances {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .stances .btn {
    padding: 3px 8px;
    opacity: 0.55;
    font-size: 13px;
  }
  .stances .btn.sworn {
    opacity: 0.85;
  }
  .stances .btn.on {
    opacity: 1;
    border-color: var(--gold-bright);
  }
  .field-row {
    display: flex;
    align-items: center;
    gap: 8px;
    font-family: var(--font-ui);
    font-size: 13px;
    color: var(--text-dim);
  }
  .field-row select {
    flex: 1;
    min-width: 0;
  }
  .num {
    width: 70px;
  }
  .points {
    font-family: var(--font-ui);
    color: var(--text-dim);
  }
  .points .big {
    font-family: var(--font-title);
    font-size: 26px;
    color: var(--gold-bright);
  }
  .points .rest {
    margin-left: 8px;
    font-size: 12.5px;
  }
  .budget {
    margin: 0;
    font-family: var(--font-ui);
    font-size: 12px;
    color: var(--text-faint);
  }
  .points.over .big {
    color: var(--bad);
  }
  .oicon {
    width: 72px;
    height: 72px;
    align-self: center;
  }
  .theme {
    margin: 0;
    font-family: var(--font-title);
    color: var(--gold);
    font-size: 15px;
  }
  .fantasy {
    margin: 0;
    font-size: 13px;
    color: var(--text-dim);
  }
  .warn {
    margin: 0;
    font-family: var(--font-ui);
    font-size: 12px;
    color: var(--bad);
  }
  .actions {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .detail {
    border: 1px solid var(--gold-dim);
    background: rgba(201, 162, 74, 0.06);
    padding: 8px 10px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .dname {
    font-family: var(--font-title);
    color: var(--gold-bright);
    font-size: 16px;
  }
  .dtext {
    font-size: 13.5px;
  }
  .cap,
  .req {
    font-family: var(--font-ui);
    font-size: 12px;
    color: var(--text-dim);
    font-style: italic;
  }
  .fine,
  .empty {
    font-family: var(--font-ui);
    font-size: 12px;
    color: var(--text-faint);
    margin: 4px 0;
  }
  .board {
    min-height: 0;
    padding: 18px;
    background:
      linear-gradient(rgba(10, 9, 7, 0.82), rgba(10, 9, 7, 0.82)),
      var(--bg) center / cover no-repeat;
  }
  .grid {
    display: grid;
    gap: 10px;
    align-items: stretch;
  }
  .rowgate {
    display: flex;
    align-items: center;
    justify-content: center;
    font-family: var(--font-title);
    font-size: 20px;
    color: var(--text-faint);
    border-right: 2px solid var(--line);
  }
  .rowgate.reached {
    color: var(--gold-bright);
    border-right-color: var(--gold);
  }
  .hole {
    min-height: 40px;
  }
  .node {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 8px 9px;
    background: rgba(22, 20, 15, 0.92);
    border: 1px solid var(--line);
    border-left: 3px solid var(--el);
  }
  .node.notable,
  .node.capstone {
    background: rgba(40, 32, 18, 0.94);
  }
  .node.capstone {
    border-color: var(--gold);
  }
  .node.learned {
    border-color: var(--gold-dim);
    box-shadow: inset 0 0 0 1px rgba(236, 198, 107, 0.25);
  }
  .node.locked {
    opacity: 0.5;
  }
  .node.focus {
    border-color: var(--gold-bright);
  }
  .nhead {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .nhead img {
    width: 34px;
    height: 34px;
    border-radius: 50%;
    border: 1px solid var(--el);
  }
  .nname {
    display: flex;
    flex-direction: column;
    font-family: var(--font-title);
    color: var(--gold-bright);
    font-size: 15px;
    line-height: 1.15;
  }
  .nname small {
    font-family: var(--font-ui);
    font-size: 11px;
    color: var(--text-dim);
  }
  .ranks {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .pm {
    padding: 0 8px;
    font-size: 16px;
  }
  .pips {
    display: flex;
    gap: 3px;
  }
  .pip {
    width: 9px;
    height: 9px;
    border-radius: 50%;
    border: 1px solid var(--gold-dim);
  }
  .pip.on {
    background: var(--gold-bright);
  }
  .rk {
    font-family: var(--font-ui);
    font-size: 12px;
    color: var(--text-dim);
  }
  .free {
    font-family: var(--font-ui);
    font-size: 12px;
    color: var(--good);
  }
  .pick {
    width: 100%;
    font-size: 12.5px;
    padding: 2px 4px;
  }
  .fixed {
    font-family: var(--font-ui);
    font-size: 12.5px;
    color: var(--gold);
  }
  .ntext {
    font-size: 12.5px;
    color: var(--text-dim);
    line-height: 1.3;
  }
</style>
