<script lang="ts">
  // Account progression of the oath generation: rupture cards held (DT_RuptureCards: Common/Rare sets of 4,
  // Lord cards, unlimited Marks), the elven Great Tree (DT_ElvenTreeNodes ranks per branch, with the flowers
  // planted) and the flat characteristics. Each "+1" shows its gain on the objective.
  import { asset } from '../../lib/game'
  import { t } from '../../lib/i18n.svelte'
  import ImpactBadge from '../../components/ImpactBadge.svelte'
  import { ELEMENT, formatValue2 } from '../format2'
  import { CHARACTERISTICS, planner2, probeKey, type ProgressTab } from '../store2.svelte'
  import type { SigilAnswerRow } from '../types2'

  const tab = $derived(planner2.progressTab)
  const c = $derived(planner2.catalog)
  const ch = $derived(planner2.character)
  const info = (tag: string) => c?.attributes[tag]
  const bonusText = (b: [string, number][], scale = 1) => b.map(([tg, v]) => `${formatValue2(v * scale, info(tg))} ${info(tg)?.name || tg.split('.').pop()}`).join(' · ')
  const obj = $derived(planner2.objectiveLabel())

  const KINDS = ['Common', 'Rare', 'Lord', 'Mark']
  const cardsOf = (kind: string) => (c?.cards ?? []).filter((x) => x.kind === kind)
  const unlimited = (max: number) => max <= 0 || max >= 1000
  const cardsEdited = $derived(planner2.cards !== null)

  let branch = $state<string | null>(null)
  const branches = $derived(c?.elven_tree ?? [])
  const curBranch = $derived(branches.find((b) => b.key === branch) ?? branches[0])
  /** Points a branch costs (each rank costs its node's `points`), edited or as saved. */
  const branchPoints = (key: string, saved = false) =>
    (branches.find((b) => b.key === key)?.nodes ?? []).reduce((s, n) => s + (n.points ?? 1) * (saved ? (ch?.elven_nodes[n.row] ?? 0) : planner2.elvenRank(n.row)), 0)

  const charTotal = $derived(CHARACTERISTICS.reduce((s, tag) => s + planner2.charPoints(tag), 0))
  const charSaved = $derived(CHARACTERISTICS.reduce((s, tag) => s + (ch?.characteristics[tag] ?? 0), 0))

  // Sigil trees (DT_SigilTrees, build 27112094+): read-only. Sigils with kills in the save come first.
  const sigilTrees = $derived(
    [...(c?.sigil_trees ?? [])].sort((a, b) => (ch?.sigil_kills[b.sigil] ?? 0) - (ch?.sigil_kills[a.sigil] ?? 0) || sigilName(a.sigil).localeCompare(sigilName(b.sigil))),
  )
  const sigilOf = (id: string) => c?.sigils.find((s) => s.id === id)
  const sigilName = (id: string) => sigilOf(id)?.name || id
  /** The save names answers by id or tag (`SigilTreeState.answers`, raw JSON). */
  const answered = (sigil: string, a: SigilAnswerRow) =>
    (ch?.sigil_trees[sigil]?.answers ?? []).some((x) => JSON.stringify(x).toLowerCase().includes(`"${a.id.toLowerCase()}"`) || JSON.stringify(x).includes(`"${a.tag}"`))

  const setTab = (x: ProgressTab) => (planner2.progressTab = x)
  const charGain = (tag: string) => planner2.gainOf(planner2.viewImpacts[probeKey(tag, 1)])
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && (planner2.view = null)} />

