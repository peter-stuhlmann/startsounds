<!-- Hotkeys and autostart. -->
<script lang="ts">
  import type { AppState } from '../lib/app-state.svelte';
  import HotkeyRecorder from './HotkeyRecorder.svelte';

  interface Props {
    app: AppState;
  }

  let { app }: Props = $props();

  const uid = $props.id();
  const ids = {
    heading: `${uid}-heading`,
    autostart: `${uid}-autostart`,
    autostartHint: `${uid}-autostart-hint`,
  };

  const autostartHint = $derived(
    app.autostartError ??
      (app.autostart === null ? 'Der Autostart lässt sich gerade nicht abfragen.' : null),
  );
</script>

<section class="general panel" aria-labelledby={ids.heading}>
  <h2 id={ids.heading} class="section-title">Allgemein</h2>

  <h3 class="general__title">Tastenkürzel</h3>
  {#if app.capabilities.globalHotkeys}
    <HotkeyRecorder
      label="Sound stoppen"
      value={app.settings.hotkeys.stopSound}
      platform={app.capabilities.platform}
      keyLabels={app.keyLabels}
      error={app.hotkeyErrors.stopSound}
      onchange={(accelerator: string | null) => {
        app.setHotkey('stopSound', accelerator);
      }}
    />
    <HotkeyRecorder
      label="Ruhemodus umschalten"
      value={app.settings.hotkeys.toggleQuiet}
      platform={app.capabilities.platform}
      keyLabels={app.keyLabels}
      error={app.hotkeyErrors.toggleQuiet}
      onchange={(accelerator: string | null) => {
        app.setHotkey('toggleQuiet', accelerator);
      }}
    />
  {:else}
    <p class="general__note">
      Auf diesem System kann SoundStarter keine Tastenkürzel für alle Programme belegen. Leg sie
      einfach in den Systemeinstellungen an – mit dem Befehl <code>soundstarter --stop</code> zum
      Stoppen des Sounds und <code>soundstarter --toggle-quiet</code> für den Ruhemodus.
    </p>
  {/if}

  <h3 class="general__title">System</h3>
  <div class="check">
    <input
      id={ids.autostart}
      type="checkbox"
      checked={app.autostart === true}
      disabled={app.autostart === null}
      aria-describedby={autostartHint === null ? undefined : ids.autostartHint}
      onchange={(event) => app.setAutostart(event.currentTarget.checked)}
    />
    <label for={ids.autostart}>Mit dem System starten</label>
  </div>
  {#if autostartHint !== null}
    <p id={ids.autostartHint} class={app.autostartError === null ? 'hint' : 'field-error'}>
      {autostartHint}
    </p>
  {/if}
</section>

<style>
  .general {
    display: grid;
    gap: var(--space-3);
  }

  .general .section-title {
    margin-block-end: 0;
  }

  .general__title {
    margin-block-start: var(--space-3);
    font-size: var(--text-lg);
  }

  .general__note {
    padding: var(--space-3) var(--space-4);
    border-inline-start: 0.375rem solid var(--color-accent);
    border-radius: var(--radius-sm);
    background: var(--color-sunken);
  }

  .general__note code {
    font-weight: var(--weight-strong);
    overflow-wrap: anywhere;
  }
</style>
