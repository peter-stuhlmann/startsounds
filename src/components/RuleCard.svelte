<!-- A program with its start and exit sounds: one "channel" of the mixing desk. -->
<script lang="ts">
  import type { AppState } from '../lib/app-state.svelte';
  import {
    setMuteWhilePlaying,
    setSound,
    slotKey,
    soundOf,
    SLOTS,
    type SoundSlot,
  } from '../lib/settings';
  import type { Rule, SoundSpec } from '../lib/types';
  import SoundEditor from './SoundEditor.svelte';

  interface Props {
    app: AppState;
    rule: Rule;
    /** Channel number shown on the card. */
    channel: number;
    onremove: () => void;
  }

  let { app, rule, channel, onremove }: Props = $props();

  const uid = $props.id();
  const headingId = `${uid}-heading`;
  const muteId = `${uid}-mute`;
  const muteHintId = `${uid}-mute-hint`;

  let heading: HTMLHeadingElement;

  const profileId = $derived(app.activeProfile.id);
  const name = $derived(rule.program.displayName);
  const muteHint = $derived(
    app.capabilities.canMute
      ? rule.onStart === null
        ? 'Geht nur, wenn beim Start ein Sound spielt.'
        : null
      : (app.capabilities.muteUnavailableReason ?? 'Auf diesem System geht das leider nicht.'),
  );

  /** Without a start sound nothing is muted; switching it on again restores the box. */
  let muteRemembered = false;

  /** Moves the focus to the card, e.g. after it was added. */
  export function focus(): void {
    heading.focus();
  }

  function changeSound(slot: SoundSlot, sound: SoundSpec | null): void {
    const restoreMute = slot === 'start' && rule.onStart === null && muteRemembered;
    if (slot === 'start' && sound === null) {
      muteRemembered = rule.muteWhilePlaying;
    }
    app.update((settings) => {
      const changed = setSound(settings, profileId, rule.id, slot, sound);
      return restoreMute ? setMuteWhilePlaying(changed, profileId, rule.id, true) : changed;
    });
  }

  function changeMute(mute: boolean): void {
    app.update((settings) => setMuteWhilePlaying(settings, profileId, rule.id, mute));
  }
</script>

<article class="rule" aria-labelledby={headingId}>
  <div class="rule__header">
    <span class="rule__channel" aria-hidden="true">CH {channel}</span>
    <h3 bind:this={heading} id={headingId} class="rule__name" tabindex="-1">{name}</h3>
    <p class="rule__program">
      <span class="visually-hidden">Programmkennung:</span>
      <code>{rule.program.id}</code>
    </p>
  </div>

  <div class="rule__slots">
    {#each SLOTS as slot (slot)}
      {@const key = slotKey(rule.id, slot)}
      <SoundEditor
        zone={key}
        {slot}
        programName={name}
        sound={soundOf(rule, slot)}
        builtinSounds={app.builtinSounds}
        testing={app.activeTest === key}
        playing={app.playing}
        dropActive={app.dropZone === key}
        onchange={(sound: SoundSpec | null) => {
          changeSound(slot, sound);
        }}
        ontest={(sound: SoundSpec) => app.testSound(key, sound)}
        onstop={() => app.stopSound()}
      />
    {/each}
  </div>

  <div class="rule__footer">
    <div class="rule__mute">
      <div class="check">
        <input
          id={muteId}
          type="checkbox"
          checked={rule.muteWhilePlaying}
          disabled={muteHint !== null}
          aria-describedby={muteHint === null ? undefined : muteHintId}
          onchange={(event) => {
            changeMute(event.currentTarget.checked);
          }}
        />
        <label for={muteId}>
          Programm <span class="visually-hidden">{name}</span> stummschalten, solange der Start-Sound
          läuft
        </label>
      </div>
      {#if muteHint !== null}
        <p id={muteHintId} class="hint rule__mute-hint">{muteHint}</p>
      {/if}
    </div>
    <button
      type="button"
      class="button button--danger"
      aria-label="{name} entfernen"
      onclick={onremove}
    >
      Entfernen
    </button>
  </div>
</article>

<style>
  .rule {
    display: grid;
    gap: var(--space-4);
    padding: var(--space-5);
    background: var(--color-surface);
    border: var(--border-thick) solid var(--color-line-strong);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-hard);
  }

  .rule__header {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: var(--space-2) var(--space-3);
  }

  .rule__channel {
    padding: 0 var(--space-2);
    border: var(--border-thin) solid var(--color-line-strong);
    border-radius: var(--radius-sm);
    font-family: var(--font-mono);
    font-size: var(--text-xs);
    font-weight: var(--weight-strong);
  }

  .rule__name {
    font-size: var(--text-xl);
    overflow-wrap: anywhere;
  }

  .rule__program {
    color: var(--color-ink-muted);
    font-size: var(--text-sm);
    overflow-wrap: anywhere;
  }

  .rule__slots {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 17rem), 1fr));
    gap: var(--space-4);
  }

  .rule__footer {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--space-3) var(--space-5);
  }

  .rule__mute {
    display: grid;
    flex: 1 1 18rem;
    gap: var(--space-1);
  }

  .rule__mute-hint {
    padding-inline-start: calc(var(--check-size) + var(--space-3));
  }

  @media (forced-colors: active) {
    .rule,
    .rule__channel {
      border-color: CanvasText;
    }
  }
</style>