<div class="overlay">
  <div class="panel frame">
    <header>
      <span class="title">{t('v2.progress.title')}</span>
      <div class="tabs">
        <button class="tab" class:on={tab === 'cards'} onclick={() => setTab('cards')}>{t('v2.progress.cards')}</button>
        <button class="tab" class:on={tab === 'elven'} onclick={() => setTab('elven')}>{t('v2.progress.elven')}</button>
        <button class="tab" class:on={tab === 'characteristics'} onclick={() => setTab('characteristics')}>{t('v2.progress.characteristics')}</button>
        {#if sigilTrees.length}<button class="tab" class:on={tab === 'sigils'} onclick={() => setTab('sigils')}>{t('v2.progress.sigilTrees')}</button>{/if}
      </div>
      {#if planner2.viewAnalyzing}<span class="spin" title={t('common.analyzing')}>◌</span>{/if}
      <span class="spacer"></span>
      <button class="btn" onclick={() => (planner2.view = null)}>{t('common.close')}</button>
    </header>
    <p class="hint">{t('v2.progress.gainHint', { obj })}</p>

    <div class="body scroll">
      {#if tab === 'cards'}
        <div class="bar">
          <button class="btn" disabled={!cardsEdited} onclick={() => (planner2.cards = null)}>{t('v2.progress.backToSave')}</button>
          {#if ch?.rolled_cards.length}<span class="hint">{t('v2.progress.rolled', { list: ch.rolled_cards.map((id) => c?.cards.find((x) => x.id === id)?.name ?? id).join(', ') })}</span>{/if}
        </div>
        {#each KINDS as kind (kind)}
          {#if cardsOf(kind).length}
            <h3 class="label">{t(`v2.cardKind.${kind}`, {}, kind)}</h3>
            <div class="cards">
              {#each cardsOf(kind) as card (card.id)}
                {@const n = planner2.cardCount(card.id)}
                {@const full = !unlimited(card.max) && n >= card.max}
                <div class="card {kind.toLowerCase()}" class:held={n > 0} class:full>
                  <div class="chead">
                    {#if card.icon}<img src={asset(card.icon)} alt="" />{/if}
                    <span class="cname">{card.name}</span>
                    <ImpactBadge value={unlimited(card.max) || n < card.max ? planner2.bonusGain(card.bonuses) : undefined} title={t('v2.progress.cardGain', { obj })} />
                  </div>
                  <div class="cdesc">{card.desc}</div>
                  {#if card.bonuses.length}<div class="cbonus">{bonusText(card.bonuses)}{#if card.complete.length} · <em>{t('v2.progress.set', { text: bonusText(card.complete) })}</em>{/if}</div>{/if}
                  <div class="count">
                    <button class="btn ghost pm" disabled={n <= 0} onclick={() => planner2.setCardCount(card.id, n - 1, card.max)}>−</button>
                    {#if unlimited(card.max)}
                      <input class="field num" type="number" min="0" value={n} onchange={(e) => planner2.setCardCount(card.id, +e.currentTarget.value, card.max)} />
                    {:else}
                      <span class="pips">{#each Array.from({ length: card.max }, (_, i) => i) as i (i)}<span class="pip" class:on={i < n}></span>{/each}</span>
                    {/if}
                    <button class="btn ghost pm" disabled={full} onclick={() => planner2.setCardCount(card.id, n + 1, card.max)}>+</button>
                  </div>
                </div>
              {/each}
            </div>
          {/if}
        {/each}
        <p class="fine">{t('v2.progress.cardsFine')}</p>
      {:else if tab === 'elven'}
        <div class="bar">
          {#each branches as b (b.key)}
            <button class="tab" class:on={b.key === curBranch?.key} onclick={() => (branch = b.key)}>
              {t(`v2.branch.${b.key}`, {}, b.name)} <small>{branchPoints(b.key)} · ❀ {ch?.elven[b.key] ?? 0}</small>
            </button>
          {/each}
          <button class="btn" disabled={planner2.elvenNodes === null} onclick={() => (planner2.elvenNodes = null)}>{t('v2.progress.backToSave')}</button>
        </div>
        {#if curBranch}
          <p class="hint">
            {t('v2.progress.flowers', { n: ch?.elven[curBranch.key] ?? 0 })} ·
            {t('v2.progress.elvenPoints', { n: branchPoints(curBranch.key), saved: branchPoints(curBranch.key, true) })}
          </p>
          <div class="nodes">
            {#each curBranch.nodes as n (n.row)}
              {@const r = planner2.elvenRank(n.row)}
              <div class="enode" class:held={r > 0}>
                {#if n.icon}<img src={asset(n.icon)} alt="" />{:else}<span class="noicon"></span>{/if}
                <span class="ename">{n.title || n.name}<small>{n.desc}</small>{#if n.bonuses.length}<small class="b">{t('v2.progress.perRank', { text: bonusText(n.bonuses) })}</small>{/if}</span>
                <ImpactBadge value={n.max_level > 0 && r >= n.max_level ? undefined : planner2.bonusGain(n.bonuses)} title={t('v2.progress.rankGain', { obj })} />
                <span class="count">
                  <button class="btn ghost pm" disabled={r <= 0} onclick={() => planner2.setElvenRank(n.row, r - 1, n.max_level)}>−</button>
                  <span class="rk">{r}{n.max_level > 0 ? `/${n.max_level}` : ''}</span>
                  <button class="btn ghost pm" disabled={n.max_level > 0 && r >= n.max_level} onclick={() => planner2.setElvenRank(n.row, r + 1, n.max_level)}>+</button>
                </span>
              </div>
            {/each}
          </div>
        {/if}
      {:else if tab === 'sigils'}
        <p class="fine">{t('v2.progress.sigilTreesFine')}</p>
        <div class="strees">
          {#each sigilTrees as s (s.sigil)}
            {@const kills = ch?.sigil_kills[s.sigil] ?? 0}
            <section class="stree" class:held={kills > 0} style:--el={ELEMENT[sigilOf(s.sigil)?.element ?? ''] ?? 'var(--line)'}>
              <div class="shead">
                {#if sigilOf(s.sigil)?.icon}<img src={asset(sigilOf(s.sigil)?.icon)} alt="" />{:else}<span class="noicon"></span>{/if}
                <span class="ename">{s.name || sigilName(s.sigil)}{#if s.spirit}<small>{s.spirit}</small>{/if}</span>
                <span class="kills">{t('v2.progress.sigilKills', { n: kills.toLocaleString() })}</span>
              </div>
              {#each s.questions as q (q.key)}
                <div class="q">
                  <span class="qkey" title={q.question}>{q.question || t(`v2.sigilQ.${q.key}`, {}, q.key)}{#if q.rune && q.rune !== 'None'}<small>{t('v2.progress.sigilRune', { band: q.rune })}</small>{/if}</span>
                  <span class="answers">
                    {#each q.answers as a (a.id)}<span class="ans" class:on={answered(s.sigil, a)} title={a.text || a.tag}>{a.name || a.id}</span>{/each}
                    {#if q.leaf}<span class="ans leaf" class:on={answered(s.sigil, q.leaf)} title={q.leaf.text || q.leaf.tag}>★ {q.leaf.name || q.leaf.id}</span>{/if}
                  </span>
                </div>
              {/each}
            </section>
          {/each}
        </div>
      {:else}
        <div class="bar">
          <span class="points" class:over={charTotal > charSaved}><b>{charTotal}</b> / {charSaved}</span>
          <span class="hint">{t('v2.progress.charBudget')}</span>
          <button class="btn" disabled={planner2.characteristics === null} onclick={() => (planner2.characteristics = null)}>{t('v2.progress.backToSave')}</button>
        </div>
        {#each CHARACTERISTICS as tag (tag)}
          {@const n = planner2.charPoints(tag)}
          <div class="enode held">
            {#if info(tag)?.icon}<img src={asset(info(tag)?.icon)} alt="" />{:else}<span class="noicon"></span>{/if}
            <span class="ename">{info(tag)?.name || tag.split('.').pop()}<small>{t(`v2.char.${tag.split('.').pop()}`, {}, info(tag)?.desc ?? '')}</small></span>
            <ImpactBadge value={charGain(tag)} title={t('v2.progress.pointGain', { obj })} />
            <span class="count">
              <button class="btn ghost pm" disabled={n <= 0} onclick={() => planner2.setCharPoints(tag, n - 1)}>−</button>
              <input class="field num" type="number" min="0" value={n} onchange={(e) => planner2.setCharPoints(tag, +e.currentTarget.value)} />
              <button class="btn ghost pm" onclick={() => planner2.setCharPoints(tag, n + 1)}>+</button>
            </span>
          </div>
        {/each}
      {/if}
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
    gap: 8px;
    padding: 14px 18px;
    background: var(--panel);
  }
  header,
  .bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .title {
    font-family: var(--font-title);
    font-size: 20px;
    color: var(--gold-bright);
    margin-right: 10px;
  }
  .tabs {
    display: flex;
    gap: 6px;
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
  .tab small {
    color: var(--text-faint);
  }
  .spacer {
    flex: 1;
  }
  .spin {
    color: var(--gold);
    animation: spin 1s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  .hint,
  .fine {
    margin: 0;
    font-family: var(--font-ui);
    font-size: 12.5px;
    color: var(--text-dim);
  }
  .fine {
    margin-top: 10px;
    color: var(--text-faint);
  }
  .body {
    flex: 1;
    min-height: 0;
    padding-right: 6px;
  }
  h3 {
    font-size: 13px;
    margin: 14px 0 6px;
  }
  .cards {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(250px, 1fr));
    gap: 8px;
  }
  .card {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 8px 10px;
    border: 1px solid var(--line);
    background: rgba(22, 20, 15, 0.9);
  }
  .card.rare {
    border-color: rgba(120, 160, 255, 0.35);
  }
  .card.lord {
    border-color: rgba(200, 120, 255, 0.45);
  }
  .card.mark {
    border-color: rgba(236, 198, 107, 0.35);
  }
  .card.held {
    background: rgba(40, 32, 18, 0.95);
  }
  .card.full {
    box-shadow: inset 0 0 0 1px var(--gold-dim);
  }
  .chead {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .chead img {
    width: 30px;
    height: 30px;
    border-radius: 50%;
  }
  .cname {
    flex: 1;
    font-family: var(--font-title);
    color: var(--gold-bright);
    font-size: 15px;
  }
  .cdesc {
    font-size: 13px;
    color: var(--text-dim);
  }
  .cbonus {
    font-family: var(--font-ui);
    font-size: 12px;
    color: var(--good);
  }
  .count {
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
    gap: 4px;
  }
  .pip {
    width: 11px;
    height: 11px;
    border-radius: 2px;
    border: 1px solid var(--gold-dim);
    transform: rotate(45deg);
  }
  .pip.on {
    background: var(--gold-bright);
  }
  .num {
    width: 72px;
  }
  .rk {
    font-family: var(--font-ui);
    font-size: 13px;
    min-width: 36px;
    text-align: center;
  }
  .nodes {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(420px, 1fr));
    gap: 4px 14px;
    margin-top: 8px;
  }
  .enode {
    display: grid;
    grid-template-columns: 32px minmax(0, 1fr) auto auto;
    align-items: center;
    gap: 10px;
    padding: 5px 6px;
    border-bottom: 1px solid rgba(74, 63, 40, 0.4);
    opacity: 0.7;
  }
  .enode.held {
    opacity: 1;
  }
  .enode img,
  .noicon {
    width: 32px;
    height: 32px;
    border-radius: 50%;
  }
  .ename {
    display: flex;
    flex-direction: column;
    font-size: 14.5px;
  }
  .ename small {
    font-family: var(--font-ui);
    font-size: 12px;
    color: var(--text-dim);
  }
  .ename small.b {
    color: var(--good);
  }
  .points {
    font-family: var(--font-ui);
    color: var(--text-dim);
  }
  .points b {
    font-family: var(--font-title);
    font-size: 22px;
    color: var(--gold-bright);
  }
  .points.over b {
    color: var(--bad);
  }
  .strees {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(460px, 1fr));
    gap: 10px;
    margin-top: 8px;
  }
  .stree {
    padding: 8px 10px;
    border: 1px solid var(--line);
    border-left: 3px solid var(--el);
    background: rgba(0, 0, 0, 0.2);
    opacity: 0.65;
  }
  .stree.held {
    opacity: 1;
  }
  .shead {
    display: grid;
    grid-template-columns: 32px minmax(0, 1fr) auto;
    align-items: center;
    gap: 10px;
    margin-bottom: 4px;
  }
  .shead img {
    width: 32px;
    height: 32px;
    border-radius: 50%;
  }
  .kills {
    font-family: var(--font-ui);
    font-size: 12px;
    color: var(--text-dim);
  }
  .q {
    display: grid;
    grid-template-columns: 96px minmax(0, 1fr);
    gap: 8px;
    align-items: baseline;
    padding: 2px 0;
  }
  .qkey {
    display: flex;
    flex-direction: column;
    font-family: var(--font-ui);
    font-size: 12px;
    color: var(--gold);
    text-transform: capitalize;
  }
  .qkey small {
    font-size: 10.5px;
    color: var(--text-faint);
    text-transform: none;
  }
  .answers {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .ans {
    font-family: var(--font-ui);
    font-size: 12px;
    padding: 1px 8px;
    border: 1px dashed var(--line);
    border-radius: 10px;
    color: var(--text-dim);
  }
  .ans.leaf {
    border-style: dotted;
  }
  .ans.on {
    border-style: solid;
    border-color: var(--gold);
    color: var(--gold-bright);
  }
</style>
