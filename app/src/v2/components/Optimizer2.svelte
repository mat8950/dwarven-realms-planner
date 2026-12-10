<script lang="ts">
  // Build search (optimize.rs): from the current build, the stance, oath, oath points, sigils and main tree
  // choices that deal the most damage, gear fixed. Each result says what to change, how it deals its damage
  // (rotation and split by source) and what it leans on; "Apply" loads it as a what-if like manual edits.
  // A health objective ranks by max or effective health; the side panel shows how max health is built and
  // what each lever adds to the total, in %. The rupture objective ranks by the highest rupture the build both
  // survives and clears (rupture.rs); the side panel shows both limits and the enemies by rupture.
  // The engine's sigil charging is an open assumption and the top builds are mostly sigil fires: the warning
  // stays on screen, above the results.
  import { onDestroy, onMount } from 'svelte'
  import { t } from '../../lib/i18n.svelte'
  import { shortNumber } from '../../lib/format'
  import { ELEMENT } from '../format2'
  import { planner2 } from '../store2.svelte'
  import type { DpsLine2, HealthLever2, OptObjective2, OptResult2 } from '../types2'

  const o = $derived(planner2.optimized)
  const stale = $derived(!!o && planner2.optimizedFor !== JSON.stringify(planner2.buildInput(true)))

  let now = $state(Date.now())
  const tick = setInterval(() => (now = Date.now()), 250)
  onDestroy(() => clearInterval(tick))
  const elapsed = $derived(planner2.optimizing ? (now - planner2.optimizeStarted) / 1000 : 0)

  onMount(() => {
    planner2.optObjective = planner2.objective
    if (!planner2.optimized) void planner2.optimize()
  })

  const OBJECTIVES: OptObjective2[] = ['dps', 'dps_boss', 'max_health', 'effective_health', 'max_rupture']
  const rupObj = $derived(o?.objective === 'max_rupture')
  const healthObj = $derived(o?.objective === 'max_health' || o?.objective === 'effective_health')
  const PARTS = ['oaths', 'oath_points', 'sigils', 'tree', 'stat_priorities'] as const

  // Change lines are "<English prefix>: <game names>": the prefix is translated, the names are the game's.
  const PREFIX: Record<string, string> = {
    Oath: 'oath',
    'Oath points': 'oathPoints',
    'Primary sigil': 'primarySigil',
    'Secondary sigil': 'secondarySigil',
    'Primary modifier': 'primaryModifier',
    'Secondary modifier': 'secondaryModifier',
    Tree: 'tree',
    Outer: 'outer',
    Stance: 'stance',
    Weapon: 'weapon',
  }
  /** Change lines with their translated prefix; repeated lines (one per tree node) are counted once. */
  function changes(r: OptResult2): { head: string; text: string; n: number }[] {
    const out: { head: string; text: string; n: number }[] = []
    for (const s of r.changes) {
      const m = /^([A-Za-z ]+): (.*)$/.exec(s)
      const key = m ? PREFIX[m[1]] : undefined
      const head = m && key ? t(`v2.opt.change.${key}`, {}, m[1]) : ''
      const text = (m && key ? m[2] : s).replaceAll(' -> ', ' → ')
      const prev = out.find((x) => x.head === head && x.text === text)
      if (prev) prev.n++
      else out.push({ head, text, n: 1 })
    }
    return out
  }

  /** Share of a result's damage that comes from sigil fires, in %. */
  const sigilShare = (r: OptResult2) => r.dps_split.filter((d) => d.kind === 'sigil').reduce((s, d) => s + d.share_pct, 0)
  const topShare = $derived(o ? Math.max(sigilShare(o.baseline), ...o.results.slice(0, 3).map(sigilShare)) : 0)

  /** `OathCastScale` of a rotation attack (the lines name it in the catalog's language). */
  const castScale = (name: string) => planner2.catalog?.attacks.find((a) => a.name === name)?.oath_cast_scale
  const sigilEl = (name: string) => planner2.catalog?.sigils.find((s) => s.name === name)?.element ?? ''
  function color(d: DpsLine2): string {
    if (d.kind === 'sigil') return ELEMENT[sigilEl(d.source)] ?? '#ff8a4c'
    return d.kind === 'basic' ? '#8a8170' : 'var(--gold)'
  }
  const dpsOf = (x: { dps: number; dps_boss: number }) => (o?.objective === 'dps_boss' ? x.dps_boss : x.dps)
  /** Change of `v` over the current build's `base`, in %. */
  const gainOver = (v: number, base: number) => (base > 0 ? 100 * (v / base - 1) : 0)
  /** Engine lines "Max health: a -> b": the prefix translated. */
  const WHY: Record<string, string> = {
    'Max health': 'v2.objective.max_health',
    'Effective health': 'v2.objective.effective_health',
    'Rupture survived': 'v2.opt.rup.survive',
    'Rupture cleared': 'v2.opt.rup.clear',
  }
  function why(w: string): string {
    const m = /^([A-Za-z ]+): (.*)$/.exec(w)
    const line = m && WHY[m[1]] ? `${t(WHY[m[1]])}: ${m[2]}` : w
    return line.replaceAll(' -> ', ' → ')
  }
  /** A lever's gain on the objective's health total (max health for damage objectives). */
  const leverGain = (l: HealthLever2) => (o?.objective === 'effective_health' ? l.effective_health_pct : l.max_health_pct)
  const factor = (f: number) => `×${f.toFixed(f >= 10 ? 1 : 3).replace(/\.?0+$/, '')}`
  /** Totals shown on every card: [objective key, value of the card, value of the current build]. */
  const totals = (r: OptResult2): [OptObjective2, number, number][] =>
    o
      ? [
          ['dps', r.dps, o.baseline.dps],
          ['dps_boss', r.dps_boss, o.baseline.dps_boss],
          ['max_health', r.max_health, o.baseline.max_health],
          ['effective_health', r.effective_health, o.baseline.effective_health],
          ['max_rupture', r.rupture.max, o.baseline.rupture.max],
        ]
      : []
  /** A rupture level with the fraction of the next one ("R94.6"). */
  const rup = (v: number) => `R${(Math.floor(v * 10) / 10).toFixed(1)}`
  const fmtTotal = (k: OptObjective2, v: number) => (k === 'max_rupture' ? rup(v) : shortNumber(v))
  /** Change of a total over the current build: rupture levels for the rupture, % otherwise. */
  const totalGain = (k: OptObjective2, v: number, b: number) => (k === 'max_rupture' ? v - b : gainOver(v, b))
  const fmtGain = (k: OptObjective2, g: number) => (k === 'max_rupture' ? `${g > 0 ? '+' : ''}${g.toFixed(1)} ${t('v2.opt.rup.levels')}` : signed(g))
  /** A stat priority's gain: rupture levels for the rupture objective (the engine gives it in % of the limit). */
  const prioGain = (g: number) => (rupObj && o ? fmtGain('max_rupture', (g / 100) * o.baseline.rupture.max) : signed(g))
  const secs = (s: number) => (!Number.isFinite(s) ? '∞' : s < 1 ? `${s.toFixed(2)} s` : s < 120 ? `${s.toFixed(1)} s` : s < 7200 ? `${(s / 60).toFixed(0)} min` : `${(s / 3600).toFixed(0)} h`)
  const pct = (v: number, digits = 1) => `${v.toFixed(digits)} %`
  const signed = (v: number) => `${v > 0 ? '+' : ''}${v.toFixed(1)} %`

  let open = $state<Record<string, boolean>>({})
  const isOpen = (key: string, i: number) => open[key] ?? i === 0
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && (planner2.view = null)} />

