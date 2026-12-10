<script lang="ts">
  // Main skill tree of the oath generation (Catalog2.skill_tree, laid out from DA_SkillTree): the v1 canvas
  // (pan, wheel zoom, buy along the shortest path, refund while the tree stays connected) on node ids.
  import { onMount } from 'svelte'
  import { asset } from '../../lib/game'
  import { t } from '../../lib/i18n.svelte'
  import ImpactBadge from '../../components/ImpactBadge.svelte'
  import { formatValue2, pctText } from '../format2'
  import { planner2 } from '../store2.svelte'
  import type { SkillNode2, TreeNode2 } from '../types2'

  const tree = $derived(planner2.catalog!.skill_tree)
  const nodes = $derived(tree.nodes)
  const index = $derived(new Map(nodes.map((n, i) => [n.id, i])))
  const adj = $derived.by(() => {
    const a: number[][] = nodes.map(() => [])
    for (const [x, y] of tree.links) {
      const i = index.get(x)
      const j = index.get(y)
      if (i === undefined || j === undefined) continue
      a[i].push(j)
      a[j].push(i)
    }
    return a
  })
  const edges = $derived(tree.links.map(([x, y]) => [index.get(x), index.get(y)] as const).filter((e): e is readonly [number, number] => e[0] !== undefined && e[1] !== undefined))
  const isRoot = (n: TreeNode2) => n.id === tree.start || n.kind.toLowerCase() === 'start'
  const opts = (n: TreeNode2): SkillNode2[] => (n.options.length ? n.options : n.skill ? [n.skill] : [])
  const wOf = (n: TreeNode2) => n.w ?? n.size ?? 80
  const hOf = (n: TreeNode2) => n.h ?? n.size ?? 80

  const rows = $derived(planner2.treeRows())
  /** Owned node -> owned row ('' for the root). */
  const owned = $derived.by(() => {
    const rowNode = new Map<string, number>()
    nodes.forEach((n, i) => opts(n).forEach((o) => rowNode.set(o.row, i)))
    const out = new Map<number, string>()
    nodes.forEach((n, i) => isRoot(n) && out.set(i, ''))
    for (const r of rows) {
      const i = rowNode.get(r)
      if (i !== undefined) out.set(i, r)
    }
    return out
  })
  const avail = $derived.by(() => {
    const out = new Set<number>()
    for (const i of owned.keys()) for (const j of adj[i] ?? []) if (!owned.has(j)) out.add(j)
    return out
  })
  function canRefund(i: number): boolean {
    if (isRoot(nodes[i]) || !owned.has(i)) return false
    const root = nodes.findIndex(isRoot)
    if (root < 0) return true
    const seen = new Set([root])
    const stack = [root]
    while (stack.length) for (const j of adj[stack.pop()!]) if (j !== i && owned.has(j) && !seen.has(j)) (seen.add(j), stack.push(j))
    return seen.size === owned.size - 1
  }
  function pathTo(target: number): number[] | null {
    if (owned.has(target)) return null
    const prev = new Map<number, number>()
    const queue: number[] = []
    for (const i of owned.keys()) for (const j of adj[i]) if (!owned.has(j) && !prev.has(j)) (prev.set(j, -1), queue.push(j))
    for (let q = 0; q < queue.length; q++) {
      const i = queue[q]
      if (i === target) {
        const path = [i]
        for (let p = prev.get(i)!; p !== -1; p = prev.get(p)!) path.push(p)
        return path.reverse()
      }
      for (const j of adj[i]) if (!owned.has(j) && !prev.has(j)) (prev.set(j, i), queue.push(j))
    }
    return null
  }

  const budget = $derived(planner2.treeBudget())
  const spent = $derived(planner2.treeSpent())
  const outerBudget = $derived(planner2.outerBudget())
  const outerSpent = $derived(planner2.outerSpent())
  const info = (tag: string) => planner2.catalog?.attributes[tag]
  const bonusText = (o: SkillNode2) => o.bonuses.map(([tg, v]) => `${formatValue2(v, info(tg))} ${info(tg)?.name || tg.split('.').pop()}`).join(' · ')
  const optLabel = (o: SkillNode2) => o.title || o.name || o.row
  const gainOf = (o: SkillNode2 | undefined) => (o ? planner2.bonusGain(o.bonuses) : undefined)
  function bestOption(i: number): SkillNode2 | undefined {
    let best: SkillNode2 | undefined
    let g = -Infinity
    for (const o of opts(nodes[i])) {
      const v = gainOf(o)
      const x = v !== undefined && Number.isFinite(v) ? v : -1
      if (!best || x > g) [best, g] = [o, x]
    }
    return best
  }
  const optionOf = (i: number) => opts(nodes[i]).find((o) => o.row === owned.get(i))
  const shown = (i: number) => optionOf(i) ?? bestOption(i)
  const gains = $derived(nodes.map((_, i) => gainOf(shown(i))))
  const num = (i: number) => (gains[i] !== undefined && Number.isFinite(gains[i]) ? gains[i] : undefined)
  const maxGain = $derived(Math.max(1e-9, ...gains.map((g) => (g !== undefined && Number.isFinite(g) ? g : 0))))

  let query = $state('')
  const norm = (s: string) => s.normalize('NFD').replace(/\p{Diacritic}/gu, '').toLowerCase()
  const matches = $derived.by(() => {
    const q = norm(query.trim())
    if (!q) return null
    return new Set(nodes.flatMap((n, i) => (opts(n).some((o) => norm(`${optLabel(o)} ${o.desc} ${bonusText(o)}`).includes(q)) ? [i] : [])))
  })

  let hovered = $state<number | null>(null)
  let choosing = $state<number | null>(null)
  let message = $state('')
  const focus = $derived(choosing ?? hovered)
  const hoverPath = $derived(hovered !== null && !owned.has(hovered) && !avail.has(hovered) ? pathTo(hovered) : null)
  const pathSet = $derived(new Set(hoverPath ?? []))

  const setRows = (next: string[]) => ((planner2.tree = next), (message = ''))
  function buy(i: number, row?: string) {
    const o = opts(nodes[i])
    const r = row ?? (o.length === 1 ? o[0].row : undefined)
    if (!r) return void (choosing = i)
    const cur = owned.get(i)
    if (cur) return setRows(rows.map((x) => (x === cur ? r : x)))
    if (avail.has(i)) return setRows([...rows, r])
    const path = pathTo(i)
    if (!path) return
    setRows([...rows, ...path.slice(0, -1).flatMap((j) => (bestOption(j) ? [bestOption(j)!.row] : [])), r])
  }
  function refund(i: number) {
    if (!canRefund(i)) return void (message = t('tree.cutWarning'))
    setRows(rows.filter((x) => x !== owned.get(i)))
    if (choosing === i) choosing = null
  }
  function click(i: number) {
    if (moved || isRoot(nodes[i])) return
    if (opts(nodes[i]).length > 1) return void (choosing = choosing === i ? null : i)
    if (owned.has(i)) refund(i)
    else buy(i)
  }
  const bestNext = $derived(
    [...avail]
      .map((i) => ({ i, g: num(i) ?? 0 }))
      .filter((x) => x.g > 1e-7)
      .sort((a, b) => b.g - a.g)
      .slice(0, 10),
  )

  // View: pan with drag, zoom with the wheel (around the cursor).
  let vw = $state(1000)
  let vh = $state(800)
  let scale = $state(0.15)
  let tx = $state(0)
  let ty = $state(0)
  let moved = false
  let drag: { x: number; y: number; tx: number; ty: number } | null = null
  function fit() {
    if (!nodes.length) return
    const xs = nodes.flatMap((n) => [n.x, n.x + wOf(n)])
    const ys = nodes.flatMap((n) => [n.y, n.y + hOf(n)])
    const [x0, x1, y0, y1] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)]
    scale = Math.min(vw / Math.max(1, x1 - x0), vh / Math.max(1, y1 - y0)) * 0.95
    tx = vw / 2 - ((x0 + x1) / 2) * scale
    ty = vh / 2 - ((y0 + y1) / 2) * scale
  }
  function wheel(e: WheelEvent) {
    e.preventDefault()
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect()
    const [cx, cy] = [e.clientX - r.left, e.clientY - r.top]
    const next = Math.min(3, Math.max(0.05, scale * Math.exp(-e.deltaY * 0.0015)))
    tx = cx - ((cx - tx) * next) / scale
    ty = cy - ((cy - ty) * next) / scale
    scale = next
  }
  const down = (e: PointerEvent) => ((drag = { x: e.clientX, y: e.clientY, tx, ty }), (moved = false))
  function move(e: PointerEvent) {
    if (!drag) return
    const [dx, dy] = [e.clientX - drag.x, e.clientY - drag.y]
    if (Math.abs(dx) + Math.abs(dy) > 4) moved = true
    tx = drag.tx + dx
    ty = drag.ty + dy
  }
  const up = () => (drag = null)
  onMount(() => requestAnimationFrame(fit))
  const heat = (i: number) => {
    const g = num(i)
    return g === undefined || g <= 1e-7 ? null : `rgba(127, 230, 100, ${(0.25 + 0.75 * Math.sqrt(g / maxGain)).toFixed(2)})`
  }
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && (choosing !== null ? (choosing = null) : (planner2.view = null))} onpointerup={up} />

