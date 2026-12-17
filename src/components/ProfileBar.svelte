<!-- Choose, rename, add, duplicate and delete profiles. The chosen profile is active. -->
<script lang="ts">
  import { tick } from 'svelte';
  import { confirmAction } from '../lib/api';
  import type { AppState } from '../lib/app-state.svelte';
  import {
    addProfile,
    duplicateProfile,
    NEW_PROFILE_NAME,
    PROFILE_NAME_MAX_LENGTH,
    profileNameError,
    removeProfile,
    renameProfile,
    setActiveProfile,
  } from '../lib/settings';
  import type { Settings } from '../lib/types';

  interface Props {
    app: AppState;
  }

  let { app }: Props = $props();

  const uid = $props.id();
  const ids = {
    heading: `${uid}-heading`,
    select: `${uid}-select`,
    name: `${uid}-name`,
    nameError: `${uid}-name-error`,
    lastHint: `${uid}-last-hint`,
  };

  let select: HTMLSelectElement;
  let nameInput: HTMLInputElement;

  const profile = $derived(app.activeProfile);
  const profiles = $derived(app.settings.profiles);
  const isLast = $derived(profiles.length === 1);

  /**
   * What is typed into the name field. It may be invalid or have spaces around it; the
   * settings only get valid, trimmed names, so nothing untidy is saved on close.
   */
  let draft = $state.raw<{ profileId: string; text: string } | null>(null);
  const nameText = $derived(draft?.profileId === profile.id ? draft.text : profile.name);
  const nameError = $derived(profileNameError(nameText));

  function editName(text: string): void {
    draft = { profileId: profile.id, text };
    const name = text.trim();
    if (profileNameError(name) === null) {
      app.update((settings) => renameProfile(settings, profile.id, name));
    }
  }

  async function create(change: (settings: Settings) => Settings): Promise<void> {
    app.update(change);
    app.announcer.polite(`Profil „${app.activeProfile.name}“ ist angelegt und aktiv.`);
    await tick();
    nameInput.focus();
    nameInput.select();
  }

  async function remove(): Promise<void> {
    const { id, name } = profile;
    const confirmed = await confirmAction(
      `Profil „${name}“ mit allen Programmen löschen?`,
      'Löschen',
    );
    if (!confirmed) {
      return;
    }
    app.update((settings) => removeProfile(settings, id));
    app.announcer.polite(
      `Profil „${name}“ ist gelöscht. Aktiv ist jetzt „${app.activeProfile.name}“.`,
    );
    select.focus();
  }
</script>

<section class="profile-bar panel" aria-labelledby={ids.heading}>
  <h2 id={ids.heading} class="visually-hidden">Profil</h2>

  <div class="field">
    <label class="field__label" for={ids.select}>Aktives Profil</label>
    <select
      bind:this={select}
      id={ids.select}
      class="input"
      value={profile.id}
      onchange={(event) => {
        const { value } = event.currentTarget;
        app.update((settings) => setActiveProfile(settings, value));
      }}
    >
      {#each profiles as option (option.id)}
        <option value={option.id}>{option.name}</option>
      {/each}
    </select>
  </div>

  <div class="field">
    <label class="field__label" for={ids.name}>Name des Profils</label>
    <input
      bind:this={nameInput}
      id={ids.name}
      class="input"
      type="text"
      autocomplete="off"
      maxlength={PROFILE_NAME_MAX_LENGTH}
      required
      value={nameText}
      aria-invalid={nameError !== null}
      aria-describedby={nameError === null ? undefined : ids.nameError}
      oninput={(event) => {
        editName(event.currentTarget.value);
      }}
      onchange={() => {
        // Show the trimmed name; an invalid draft stays so it can be fixed.
        if (nameError === null) {
          draft = null;
        }
      }}
    />
    <p id={ids.nameError} class="field-error" aria-live="polite">
      {#if nameError !== null}{nameError}{/if}
    </p>
  </div>

  <div class="profile-bar__actions">
    <button
      type="button"
      class="button"
      onclick={() => create((settings) => addProfile(settings, NEW_PROFILE_NAME))}
    >
      Neues Profil
    </button>
    <button
      type="button"
      class="button"
      onclick={() => create((settings) => duplicateProfile(settings, profile.id))}
    >
      Duplizieren<span class="visually-hidden">: Profil „{profile.name}“</span>
    </button>
    <button
      type="button"
      class="button button--danger"
      disabled={isLast}
      aria-describedby={isLast ? ids.lastHint : undefined}
      onclick={remove}
    >
      Löschen<span class="visually-hidden">: Profil „{profile.name}“</span>
    </button>
  </div>
  {#if isLast}
    <p id={ids.lastHint} class="hint profile-bar__hint">Ein Profil bleibt immer.</p>
  {/if}
</section>

<style>
  .profile-bar {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 14rem), 1fr));
    align-items: end;
    gap: var(--space-4);
  }

  .profile-bar__actions {
    display: flex;
    flex-wrap: wrap;
    grid-column: 1 / -1;
    gap: var(--space-2);
  }

  .profile-bar__hint {
    grid-column: 1 / -1;
    margin-block-start: calc(var(--space-2) * -1);
  }
</style>
