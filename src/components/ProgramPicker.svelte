<!--
  Dialog for adding a program: search the running programs (ARIA combobox with a
  listbox) or pick a program file. `show()` opens it; `onclose` reports the result.
-->
<script lang="ts">
  import { errorMessage, listRunningPrograms, pickProgramFile, programFromPath } from '../lib/api';
  import { filterPrograms, moveActiveIndex, sortPrograms } from '../lib/programs';
  import { programKey } from '../lib/settings';
  import type { Platform, Program } from '../lib/types';

  interface Props {
    platform: Platform;
    /** Lower-case ids of the programs that are already in the profile. */
    takenIds: ReadonlySet<string>;
    /** Called when the dialog has closed: with the chosen program, or `null` if cancelled. */
    onclose: (program: Program | null) => void;
  }

  let { platform, takenIds, onclose }: Props = $props();

  const uid = $props.id();
  const ids = {
    title: `${uid}-title`,
    description: `${uid}-description`,
    search: `${uid}-search`,
    listbox: `${uid}-listbox`,
  };

  let dialog: HTMLDialogElement;
  let searchInput: HTMLInputElement;

  type Loading = { state: 'loading' } | { state: 'ready' } | { state: 'failed'; message: string };

  let loading: Loading = $state.raw({ state: 'loading' });
  let programs: Program[] = $state.raw([]);
  let query = $state('');
  let activeIndex = $state(-1);
  let notice = $state('');
  let chosen: Program | null = null;

  const matches = $derived(filterPrograms(programs, query));
  const activeOption = $derived(matches[activeIndex]);
  const listStatus = $derived(describeList(loading, programs.length, matches.length, query));

  export function show(): void {
    query = '';
    activeIndex = -1;
    notice = '';
    chosen = null;
    dialog.showModal();
    searchInput.focus();
    void loadPrograms();
  }

  async function loadPrograms(): Promise<void> {
    loading = { state: 'loading' };
    try {
      programs = sortPrograms(await listRunningPrograms());
      loading = { state: 'ready' };
    } catch (error) {
      loading = { state: 'failed', message: errorMessage(error, 'Unbekannter Fehler.') };
    }
  }

  function describeList(current: Loading, total: number, shown: number, search: string): string {
    if (current.state !== 'ready') {
      return current.state === 'loading' ? 'Suche laufende Programme …' : '';
    }
    if (total === 0) {
      return 'Gerade laufen keine Programme, die ich erkenne.';
    }
    if (shown === 0) {
      return `Kein laufendes Programm passt zu „${search.trim()}“.`;
    }
    return shown === 1 ? '1 Programm' : `${String(shown)} Programme`;
  }

  function isTaken(program: Program): boolean {
    return takenIds.has(programKey(program.id));
  }

  function choose(program: Program): void {
    if (isTaken(program)) {
      notice = `${program.displayName} ist schon in diesem Profil.`;
      return;
    }
    chosen = program;
    dialog.close();
  }

  async function chooseFile(): Promise<void> {
    notice = '';
    try {
      const path = await pickProgramFile(platform);
      if (path !== null) {
        choose(await programFromPath(path));
      }
    } catch (error) {
      notice = errorMessage(error, 'Mit dieser Datei kann ich leider nichts anfangen.');
    }
  }

  function handleKeydown(event: KeyboardEvent): void {
    if (event.key === 'Enter') {
      event.preventDefault();
      if (activeOption !== undefined) {
        choose(activeOption);
      }
      return;
    }
    const next = moveActiveIndex(event.key, activeIndex, matches.length);
    if (next !== null) {
      event.preventDefault();
      activeIndex = next;
      document.getElementById(optionId(next))?.scrollIntoView({ block: 'nearest' });
    }
  }

  function optionId(index: number): string {
    return `${uid}-option-${String(index)}`;
  }

  function handleClose(): void {
    const program = chosen;
    chosen = null;
    onclose(program);
  }
</script>

<dialog
  bind:this={dialog}
  class="picker"
  aria-labelledby={ids.title}
  aria-describedby={ids.description}
  onclose={handleClose}
  oncancel={(event) => {
    event.preventDefault();
    dialog.close();
  }}