{#snippet card(r: OptResult2, i: number, current: boolean)}
  {@const key = current ? '__current' : `${i}:${r.label}`}
  <article class="card" class:current class:applied={!current && planner2.appliedLabel === r.label}>
    <header class="chead">
      {#if !current}<span class="rank">#{i + 1}</span>{/if}
      <span class="clabel">{current ? t('v2.opt.current') : r.label}</span>
      <span class="spacer"></span>
      <span class="value" title={t(`v2.objective.${o?.objective}`)}>{o ? fmtTotal(o.objective, r.value) : ''}</span>
      {#if !current && o}
        {@const g = totalGain(o.objective, r.value, o.baseline_value)}
        <span class="gain" class:neg={g < 0}>{rupObj ? fmtGain('max_rupture', g) : signed(r.delta_pct)}</span>
      {/if}
    </header>
    <div class="what">
      <span>{r.stance_name}</span> · <span>{r.weapon}</span> · <b>{r.oath_name}</b>
      · <span class="sig">{t('v2.opt.primary')} {r.primary_sigil ?? t('v2.opt.noSigil')}</span>
      · <span class="sig">{t('v2.opt.secondary')} {r.secondary_sigil ?? t('v2.opt.noSigil')}</span>
    </div>
    <!-- Every total of the build, with its change over the current build. -->
    <div class="totals">
      {#each totals(r) as [k, v, b] (k)}
        {@const g = totalGain(k, v, b)}
        <span class:main={k === o?.objective} title={k === 'max_rupture' ? t('v2.opt.rup.cardTitle', { s: rup(r.rupture.survive), k: rup(r.rupture.kill) }) : undefined}
          >{t(`v2.objective.${k}`)} <b>{fmtTotal(k, v)}</b>{#if !current && Math.abs(g) >= 0.05}<small class="gain" class:neg={g < 0}> {fmtGain(k, g)}</small>{/if}</span
        >
      {/each}
    </div>

    {#if !current}
      {#if r.changes.length}
        <ul class="changes">
          {#each changes(r) as c, k (k)}<li>{#if c.head}<span class="chead-k">{c.head}</span>{/if}{c.text}{#if c.n > 1}<span class="times"> ×{c.n}</span>{/if}</li>{/each}
        </ul>
      {:else}
        <p class="hint">{t('v2.opt.noChange')}</p>
      {/if}
    {/if}

    <!-- Damage split by source: the "method" at a glance. -->
    <div class="split" title={t('v2.opt.splitTitle')}>
      {#each r.dps_split.filter((d) => d.share_pct > 0.05) as d (d.source)}
        <span class="seg" style:width="{d.share_pct}%" style:background={color(d)} title="{d.source}: {pct(d.share_pct)}"></span>
      {/each}
    </div>
    <div class="legend">
      {#each r.dps_split.filter((d) => d.share_pct > 0.05) as d (d.source)}
        <span><i style:background={color(d)}></i>{d.source} <b>{pct(d.share_pct, 0)}</b> <small>{shortNumber(dpsOf(d))}</small></span>
      {/each}
    </div>

    {#if r.notes.length}
      <ul class="notes">{#each r.notes as n, k (k)}<li>⚠ {n}</li>{/each}</ul>
    {/if}

    <button class="more" onclick={() => (open = { ...open, [key]: !isOpen(key, current ? 1 : i) })}>
      {isOpen(key, current ? 1 : i) ? '▾' : '▸'} {t('v2.opt.method')}
    </button>
    {#if isOpen(key, current ? 1 : i)}
      <table class="rot">
        <thead><tr><th>{t('v2.opt.attack')}</th><th>{t('v2.opt.slot')}</th><th>{t('v2.opt.casts')}</th><th>{t('v2.opt.time')}</th><th>{t('v2.opt.dps')}</th></tr></thead>
        <tbody>
          {#each r.rotation as l (l.slot + l.attack)}
            <tr class:idle={l.time_share_pct < 0.05}>
              <td>{l.attack}{#if l.slot !== 'basic' && castScale(l.attack) !== undefined}<small class="ocs"> {t('v2.dps.oathCast', { n: castScale(l.attack)!.toFixed(2) })}</small>{/if}</td>
              <td>{t(`v2.opt.slotName.${l.slot}`, {}, l.slot)}</td>
              <td>{l.casts_per_sec > 0 ? `${l.casts_per_sec.toFixed(2)}/s` : '—'}</td>
              <td>{l.time_share_pct >= 0.05 ? pct(l.time_share_pct, 0) : '—'}</td>
              <td>{dpsOf(l) > 0 ? shortNumber(dpsOf(l)) : '—'}</td>
            </tr>
          {/each}
        </tbody>
      </table>
      {#if r.why.length}
        <div class="label sub">{t('v2.opt.why')}</div>
        <ul class="why">{#each r.why as w, k (k)}<li>{why(w)}</li>{/each}</ul>
      {/if}
    {/if}

    {#if !current}
      <footer>
        {#if planner2.appliedLabel === r.label}<span class="hint">{t('v2.opt.applied')}</span>{/if}
        <button class="btn" onclick={() => planner2.applyBuild(r)} title={t('v2.opt.applyTitle')}>{t('v2.opt.apply')}</button>
      </footer>
    {/if}
  </article>
{/snippet}

{#snippet health()}
  {#if o}
    {@const h = o.health}
    {@const c = h.chain}
    {@const top = Math.max(1e-9, ...h.levers.map(leverGain))}
    <div class="label hp">{t('v2.opt.hp.title')}</div>
    <p class="hint">{t('v2.opt.hp.hint')}</p>
    <table class="chain">
      <tbody>
        <tr title={t('v2.opt.hp.flatTitle')}><td>{t('v2.opt.hp.flat')}</td><td class="num">{Math.round(c.flat).toLocaleString()}</td></tr>
        <tr title={t('v2.opt.hp.pctTitle')} class:off={c.pct === 1}><td>{t('v2.opt.hp.pct')}</td><td class="num">{factor(c.pct)}</td></tr>
        <tr title={t('v2.opt.hp.vigorTitle')} class:off={c.vigor === 1}><td>{t('v2.opt.hp.vigor')}</td><td class="num">{factor(c.vigor)}</td></tr>
        <tr title={t('v2.opt.hp.bulwarkTitle')} class:off={c.bulwark_copies === 0}><td>{t('v2.opt.hp.bulwark', { n: c.bulwark_copies })}</td><td class="num">{factor(c.bulwark)}</td></tr>
        <tr class:off={c.endless === 1}><td>{t('v2.opt.hp.endless')}</td><td class="num">{factor(c.endless)}</td></tr>
        <tr class:off={c.forged === 1}><td>{t('v2.opt.hp.forged')}</td><td class="num">{factor(c.forged)}</td></tr>
        <tr class="total"><td>{t('v2.objective.max_health')}</td><td class="num">{Math.round(h.max_health).toLocaleString()}</td></tr>
        <tr title={t('v2.opt.hp.effTitle', { armor: (100 * h.armor_reduction).toFixed(1), dr: (100 * h.damage_reduction).toFixed(1) })}>
          <td>{t('v2.objective.effective_health')}</td><td class="num">{Math.round(h.effective_health).toLocaleString()}</td>
        </tr>
      </tbody>
    </table>
    <div class="label sub">{t('v2.opt.hp.levers', { obj: t(`v2.objective.${o.objective === 'effective_health' ? 'effective_health' : 'max_health'}`) })}</div>
    {#each [...h.levers].sort((a, b) => leverGain(b) - leverGain(a)) as l (l.key)}
      <div class="prio" title={t(`v2.opt.hp.lever.${l.key}.title`, {}, '') + (Math.abs(l.dps_pct) >= 0.05 ? ` · DPS ${signed(l.dps_pct)}` : '')}>
        <span class="pname">{t(`v2.opt.hp.lever.${l.key}`, {}, l.key)}</span>
        <span class="pbar"><i style:width="{Math.min(100, (leverGain(l) / top) * 100)}%"></i></span>
        <span class="gain">{signed(leverGain(l))}{#if l.survive_levels >= 0.05}<small class="rl"> · {fmtGain('max_rupture', l.survive_levels)}</small>{/if}</span>
      </div>
    {/each}
  {/if}
{/snippet}

{#snippet rupture()}
  {#if o}
    {@const r = o.rupture}
    {@const lim = r.limit}
    {@const bind = lim.survive <= lim.kill ? 'survive' : 'clear'}
    <div class="label hp">{t('v2.opt.rup.title')}</div>
    <p class="hint">{t('v2.opt.rup.hint')}</p>
    <table class="chain">
      <tbody>
        <tr class="total"><td>{t('v2.objective.max_rupture')}</td><td class="num">{rup(lim.max)}</td></tr>
        <tr class:limit={bind === 'survive'} title={t('v2.opt.rup.surviveTitle', { n: r.opts.hits, m: r.opts.hit_mult })}>
          <td>{t('v2.opt.rup.survive')}</td><td class="num">{rup(lim.survive)}</td>
        </tr>
        <tr class:limit={bind === 'clear'} title={t('v2.opt.rup.clearTitle', { s: secs(r.opts.kill_seconds ?? 0) })}>
          <td>{t('v2.opt.rup.clear')}</td><td class="num">{rup(lim.kill)}</td>
        </tr>
        <tr title={t('v2.opt.rup.dangerTitle')}><td>{t('v2.opt.rup.danger')}</td><td class="num">R{lim.danger}</td></tr>
        {#if r.best > 0}<tr class="off"><td>{t('v2.opt.rup.best')}</td><td class="num">R{r.best}</td></tr>{/if}
      </tbody>
    </table>
    <p class="hint">{t(bind === 'survive' ? 'v2.opt.rup.bindSurvive' : 'v2.opt.rup.bindClear')}</p>
    <div class="ropts">
      <label title={t('v2.opt.rup.hitMultTitle')}>{t('v2.opt.rup.hitMult')} <input class="field" type="number" min="0" step="0.5" bind:value={planner2.optRupture.hit_mult} /></label>
      <label title={t('v2.opt.rup.hitsTitle')}>{t('v2.opt.rup.hits')} <input class="field" type="number" min="1" step="1" bind:value={planner2.optRupture.hits} /></label>
      <label title={t('v2.opt.rup.killTitle')}
        >{t('v2.opt.rup.kill')}
        <select class="field" bind:value={planner2.optRupture.kill}>
          <option value="best">{r.best > 0 ? t('v2.opt.rup.killBest', { r: r.best }) : t('v2.opt.rup.killDefault')}</option>
          <option value="custom">{t('v2.opt.rup.killCustom')}</option>
        </select>
        {#if planner2.optRupture.kill === 'custom'}<input class="field" type="number" min="0.1" step="1" bind:value={planner2.optRupture.kill_seconds} /> s{/if}
      </label>
      <label title={t('v2.opt.rup.deepenedTitle')}><input type="checkbox" bind:checked={planner2.optRupture.deepened} /> {t('v2.opt.rup.deepened')}</label>
      <label title={t('v2.opt.rup.stonewardTitle')}><input type="checkbox" bind:checked={planner2.optRupture.stoneward} /> {t('v2.opt.rup.stoneward')}</label>
      <button class="btn small" disabled={planner2.optimizing} onclick={() => planner2.optimize()}>{t('v2.opt.rup.apply')}</button>
    </div>
    <table class="rtab">
      <thead><tr><th>R</th><th title={t('v2.opt.rup.hitColTitle')}>{t('v2.opt.rup.hitCol')}</th><th>{t('v2.opt.rup.armorCol')}</th><th>{t('v2.opt.rup.enemyCol')}</th><th>{t('v2.opt.rup.killCol')}</th></tr></thead>
      <tbody>
        {#each r.rows as row (row.rupture)}
          <tr class:dead={row.hit_pct * r.opts.hits >= 100} class:slow={row.kill_seconds > (r.opts.kill_seconds ?? Infinity)} class:mark={row.rupture === r.best}>
            <td>{row.rupture}</td>
            <td>{shortNumber(row.hit)} <small>{row.hit_pct.toFixed(row.hit_pct < 10 ? 1 : 0)} %</small></td>
            <td>{(100 * row.armor_reduction).toFixed(0)} %</td>
            <td>{shortNumber(row.enemy_health)}</td>
            <td>{secs(row.kill_seconds)}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
{/snippet}

<div class="overlay">
  <div class="panel frame">
    <header class="top">
      <span class="title">{t('v2.opt.title')}</span>
      <label class="obj">
        <span class="label">{t('top.objective')}</span>
        <select class="field" bind:value={planner2.optObjective} onchange={() => planner2.optimize()}>
          {#each OBJECTIVES as ob (ob)}<option value={ob}>{t(`v2.objective.${ob}`)}</option>{/each}
        </select>
      </label>
      <div class="parts">
        {#each PARTS as p (p)}
          <label title={t(`v2.opt.partTitle.${p}`, {}, '')}><input type="checkbox" bind:checked={planner2.optParts[p]} /> {t(`v2.opt.part.${p}`, {}, p)}</label>
        {/each}
      </div>
      <label class="obj" title={t('v2.opt.budgetTitle')}>
        <span class="label">{t('v2.opt.budget')}</span>
        <select class="field" bind:value={planner2.optHorizon}>
          <option value="full">{t('v2.opt.horizon.full')}</option>
          <option value="custom">{t('v2.opt.horizon.custom')}</option>
          <option value="save">{t('v2.opt.horizon.save')}</option>
        </select>
        {#if planner2.optHorizon === 'custom'}
          <input class="field budget" type="number" min="1" max="99" step="1" bind:value={planner2.optBudget} />
        {/if}
      </label>
      <label class="obj" title={t('v2.opt.outerTitle')}>
        <span class="label">{t('v2.opt.outer')}</span>
        <select class="field" bind:value={planner2.optOuter}>
          <option value="earned">{t('v2.opt.outerMode.earned', { n: planner2.outerBudget() })}</option>
          <option value="custom">{t('v2.opt.outerMode.custom')}</option>
          <option value="keep">{t('v2.opt.outerMode.keep')}</option>
        </select>
        {#if planner2.optOuter === 'custom'}
          <input class="field budget" type="number" min="0" step="10" bind:value={planner2.optOuterPoints} />
          <span class="hint">{t('v2.opt.outerLevel', { level: 200 + Math.max(0, Math.round(planner2.optOuterPoints || 0)) })}</span>
        {/if}
      </label>
      <button class="btn search" disabled={planner2.optimizing || !planner2.character} onclick={() => planner2.optimize()}>
        {planner2.optimizing ? t('v2.opt.searching', { s: elapsed.toFixed(1) }) : t('v2.opt.search')}
      </button>
      {#if o && !planner2.optimizing}
        <span class="hint">{t('v2.opt.stats', { n: o.evaluated.toLocaleString(), s: (o.elapsed_ms / 1000).toFixed(1) })}{o.truncated ? ` · ${t('v2.opt.truncated')}` : ''}</span>
      {/if}
      <span class="spacer"></span>
      <button class="btn" onclick={() => (planner2.view = null)}>{t('common.close')}</button>
    </header>
    <p class="hint">{t('v2.opt.intro')}</p>

    {#if planner2.optimizeError}<p class="error">{planner2.optimizeError}</p>{/if}

    {#if o}
      <!-- Not collapsible on purpose: the ranking stands on these assumptions. -->
      <section class="warn">
        <div class="wtitle">⚠ {t('v2.opt.warnTitle')}</div>
        {#if topShare >= 50}<p class="wmain">{t('v2.opt.warnSigils', { pct: topShare.toFixed(0) })}</p>{/if}
        <ul>{#each o.assumptions as a, k (k)}<li>{a}</li>{/each}</ul>
      </section>

      {#if stale}<p class="stale">{t('v2.opt.stale')}</p>{/if}

      <div class="body">
        <div class="results scroll">
          {@render card(o.baseline, 0, true)}
          {#each o.results as r, i (i + r.label)}
            {@render card(r, i, false)}
          {:else}
            <p class="hint">{t('v2.opt.none')}</p>
          {/each}
        </div>
        <aside class="side scroll">
          {#if rupObj}{@render rupture()}{/if}
          {#if healthObj}{@render health()}{/if}
          <div class="label">{t('v2.opt.priorities')}</div>
          <p class="hint">{t('v2.opt.prioritiesHint', { obj: t(`v2.objective.${o.objective}`) })}</p>
          {#each o.stat_priorities as p (p.tag)}
            {@const info = planner2.catalog?.attributes[p.tag]}
            <div class="prio">
              <span class="pname">{p.name || info?.name || p.tag.split('.').pop()}</span>
              <span class="pbar"><i style:width="{Math.min(100, (p.gain_pct / Math.max(1e-9, o.stat_priorities[0]?.gain_pct ?? 1)) * 100)}%"></i></span>
              <span class="gain">{prioGain(p.gain_pct)}</span>
            </div>
          {:else}
            <p class="hint">{t('v2.opt.noPriorities')}</p>
          {/each}
          {#if !healthObj}{@render health()}{/if}
          {#if !rupObj}{@render rupture()}{/if}
        </aside>
      </div>
    {:else if planner2.optimizing}
      <p class="hint">{t('v2.opt.searching', { s: elapsed.toFixed(1) })}</p>
    {/if}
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
  .top {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px 14px;
  }
  .title {
    font-family: var(--font-title);
    font-size: 20px;
    color: var(--gold-bright);
  }
  .obj {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .budget {
    width: 7em;
  }
  .obj .label {
    font-size: 10px;
  }
  .parts {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 12px;
    font-family: var(--font-ui);
    font-size: 13px;
  }
  .parts label {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    cursor: pointer;
  }
  .spacer {
    flex: 1;
  }
  .hint {
    font-family: var(--font-ui);
    font-size: 12.5px;
    color: var(--text-dim);
    margin: 0;
  }
  .error {
    color: var(--bad);
    font-family: var(--font-ui);
    margin: 0;
  }
  .warn {
    border: 1px solid #c9822f;
    border-left: 4px solid #e0912f;
    background: rgba(224, 145, 47, 0.1);
    padding: 8px 12px;
    font-family: var(--font-ui);
    font-size: 12px;
    max-height: 22vh;
    overflow-y: auto;
  }
  .wtitle {
    color: #f0b25a;
    font-weight: 700;
    font-size: 13.5px;
  }
  .wmain {
    margin: 4px 0;
    font-size: 13.5px;
    color: var(--text);
  }
  .warn ul {
    margin: 4px 0 0;
    padding-left: 18px;
    color: var(--text-dim);
    columns: 2 420px;
    column-gap: 28px;
  }
  .stale {
    margin: 0;
    font-family: var(--font-ui);
    font-size: 12.5px;
    color: #f0b25a;
  }
  .body {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: minmax(0, 1fr) 320px;
    gap: 16px;
  }
  .results {
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding-right: 6px;
  }
  .card {
    border: 1px solid var(--line);
    background: rgba(0, 0, 0, 0.22);
    padding: 8px 12px 10px;
  }
  .card.current {
    border-style: dashed;
    opacity: 0.9;
  }
  .card.applied {
    border-color: var(--gold);
  }
  .chead {
    display: flex;
    align-items: baseline;
    gap: 10px;
  }
  .rank {
    font-family: var(--font-title);
    color: var(--gold);
    font-size: 16px;
  }
  .clabel {
    font-family: var(--font-title);
    font-size: 17px;
    color: var(--text);
  }
  .value {
    font-family: var(--font-title);
    font-size: 20px;
    color: var(--gold-bright);
    font-variant-numeric: tabular-nums;
  }
  .gain {
    font-family: var(--font-ui);
    font-size: 12.5px;
    padding: 1px 8px;
    border-radius: 10px;
    border: 1px solid rgba(127, 211, 107, 0.5);
    color: var(--good);
    background: rgba(127, 211, 107, 0.08);
    white-space: nowrap;
  }
  .gain.neg {
    color: var(--bad);
    border-color: rgba(220, 90, 70, 0.5);
    background: rgba(220, 90, 70, 0.08);
  }
  .what {
    font-family: var(--font-ui);
    font-size: 13px;
    color: var(--text-dim);
    margin: 2px 0 6px;
  }
  .what b {
    color: var(--text);
    font-weight: 600;
  }
  .changes {
    margin: 0 0 6px;
    padding-left: 18px;
    font-size: 14px;
  }
  .chead-k {
    color: var(--gold);
    margin-right: 6px;
    font-family: var(--font-ui);
    font-size: 12.5px;
  }
  .times {
    color: var(--text-faint);
    font-family: var(--font-ui);
    font-size: 12px;
  }
  .split {
    display: flex;
    height: 10px;
    border: 1px solid var(--line);
    background: #0e0d0a;
    overflow: hidden;
  }
  .seg {
    height: 100%;
  }
  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: 2px 14px;
    margin-top: 4px;
    font-family: var(--font-ui);
    font-size: 12px;
    color: var(--text-dim);
  }
  .legend i {
    display: inline-block;
    width: 9px;
    height: 9px;
    margin-right: 5px;
    vertical-align: middle;
  }
  .legend b {
    color: var(--text);
    font-weight: 600;
  }
  .legend small {
    color: var(--text-faint);
  }
  .notes {
    margin: 6px 0 0;
    padding-left: 0;
    list-style: none;
    font-family: var(--font-ui);
    font-size: 12px;
    color: #f0b25a;
  }
  .more {
    margin-top: 6px;
    background: none;
    border: none;
    padding: 0;
    color: var(--gold);
    font-family: var(--font-ui);
    font-size: 12.5px;
    cursor: pointer;
  }
  .rot {
    width: 100%;
    margin-top: 4px;
    border-collapse: collapse;
    font-family: var(--font-ui);
    font-size: 12.5px;
  }
  .rot th {
    text-align: left;
    font-weight: 400;
    color: var(--text-faint);
    font-size: 11px;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    padding: 2px 6px;
  }
  .rot td {
    padding: 2px 6px;
    border-top: 1px solid rgba(74, 63, 40, 0.4);
    font-variant-numeric: tabular-nums;
  }
  .rot tr.idle td {
    color: var(--text-faint);
  }
  .ocs {
    margin-left: 6px;
    color: var(--text-faint);
    font-size: 11px;
  }
  .sub {
    margin-top: 6px;
    font-size: 11px;
  }
  .why {
    margin: 2px 0 0;
    padding-left: 18px;
    font-family: var(--font-ui);
    font-size: 12.5px;
    color: var(--text-dim);
  }
  footer {
    display: flex;
    justify-content: flex-end;
    align-items: center;
    gap: 10px;
    margin-top: 6px;
  }
  .side {
    min-height: 0;
    border-left: 1px solid var(--line);
    padding-left: 14px;
  }
  .side .label {
    font-size: 12px;
    margin-bottom: 4px;
  }
  .totals {
    display: flex;
    flex-wrap: wrap;
    gap: 2px 14px;
    margin: 0 0 6px;
    font-family: var(--font-ui);
    font-size: 12px;
    color: var(--text-faint);
  }
  .totals b {
    color: var(--text-dim);
    font-weight: 500;
  }
  .totals .main b {
    color: var(--gold);
  }
  .totals .gain {
    border: none;
    padding: 0;
    background: none;
    font-size: 12px;
  }
  .hp {
    margin-top: 4px;
  }
  .side .hp ~ .label:not(.sub) {
    margin-top: 14px;
  }
  .chain {
    width: 100%;
    border-collapse: collapse;
    font-family: var(--font-ui);
    font-size: 13px;
    margin-bottom: 4px;
  }
  .chain td {
    padding: 2px 4px;
    border-top: 1px solid rgba(74, 63, 40, 0.4);
  }
  .chain .num {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .chain tr.off td {
    color: var(--text-faint);
  }
  .chain tr.total td {
    color: var(--gold);
    border-top: 1px solid var(--line);
  }
  .chain tr.limit td {
    color: #f0b25a;
  }
  .rl {
    color: var(--text-dim);
    font-size: 11px;
  }
  .ropts {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 10px;
    margin: 6px 0;
    font-family: var(--font-ui);
    font-size: 12px;
    color: var(--text-dim);
  }
  .ropts label {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  .ropts input[type='number'] {
    width: 4.5em;
  }
  .btn.small {
    padding: 2px 10px;
    font-size: 12px;
  }
  .rtab {
    width: 100%;
    border-collapse: collapse;
    font-family: var(--font-ui);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
  }
  .rtab th {
    text-align: right;
    font-weight: 400;
    color: var(--text-faint);
    font-size: 10.5px;
    text-transform: uppercase;
    padding: 2px 4px;
  }
  .rtab td {
    text-align: right;
    padding: 2px 4px;
    border-top: 1px solid rgba(74, 63, 40, 0.4);
  }
  .rtab th:first-child,
  .rtab td:first-child {
    text-align: left;
  }
  .rtab small {
    color: var(--text-faint);
  }
  .rtab tr.dead td:nth-child(2) {
    color: var(--bad);
  }
  .rtab tr.slow td:nth-child(5) {
    color: var(--bad);
  }
  .rtab tr.mark td:first-child {
    color: var(--gold);
  }
  .prio {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 70px auto;
    gap: 8px;
    align-items: center;
    padding: 3px 0;
    font-size: 14px;
  }
  .pname {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .pbar {
    height: 6px;
    background: #0e0d0a;
    border: 1px solid var(--line);
  }
  .pbar i {
    display: block;
    height: 100%;
    background: var(--good);
  }
</style>
