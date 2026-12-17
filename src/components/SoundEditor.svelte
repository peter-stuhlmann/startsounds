<!--
  One sound of a rule ("Beim Start" or "Beim Schließen"): switch it on or off and edit
  it. The whole box is a drop zone for sound files.
-->
<script lang="ts">
  import { createDefaultSound, type SoundSlot } from '../lib/settings';
  import { SLOT_TEXT } from '../lib/text';
  import type { BuiltinSound, SoundSpec } from '../lib/types';
  import SoundDetails from './SoundDetails.svelte';

  interface Props {
    /** Slot key; marks the editor as drop zone (see lib/drop-zone.ts). */
    zone: string;
    slot: SoundSlot;
    programName: string;
    sound: SoundSpec | null;
    builtinSounds: readonly BuiltinSound[];
    /** This editor started the test sound that is playing now. */
    testing: boolean;
    playing: boolean;
    /** Files are dragged over this editor. */
    dropActive: boolean;
    onchange: (sound: SoundSpec | null) => void;
    ontest: (sound: SoundSpec) => void;
    onstop: () => void;
  }

  let {
    zone,
    slot,
    programName,
    sound,
    builtinSounds,
    testing,
    playing,
    dropActive,
    onchange,
    ontest,
    onstop,
  }: Props = $props();

  const uid = $props.id();
  const enabledId = `${uid}-enabled`;
  const text = $derived(SLOT_TEXT[slot]);
  const context = $derived(`${text.phrase} von ${programName}`);

  /** Kept when the sound is switched off, so switching it on again restores it. */
  let remembered: SoundSpec | null = null;

  function toggle(on: boolean): void {
    if (on) {
      onchange(remembered ?? createDefaultSound());
    } else {
      remembered = sound;
      onchange(null);
    }
  }
</script>

<fieldset class="sound sound--{slot}" class:sound--drop={dropActive} data-drop-zone={zone}>
  <legend class="sound__legend">
    <span class="sound__icon" aria-hidden="true">{slot === 'start' ? '▲' : '▼'}</span>
    {text.legend}
  </legend>

  {#if dropActive}
    <p class="sound__drop-badge" aria-hidden="true">Hier loslassen</p>
  {/if}

  <div class="check">
    <input
      id={enabledId}
      type="checkbox"
      checked={sound !== null}
      onchange={(event) => {
        toggle(event.currentTarget.checked);
      }}
    />
    <label for={enabledId}>
      Sound abspielen <span class="visually-hidden">{context}</span>
    </label>
  </div>

  {#if sound}
    <SoundDetails
      {context}
      {sound}
      {builtinSounds}
      {testing}
      {playing}
      {onchange}
      {ontest}
      {onstop}
    />
  {/if}
</fieldset>

<style>
  .sound {
    position: relative;
    display: grid;
    gap: var(--space-4);
    align-content: start;
    min-inline-size: 0;
    margin: 0;
    padding: var(--space-5) var(--space-4) var(--space-4);
    border: var(--border-thin) solid var(--color-line);
    border-radius: var(--radius-md);
    background: var(--color-sunken);
  }

  .sound--drop {
    border: var(--border-thick) dashed var(--color-magenta);
    background: var(--color-highlight);
  }

  .sound__legend {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    padding: var(--space-1) var(--space-3);
    border: var(--border-thin) solid var(--color-line-strong);
    border-radius: var(--radius-pill);
    background: var(--color-tangerine);
    color: var(--color-on-tangerine);
    font-family: var(--font-display);
    font-weight: var(--weight-display);
  }

  .sound--exit .sound__legend {
    background: var(--color-magenta);
    color: var(--color-on-magenta);
  }

  .sound__icon {
    font-size: 0.75em;
  }

  .sound__drop-badge {
    position: absolute;
    inset-block-start: var(--space-2);
    inset-inline-end: var(--space-3);
    padding: 0 var(--space-2);
    border-radius: var(--radius-pill);
    background: var(--color-magenta);
    color: var(--color-on-magenta);
    font-size: var(--text-sm);
    font-weight: var(--weight-strong);
  }

  @media (forced-colors: active) {
    .sound,
    .sound__legend {
      border-color: CanvasText;
    }

    .sound--drop {
      border-color: Highlight;
    }
  }
</style>
