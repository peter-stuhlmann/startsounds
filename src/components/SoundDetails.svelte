<!-- Source, volume, maximum duration and test button of a sound that is switched on. -->
<script lang="ts">
  import { pickSoundFile } from '../lib/api';
  import { fileName } from '../lib/files';
  import { MAX_SECONDS_LIMIT, parseMaxSeconds } from '../lib/settings';
  import type { BuiltinSound, SoundSource, SoundSpec } from '../lib/types';
  import Equalizer from './Equalizer.svelte';

  interface Props {
    /** Completes the control names, e.g. "beim Start von Microsoft Teams". */
    context: string;
    sound: SoundSpec;
    builtinSounds: readonly BuiltinSound[];
    /** This editor started the test sound that is playing now. */
    testing: boolean;
    playing: boolean;
    onchange: (sound: SoundSpec) => void;
    ontest: (sound: SoundSpec) => void;
    onstop: () => void;
  }

  let { context, sound, builtinSounds, testing, playing, onchange, ontest, onstop }: Props =
    $props();

  const FILE_OPTION = 'file';
  const uid = $props.id();
  const ids = {
    source: `${uid}-source`,
    file: `${uid}-file`,
    volume: `${uid}-volume`,
    seconds: `${uid}-seconds`,
    secondsHint: `${uid}-seconds-hint`,
    secondsError: `${uid}-seconds-error`,
  };

  /** "Eigene Datei …" can be chosen before a file is picked; settings change only then. */
  let choosingFile = $state(false);
  const selectedSource = $derived(choosingFile ? FILE_OPTION : optionFor(sound.source));
  const filePath = $derived(sound.source.kind === 'file' ? sound.source.path : null);
  const waitingForFile = $derived(selectedSource === FILE_OPTION && filePath === null);

  /** The field may hold an invalid draft; only valid durations reach the settings. */
  let secondsText = $derived(String(sound.maxSeconds));
  const secondsInvalid = $derived(parseMaxSeconds(secondsText) === null);

  function optionFor(source: SoundSource): string {
    return source.kind === 'file' ? FILE_OPTION : source.id;
  }

  function chooseSource(value: string): void {
    choosingFile = value === FILE_OPTION;
    const builtin = builtinSounds.find(({ id }) => id === value);
    if (builtin !== undefined) {
      onchange({ ...sound, source: { kind: 'builtin', id: builtin.id } });
    }
  }

  async function chooseFile(): Promise<void> {
    const path = await pickSoundFile();
    if (path !== null) {
      onchange({ ...sound, source: { kind: 'file', path } });
    }
  }

  function editSeconds(value: string): void {
    secondsText = value;
    const seconds = parseMaxSeconds(value);
    if (seconds !== null && seconds !== sound.maxSeconds) {
      onchange({ ...sound, maxSeconds: seconds });
    }
  }
</script>

