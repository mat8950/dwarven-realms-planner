<script lang="ts">
  // The data in use decides the screens: the stance generation (data FORMAT 3, VM engine) or the oath
  // generation (FORMAT 4, native v2 engine, src/v2). Without data at all, the v1 screens show the setup.
  import AppV1 from './AppV1.svelte'
  import App2 from './v2/App2.svelte'
  import { api } from './lib/api'
  import { debug } from './lib/debug.svelte'
  import { t } from './lib/i18n.svelte'

  let generation = $state<1 | 2 | null>(null)
  api
    .generation()
    .then((g) => {
      debug.log('info', 'app', `game generation ${g}`)
      generation = g
    })
    .catch((e) => {
      debug.log('error', 'app', `generation unknown, generation 1 assumed: ${e}`)
      generation = 1
    })
</script>

{#if generation === 2}
  <App2 />
{:else if generation === 1}
  <AppV1 />
{:else}
  <div class="splash title">{t('app.loading')}</div>
{/if}

<style>
  .splash {
    margin: auto;
    padding-top: 40vh;
    text-align: center;
    font-size: 20px;
  }
</style>
