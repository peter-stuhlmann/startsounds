<!-- Loads the settings, then shows the settings window. -->
<script lang="ts">
  import Equalizer from './components/Equalizer.svelte';
  import SettingsWindow from './components/SettingsWindow.svelte';
  import { errorMessage } from './lib/api';
  import { loadAppState } from './lib/app-state.svelte';

  let loading = $state.raw(loadAppState());
</script>

{#await loading}
  <div class="splash" role="status">
    <Equalizer playing={true} size="large" />
    <p>Einstellungen werden geladen …</p>
  </div>
{:then app}
  <SettingsWindow {app} />
{:catch error}
  <main class="splash">
    <h1>Hoppla.</h1>
    <p role="alert">
      Die Einstellungen lassen sich nicht laden: {errorMessage(error, 'Unbekannter Fehler.')}
    </p>
    <button
      type="button"
      class="button button--primary"
      onclick={() => {
        loading = loadAppState();
      }}
    >
      Erneut versuchen
    </button>
  </main>
{/await}

<style>
  .splash {
    display: grid;
    justify-items: center;
    align-content: center;
    gap: var(--space-4);
    min-block-size: 100vh;
    padding: var(--space-5);
    text-align: center;
  }
</style>