<div class="field">
  <label class="field__label" for={ids.source}>
    Sound <span class="visually-hidden">{context}</span>
  </label>
  <select
    id={ids.source}
    class="input"
    value={selectedSource}
    onchange={(event) => {
      chooseSource(event.currentTarget.value);
    }}
  >
    <optgroup label="Mitgeliefert">
      {#each builtinSounds as builtin (builtin.id)}
        <option value={builtin.id}>{builtin.name}</option>
      {/each}
    </optgroup>
    <option value={FILE_OPTION}>Eigene Datei …</option>
  </select>
</div>

{#if selectedSource === FILE_OPTION}
  <div class="details__file">
    <p id={ids.file} class="details__file-name" title={filePath ?? undefined}>
      {filePath === null ? 'Noch keine Datei gewählt' : fileName(filePath)}
    </p>
    <button type="button" class="button" aria-describedby={ids.file} onclick={chooseFile}>
      Datei wählen … <span class="visually-hidden">für den Sound {context}</span>
    </button>
    <p class="hint">Du kannst eine Sounddatei auch hierher ziehen.</p>
  </div>
{/if}

<div class="field">
  <label class="field__label" for={ids.volume}>
    Lautstärke <span class="visually-hidden">{context}</span>
  </label>
  <div class="details__fader">
    <input
      id={ids.volume}
      class="fader"
      type="range"
      min="0"
      max="100"
      step="1"
      value={sound.volumePercent}
      aria-valuetext="{sound.volumePercent} Prozent"
      oninput={(event) => {
        onchange({ ...sound, volumePercent: event.currentTarget.valueAsNumber });
      }}
    />
    <!-- aria-valuetext already speaks the value; an <output> would be read a second time. -->
    <output class="details__level" for={ids.volume} aria-hidden="true">
      {sound.volumePercent} %
    </output>
  </div>
</div>

<div class="field">
  <label class="field__label" for={ids.seconds}>
    Höchstens (Sekunden) <span class="visually-hidden">{context}</span>
  </label>
  <input
    id={ids.seconds}
    class="input details__seconds"
    type="number"
    inputmode="numeric"
    min="0"
    max={MAX_SECONDS_LIMIT}
    step="1"
    value={secondsText}
    aria-invalid={secondsInvalid}
    aria-describedby={secondsInvalid ? `${ids.secondsHint} ${ids.secondsError}` : ids.secondsHint}
    oninput={(event) => {
      editSeconds(event.currentTarget.value);
    }}
    onblur={() => {
      secondsText = String(sound.maxSeconds);
    }}
  />
  <p id={ids.secondsHint} class="hint">0 = ganz abspielen</p>
  <p id={ids.secondsError} class="field-error" aria-live="polite">
    {#if secondsInvalid}Bitte eine ganze Zahl von 0 bis {MAX_SECONDS_LIMIT}.{/if}
  </p>
</div>

<div class="details__test">
  <button
    type="button"
    class="button details__pad"
    class:details__pad--stop={testing}
    aria-label={testing ? `Sound ${context} stoppen` : `Sound ${context} testen`}
    disabled={waitingForFile}
    onclick={() => {
      if (testing) {
        onstop();
      } else {
        ontest(sound);
      }
    }}
  >
    <span aria-hidden="true">{testing ? '■' : '▶'}</span>
    {testing ? 'Stoppen' : 'Testen'}
  </button>
  <Equalizer playing={testing && playing} size="small" />
</div>

<style>
  .details__file {
    display: grid;
    gap: var(--space-2);
    justify-items: start;
  }

  .details__file-name {
    max-inline-size: 100%;
    overflow-wrap: anywhere;
    font-family: var(--font-mono);
    font-size: var(--text-sm);
  }

  .details__fader {
    display: flex;
    align-items: center;
    gap: var(--space-3);
  }

  .details__level {
    min-inline-size: 4.5ch;
    font-family: var(--font-mono);
    font-weight: var(--weight-strong);
    text-align: end;
  }

  .details__seconds {
    max-inline-size: 8rem;
  }

  .details__test {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-3);
  }

  .details__pad {
    min-inline-size: 7.5rem;
    background: var(--color-tangerine);
    color: var(--color-on-tangerine);
  }

  .details__pad--stop {
    background: var(--color-magenta);
    color: var(--color-on-magenta);
  }

  /* The volume slider looks like a mixing desk fader. */
  .fader {
    flex: 1;
    min-inline-size: 6rem;
    block-size: 2.25rem;
    margin: 0;
    background: transparent;
    appearance: none;
    cursor: pointer;
  }

  .fader::-webkit-slider-runnable-track {
    block-size: 0.375rem;
    border-radius: var(--radius-pill);
    background: var(--color-line);
  }

  .fader::-moz-range-track {
    block-size: 0.375rem;
    border-radius: var(--radius-pill);
    background: var(--color-line);
  }

  .fader::-webkit-slider-thumb {
    inline-size: 1.25rem;
    block-size: 2rem;
    margin-block-start: -0.8125rem;
    border: var(--border-thin) solid var(--color-line-strong);
    border-radius: 0.3125rem;
    background:
      linear-gradient(var(--color-line-strong), var(--color-line-strong)) center / 100% 0.125rem
        no-repeat,
      var(--color-tangerine);
    appearance: none;
  }

  .fader::-moz-range-thumb {
    inline-size: 1.25rem;
    block-size: 2rem;
    border: var(--border-thin) solid var(--color-line-strong);
    border-radius: 0.3125rem;
    background:
      linear-gradient(var(--color-line-strong), var(--color-line-strong)) center / 100% 0.125rem
        no-repeat,
      var(--color-tangerine);
  }

  @media (forced-colors: active) {
    .fader {
      appearance: auto;
    }
  }
</style>
