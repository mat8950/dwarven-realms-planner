<script lang="ts">
  // Main screen of the oath generation: top bar, paperdoll, item editor, stats/DPS, and the overlays (oath
  // trees, main tree, progression, inventory).
  import { untrack } from 'svelte'
  import DebugPanel from '../components/DebugPanel.svelte'
  import { debug } from '../lib/debug.svelte'
  import { t } from '../lib/i18n.svelte'
  import { planner2 } from './store2.svelte'
  import Inventory2 from './components/Inventory2.svelte'
  import ItemEditor2 from './components/ItemEditor2.svelte'
  import OathView from './components/OathView.svelte'
  import Optimizer2 from './components/Optimizer2.svelte'
  import Paperdoll2 from './components/Paperdoll2.svelte'
  import Progress2 from './components/Progress2.svelte'
  import SkillTree2 from './components/SkillTree2.svelte'
  import StatsPanel2 from './components/StatsPanel2.svelte'
  import TopBar2 from './components/TopBar2.svelte'

  void planner2.init()

  // Recompute whenever the build or the situation changes (debounced); the gains follow once it settles.
  let timer: ReturnType<typeof setTimeout> | undefined
  let atimer: ReturnType<typeof setTimeout> | undefined
  const key = $derived(planner2.character ? `${planner2.character.save}|${planner2.buildKey()}` : '')
  $effect(() => {
    void key
    clearTimeout(timer)
    timer = setTimeout(() => planner2.recompute(), 40)
    clearTimeout(atimer)
    atimer = setTimeout(() => planner2.analyze().then(() => planner2.analyzeView()), 600)
  })
  // Opening a view (or another progression tab) measures its choices for the current build.
  $effect(() => {
    void [planner2.view, planner2.progressTab]
    untrack(() => void planner2.analyzeView())
  })
</script>

<main>
  <TopBar2 />
  <DebugPanel />
  {#if planner2.character && planner2.catalog}
    {#if planner2.view === 'oath'}<OathView />{/if}
    {#if planner2.view === 'tree'}<SkillTree2 />{/if}
    {#if planner2.view === 'progress'}<Progress2 />{/if}
    {#if planner2.view === 'inventory'}<Inventory2 />{/if}
    {#if planner2.view === 'optimize'}<Optimizer2 />{/if}
  {/if}
  {#if planner2.loading}
    <div class="splash title">{t('app.loading')}</div>
  {:else if !planner2.character && planner2.error}
    <div class="splash"><div class="title">{t('app.error')}</div><pre>{planner2.error}</pre></div>
  {:else}
    <div class="grid">
      <Paperdoll2 />
      <ItemEditor2 />
      <StatsPanel2 />
    </div>
    {#if planner2.error}<button class="err" title={t('app.openDebug')} onclick={() => (debug.open = true)}>{planner2.error}</button>{/if}
  {/if}
</main>

<style>
  main {
    height: 100%;
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 14px;
  }
  .grid {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: auto minmax(340px, 1fr) minmax(420px, 480px);
    gap: 14px;
  }
  .splash {
    margin: auto;
    text-align: center;
    font-size: 20px;
  }
  .splash pre {
    font-size: 13px;
    color: var(--bad);
    white-space: pre-wrap;
    max-width: 800px;
  }
  .err {
    position: fixed;
    bottom: 12px;
    left: 50%;
    transform: translateX(-50%);
    background: #3a1712;
    border: 1px solid var(--bad);
    color: #ffd8cf;
    padding: 8px 14px;
    font-family: var(--font-ui);
    max-width: 80%;
    cursor: pointer;
    z-index: 800;
  }
</style>