>
  <h2 id={ids.title} class="picker__title">Programm hinzufügen</h2>
  <p id={ids.description} class="hint">
    Such ein laufendes Programm aus oder wähle eine Programmdatei.
  </p>

  <div class="field">
    <label class="field__label" for={ids.search}>Laufende Programme durchsuchen</label>
    <input
      bind:this={searchInput}
      id={ids.search}
      class="input"
      type="text"
      role="combobox"
      autocomplete="off"
      spellcheck="false"
      aria-autocomplete="list"
      aria-expanded={matches.length > 0}
      aria-controls={ids.listbox}
      aria-activedescendant={activeOption === undefined ? undefined : optionId(activeIndex)}
      bind:value={query}
      oninput={() => {
        activeIndex = -1;
      }}
      onkeydown={handleKeydown}
    />
  </div>

  <p class="picker__status" role="status">{listStatus}</p>

  {#if loading.state === 'failed'}
    <div class="picker__error" role="alert">
      <p class="field-error">Die laufenden Programme lassen sich nicht laden: {loading.message}</p>
      <button type="button" class="button" onclick={loadPrograms}>Erneut versuchen</button>
    </div>
  {/if}

  <ul
    id={ids.listbox}
    class="picker__list"
    role="listbox"
    aria-label="Laufende Programme"
    hidden={matches.length === 0}
  >
    {#each matches as program, index (program.id)}
      {@const taken = isTaken(program)}
      <li
        id={optionId(index)}
        class="picker__option"
        class:picker__option--active={index === activeIndex}
        role="option"
        tabindex="-1"
        aria-selected={index === activeIndex}
        aria-disabled={taken}
        onpointerdown={(event) => {
          // Keep the focus in the search field (combobox pattern).
          event.preventDefault();
        }}
        onclick={() => {
          choose(program);
        }}
        onkeydown={handleKeydown}
      >
        <span class="picker__name">{program.displayName}</span>
        <code class="picker__id">{program.id}</code>
        {#if taken}
          <span class="picker__badge">schon dabei</span>
        {/if}
      </li>
    {/each}
  </ul>

  <p class="picker__notice" role="alert">{notice}</p>

  <div class="picker__actions">
    <button type="button" class="button" onclick={chooseFile}>Programmdatei wählen …</button>
    <button
      type="button"
      class="button button--quiet"
      onclick={() => {
        dialog.close();
      }}
    >
      Abbrechen
    </button>
  </div>
</dialog>

<style>
  .picker {
    inline-size: min(100% - 2rem, 36rem);
    max-block-size: min(100% - 2rem, 44rem);
    padding: var(--space-5);
    border: var(--border-thick) solid var(--color-line-strong);
    border-radius: var(--radius-lg);
    background: var(--color-surface);
    color: var(--color-ink);
    box-shadow: var(--shadow-hard);
  }

  .picker[open] {
    display: grid;
    gap: var(--space-4);
  }

  .picker::backdrop {
    background: var(--color-backdrop);
  }

  .picker__title {
    font-size: var(--text-xl);
  }

  .picker__status {
    color: var(--color-ink-muted);
    font-size: var(--text-sm);
  }

  .picker__error {
    display: grid;
    gap: var(--space-2);
    justify-items: start;
  }

  .picker__list {
    display: grid;
    gap: var(--space-1);
    max-block-size: 18rem;
    margin: 0;
    padding: var(--space-1);
    overflow-y: auto;
    border: var(--border-thin) solid var(--color-line);
    border-radius: var(--radius-md);
    background: var(--color-sunken);
    list-style: none;
  }

  .picker__list[hidden] {
    display: none;
  }

  .picker__option {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: var(--space-1) var(--space-3);
    min-block-size: var(--control-height);
    padding: var(--space-2) var(--space-3);
    border: var(--border-thin) solid transparent;
    border-radius: var(--radius-sm);
    cursor: pointer;
  }

  .picker__option:hover {
    border-color: var(--color-line);
  }

  .picker__option--active {
    border: var(--border-thin) solid var(--color-line-strong);
    background: var(--color-highlight);
    box-shadow: inset 0.375rem 0 0 var(--color-magenta);
  }

  .picker__option[aria-disabled='true'] {
    color: var(--color-ink-muted);
    cursor: not-allowed;
  }

  .picker__name {
    font-weight: var(--weight-strong);
  }

  .picker__id {
    color: var(--color-ink-muted);
    font-size: var(--text-sm);
  }

  .picker__badge {
    margin-inline-start: auto;
    padding: 0 var(--space-2);
    border: var(--border-thin) solid var(--color-line);
    border-radius: var(--radius-pill);
    font-size: var(--text-xs);
    font-weight: var(--weight-strong);
  }

  .picker__notice {
    color: var(--color-danger);
    font-weight: var(--weight-strong);
  }

  .picker__actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: var(--space-2);
  }

  @media (forced-colors: active) {
    .picker,
    .picker__list {
      border-color: CanvasText;
    }

    .picker__option--active {
      border-color: Highlight;
      forced-color-adjust: none;
      background: Highlight;
      color: HighlightText;
    }
  }
</style>