<div class="overlay">
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="canvas" bind:clientWidth={vw} bind:clientHeight={vh} onwheel={wheel} onpointerdown={down} onpointermove={move}>
    {#if nodes.length}
      <svg width={vw} height={vh}>
        <defs><clipPath id="node-clip2" clipPathUnits="objectBoundingBox"><circle cx="0.5" cy="0.5" r="0.5" /></clipPath></defs>
        <g transform="translate({tx} {ty}) scale({scale})">
          {#each edges as [a, b], k (k)}
            {@const na = nodes[a]}
            {@const nb = nodes[b]}
            <line
              x1={na.x + wOf(na) / 2}
              y1={na.y + hOf(na) / 2}
              x2={nb.x + wOf(nb) / 2}
              y2={nb.y + hOf(nb) / 2}
              class:on={owned.has(a) && owned.has(b)}
              class:path={(pathSet.has(a) || owned.has(a)) && (pathSet.has(b) || owned.has(b)) && (pathSet.has(a) || pathSet.has(b))}
            />
          {/each}
          {#each nodes as n, i (n.id)}
            {@const o = shown(i)}
            {@const r = wOf(n) / 2}
            {@const h = heat(i)}
            {@const ic = o?.icon ?? n.icon}
            <!-- svelte-ignore a11y_click_events_have_key_events -->
            <g
              class="node"
              class:owned={owned.has(i)}
              class:avail={avail.has(i)}
              class:path={pathSet.has(i)}
              class:match={matches?.has(i)}
              class:dim={matches !== null && !matches.has(i)}
              class:sel={choosing === i}
              transform="translate({n.x + r} {n.y + hOf(n) / 2})"
              role="button"
              tabindex="-1"
              onclick={() => click(i)}
              onmouseenter={() => (hovered = i)}
              onmouseleave={() => hovered === i && (hovered = null)}
            >
              {#if h && !owned.has(i)}<circle class="glow" r={r + 6} style:stroke={h} />{/if}
              <circle class="disc" {r} />
              {#if ic && wOf(n) * scale >= 10}<image href={asset(ic)} x={-r * 0.8} y={-r * 0.8} width={r * 1.6} height={r * 1.6} clip-path="url(#node-clip2)" />{/if}
              <circle class="ring" {r} />
              {#if opts(n).length > 1 && wOf(n) * scale >= 8}<circle class="multi" r={r * 0.22} cx={r * 0.72} cy={-r * 0.72} />{/if}
            </g>
          {/each}
        </g>
      </svg>
      <div class="hint">{t('tree.hint')}</div>
    {:else}
      <p class="nolayout">{t('v2.tree.noLayout', { n: rows.length })}</p>
    {/if}
  </div>

  <aside class="side frame">
    <header>
      <span class="title">{t('tree.title')}</span>
      <button class="btn ghost" title={t('common.close')} onclick={() => (planner2.view = null)}>✕</button>
    </header>
    <div class="points" class:over={spent > budget}>
      <span class="big">{spent}</span> {t('tree.budget', { max: budget })}
      <span class="rest">{spent <= budget ? t('tree.left', { n: budget - spent }) : t('tree.over', { n: spent - budget })}</span>
    </div>
    <div class="points outer" class:over={outerSpent > outerBudget} title={t('tree.outerTitle')}>
      <span class="olabel">{t('tree.outer')}</span> <span class="big">{outerSpent}</span> {t('tree.budget', { max: outerBudget })}
      <span class="rest">{outerSpent <= outerBudget ? t('tree.left', { n: outerBudget - outerSpent }) : t('tree.over', { n: outerSpent - outerBudget })}</span>
    </div>
    <div class="actions">
      <button class="btn" disabled={planner2.tree === null && planner2.treeRanks === null} onclick={() => ((planner2.tree = null), (planner2.treeRanks = null))}>{t('tree.saveTree')}</button>
      <button class="btn" onclick={() => setRows([])}>{t('tree.removeAll')}</button>
      <button class="btn ghost" onclick={fit}>{t('tree.recenter')}</button>
      {#if planner2.viewAnalyzing}<span class="spin" title={t('tree.analyzing')}>◌</span>{/if}
    </div>
    <input class="field" placeholder={t('tree.search')} bind:value={query} />
    {#if message}<p class="msg">{message}</p>{/if}

    <div class="scroll body">
      {#if focus !== null && nodes[focus]}
        {@const n = nodes[focus]}
        <div class="detail">
          {#if choosing === focus}
            <div class="label">{t('tree.chooseOption')}</div>
            {#each opts(n) as o (o.row)}
              <button class="choice" class:cur={owned.get(focus) === o.row} onclick={() => (buy(focus, o.row), (choosing = null))}>
                {#if o.icon}<img src={asset(o.icon)} alt="" />{/if}
                <span class="cname">{optLabel(o)}<small>{bonusText(o)}</small></span>
                <ImpactBadge value={gainOf(o)} title={t('tree.optionGainTitle')} />
              </button>
            {/each}
            {#if owned.has(focus)}<button class="btn ghost wide" onclick={() => refund(focus)}>{t('tree.removeNode')}</button>{/if}
          {:else}
            {@const o = shown(focus)}
            <div class="dname">{isRoot(n) ? t('tree.start') : o ? optLabel(o) : n.id}</div>
            {#if o}<div class="bonus">{bonusText(o)}</div>{/if}
            {#if o?.desc}<div class="desc">{o.desc}</div>{/if}
            <div class="state">
              {#if isRoot(n)}{t('tree.alwaysOwned')}
              {:else if owned.has(focus)}{t('tree.owned')}{#if !canRefund(focus)}{t('tree.cutsTree')}{/if}
              {:else if avail.has(focus)}{t('tree.available')}
              {:else if hoverPath}{t('tree.path', { n: hoverPath.length })}
              {/if}
              <ImpactBadge value={gains[focus]} title={t('tree.nodeGainTitle')} />
            </div>
            {#if owned.has(focus) && o && o.max_level !== 1}
              {@const rk = planner2.treeRank(o.row)}
              <label class="rank">{t('v2.tree.rank')} <input class="field num" type="number" min="1" max={o.max_level > 0 ? o.max_level : undefined} value={rk} onchange={(e) => planner2.setTreeRank(o.row, Math.max(1, Math.round(+e.currentTarget.value || 1)))} /></label>
            {/if}
          {/if}
        </div>
      {/if}

      <div class="label">{t('tree.bestNext')}</div>
      {#each bestNext as { i, g } (i)}
        {@const o = shown(i)}
        <button class="choice" onmouseenter={() => (hovered = i)} onclick={() => (opts(nodes[i]).length > 1 ? (choosing = i) : buy(i))}>
          {#if o?.icon}<img src={asset(o.icon)} alt="" />{/if}
          <span class="cname">{o ? optLabel(o) : nodes[i].id}<small>{o ? bonusText(o) : ''}</small></span>
          <span class="g good">{pctText(g)}</span>
        </button>
      {:else}
        <p class="none">{planner2.viewAnalyzing ? t('common.analyzing') : t('tree.noneNext')}</p>
      {/each}
      <p class="fine">{t('v2.tree.fine')}</p>
    </div>
  </aside>
</div>

<style>
  .overlay {
    position: fixed;
    inset: 0;
    z-index: 600;
    display: grid;
    grid-template-columns: minmax(0, 1fr) 340px;
    background: radial-gradient(ellipse at center, #1a1712 0%, #0a0907 75%);
  }
  .canvas {
    position: relative;
    overflow: hidden;
    cursor: grab;
    touch-action: none;
  }
  svg {
    display: block;
  }
  line {
    stroke: #3b342a;
    stroke-width: 4;
  }
  line.on {
    stroke: var(--gold);
    stroke-width: 6;
  }
  line.path {
    stroke: #9be07f;
    stroke-dasharray: 10 8;
    stroke-width: 6;
  }
  .node {
    cursor: pointer;
  }
  .disc {
    fill: #15130f;
  }
  .ring {
    fill: none;
    stroke: #4a4134;
    stroke-width: 3;
  }
  .glow {
    fill: none;
    stroke-width: 5;
  }
  .node image {
    opacity: 0.35;
  }
  .node.avail .ring {
    stroke: #a08a55;
  }
  .node.avail image {
    opacity: 0.75;
  }
  .node.owned .ring {
    stroke: var(--gold-bright);
    stroke-width: 5;
  }
  .node.owned .disc {
    fill: #3a2f16;
  }
  .node.owned image {
    opacity: 1;
  }
  .node.path .ring {
    stroke: #9be07f;
    stroke-width: 5;
  }
  .node.match .ring {
    stroke: #7fc8ff;
    stroke-width: 6;
  }
  .node.sel .ring,
  .node:hover .ring {
    stroke: #fff;
  }
  .node.dim {
    opacity: 0.25;
  }
  .multi {
    fill: #7fc8ff;
  }
  .hint,
  .nolayout {
    position: absolute;
    left: 12px;
    bottom: 10px;
    font-family: var(--font-ui);
    font-size: 12px;
    color: var(--text-faint);
    pointer-events: none;
  }
  .nolayout {
    position: static;
    margin: 40px;
    font-size: 15px;
    color: var(--text-dim);
    max-width: 560px;
  }
  .side {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 12px;
    min-height: 0;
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
    font-size: 13px;
  }
  .points.outer .big {
    font-size: 18px;
  }
  .points .olabel {
    font-size: 12px;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-faint);
  }
  .points.over .big,
  .points.over .rest {
    color: var(--bad);
  }
  .actions {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
    align-items: center;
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
  .msg {
    margin: 0;
    font-family: var(--font-ui);
    font-size: 13px;
    color: var(--bad);
  }
  .body {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 3px;
    padding-right: 4px;
  }
  .label {
    font-size: 11px;
    margin: 10px 0 2px;
  }
  .detail {
    border: 1px solid var(--gold-dim);
    background: rgba(201, 162, 74, 0.06);
    padding: 8px 10px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .detail .label {
    margin-top: 0;
  }
  .dname {
    font-family: var(--font-title);
    font-size: 17px;
    color: var(--gold-bright);
  }
  .bonus {
    font-family: var(--font-ui);
    color: var(--good);
  }
  .desc {
    font-size: 13.5px;
    color: var(--text-dim);
  }
  .state,
  .rank {
    font-family: var(--font-ui);
    font-size: 12.5px;
    color: var(--text-dim);
    display: flex;
    gap: 6px;
    align-items: center;
    flex-wrap: wrap;
  }
  .num {
    width: 70px;
  }
  .choice {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    padding: 4px 6px;
    background: none;
    border: 1px solid transparent;
    color: var(--text);
    text-align: left;
    cursor: pointer;
  }
  .choice:hover {
    background: rgba(201, 162, 74, 0.08);
  }
  .choice.cur {
    border-color: var(--gold);
  }
  .choice img {
    width: 26px;
    height: 26px;
    border-radius: 50%;
  }
  .cname {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    font-size: 14px;
  }
  .cname small {
    font-family: var(--font-ui);
    font-size: 11.5px;
    color: var(--text-dim);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .g {
    font-family: var(--font-ui);
    font-size: 12.5px;
    color: var(--text-dim);
  }
  .g.good {
    color: var(--good);
  }
  .wide {
    width: 100%;
  }
  .none,
  .fine {
    font-family: var(--font-ui);
    font-size: 12px;
    color: var(--text-faint);
    margin: 4px 0;
  }
</style>
