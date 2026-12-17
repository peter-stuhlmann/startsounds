<!--
  Records a global hotkey: press "Aufnehmen", then the key combination. Escape cancels,
  Tab leaves the field as usual.
-->
<script lang="ts">
  import { describeAccelerator, interpretKeyPress, type KeyLabels } from '../lib/hotkeys';
  import type { Platform } from '../lib/types';

  interface Props {
    label: string;
    value: string | null;
    platform: Platform;
    keyLabels: KeyLabels;
    error: string | null;
    onchange: (accelerator: string | null) => void;
  }

  let { label, value, platform, keyLabels, error, onchange }: Props = $props();

  const uid = $props.id();
  const labelId = `${uid}-label`;
  const valueId = `${uid}-value`;
  const errorId = `${uid}-error`;

  let recordButton: HTMLButtonElement;
  let recording = $state(false);
  let status = $state('');

  const shown = $derived(value === null ? null : describeAccelerator(value, platform, keyLabels));
  const example = $derived(
    describeAccelerator('CommandOrControl+Alt+KeyS', platform, keyLabels).spoken,
  );
  const modifierHint = $derived(
    platform === 'macos'
      ? 'Nimm Befehl (⌘), Control (⌃) oder Wahl (⌥) dazu. Nur F1 bis F24 gehen auch allein.'
      : 'Nimm Strg oder Alt dazu. Nur F1 bis F24 gehen auch allein.',
  );
  const typesCharacterHint = $derived(
    platform === 'macos'
      ? 'Wahl (⌥) mit dieser Taste tippt ein Zeichen. Nimm Befehl (⌘) oder Control (⌃) dazu.'
      : 'Strg + Alt mit dieser Taste tippt auf manchen Tastaturen ein Zeichen wie @ oder €. Nimm Umschalt dazu.',
  );

  $effect(() => {
    if (error !== null) {
      // "Neues Tastenkürzel: …" would contradict the error.
      status = '';
    }
  });

  function startRecording(): void {
    recording = true;
    status = `Drück jetzt die Tastenkombination, zum Beispiel ${example}. Escape bricht ab.`;
  }

  function stopRecording(message: string): void {
    recording = false;
    status = message;
  }

  function handleKeydown(event: KeyboardEvent): void {
    if (!recording) {
      return;
    }
    const result = interpretKeyPress(event, platform, keyLabels);
    if (result.kind === 'pass') {
      return;
    }
    event.preventDefault();
    switch (result.kind) {
      case 'cancel':
        stopRecording('Aufnahme abgebrochen.');
        break;
      case 'needs-modifier':
        status = modifierHint;
        break;
      case 'types-character':
        status = typesCharacterHint;
        break;
      case 'alt-graph':
        status = 'AltGr tippt Zeichen wie @ oder € und geht deshalb nicht. Nimm Strg oder Alt.';
        break;
      case 'unsupported':
        status =
          'Diese Taste geht nicht. Nimm einen Buchstaben, eine Ziffer, F1 bis F24 oder eine Taste wie Leertaste oder Pfeil.';
        break;
      case 'accelerator':
        stopRecording(
          `Neues Tastenkürzel: ${describeAccelerator(result.accelerator, platform, keyLabels).spoken}.`,
        );
        onchange(result.accelerator);
        break;
      case 'waiting':
        break;
    }
  }

  function clear(): void {
    stopRecording('Tastenkürzel entfernt.');
    onchange(null);
    // "Entfernen" is disabled now; keep the focus in the field.
    recordButton.focus();
  }
</script>

<div class="hotkey" role="group" aria-labelledby={labelId}>
  <span id={labelId} class="hotkey__label">{label}</span>
  <span id={valueId} class="hotkey__value">
    {#if shown}
      <kbd class="hotkey__keys" aria-hidden="true">{shown.visual}</kbd>
      <span class="visually-hidden">{shown.spoken}</span>
    {:else}
      <span class="hint">Kein Tastenkürzel</span>
    {/if}
  </span>
  <div class="hotkey__actions">
    <button
      bind:this={recordButton}
      type="button"
      class="button"
      class:hotkey__record--active={recording}
      aria-describedby={error ? `${valueId} ${errorId}` : valueId}
      onclick={() => {
        if (recording) {
          stopRecording('Aufnahme abgebrochen.');
        } else {
          startRecording();
        }
      }}
      onkeydown={handleKeydown}
      onblur={() => {
        if (recording) {
          stopRecording('');
        }
      }}
    >
      {recording ? 'Drück die Tasten …' : 'Aufnehmen'}<span class="visually-hidden">: {label}</span>
    </button>
    <button type="button" class="button button--quiet" disabled={value === null} onclick={clear}>
      Entfernen<span class="visually-hidden">: {label}</span>
    </button>
  </div>
  <p class="hotkey__status hint" role="status">{status}</p>
  {#if error}
    <p id={errorId} class="field-error">{error}</p>
  {/if}
</div>

<style>
  .hotkey {
    display: grid;
    grid-template-columns: minmax(10rem, 1fr) auto;
    align-items: center;
    gap: var(--space-2) var(--space-4);
    padding-block: var(--space-3);
    border-block-end: var(--border-thin) dashed var(--color-line);
  }

  .hotkey__label {
    font-weight: var(--weight-strong);
  }

  .hotkey__value {
    justify-self: end;
  }

  .hotkey__keys {
    display: inline-block;
    padding: var(--space-1) var(--space-3);
    border: var(--border-thin) solid var(--color-line-strong);
    border-block-end-width: 0.25rem;
    border-radius: var(--radius-sm);
    background: var(--color-sunken);
    font-weight: var(--weight-strong);
    font-size: var(--text-md);
  }

  .hotkey__actions {
    display: flex;
    flex-wrap: wrap;
    grid-column: 1 / -1;
    gap: var(--space-2);
  }

  .hotkey__record--active {
    background: var(--color-magenta);
    color: var(--color-on-magenta);
  }

  .hotkey__status,
  .field-error {
    grid-column: 1 / -1;
  }

  @media (max-width: 30rem) {
    .hotkey {
      grid-template-columns: 1fr;
    }

    .hotkey__value {
      justify-self: start;
    }
  }

  @media (forced-colors: active) {
    .hotkey__keys {
      border-color: CanvasText;
    }

    .hotkey__record--active {
      background: Highlight;
      color: HighlightText;
    }
  }
</style>
