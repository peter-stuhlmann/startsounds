<!-- The programs of the active profile, the empty state and "Programm hinzufügen". -->
<script lang="ts">
  import { tick } from 'svelte';
  import { confirmAction } from '../lib/api';
  import type { AppState } from '../lib/app-state.svelte';
  import { addRule, createRule, programKey, removeRule } from '../lib/settings';
  import type { Program, Rule } from '../lib/types';
  import Equalizer from './Equalizer.svelte';
  import ProgramPicker from './ProgramPicker.svelte';
  import RuleCard from './RuleCard.svelte';

  interface Props {
    app: AppState;
  }

  let { app }: Props = $props();

  const uid = $props.id();
  const headingId = `${uid}-heading`;

  let picker: { show(): void };
  let addButton: HTMLButtonElement;
  /** The cards by rule id, to move the focus after adding or removing a program. */
  const cards: Record<string, { focus(): void } | null> = {};

  const profile = $derived(app.activeProfile);
  const takenIds = $derived(new Set(profile.rules.map((rule) => programKey(rule.program.id))));

  /** Focuses a card once it is rendered; the add button if there is no such card. */
  async function focusCard(ruleId: string | undefined): Promise<void> {
    await tick();
    const card = ruleId === undefined ? null : cards[ruleId];
    if (card) {
      card.focus();
    } else {
      addButton.focus();
    }
  }

  function handlePickerClose(program: Program | null): void {
    if (program === null) {
      addButton.focus();
      return;
    }
    const rule = createRule(program);
    app.update((settings) => addRule(settings, profile.id, rule));
    app.announcer.polite(`${program.displayName} ist dabei.`);
    void focusCard(rule.id);
  }

  async function remove(rule: Rule): Promise<void> {
    // The tray menu can switch the profile while the question is open: keep the one meant.
    const { id: profileId, name: profileName, rules } = profile;
    const index = rules.findIndex(({ id }) => id === rule.id);
    const neighbour = rules[index + 1] ?? rules[index - 1];
    const name = rule.program.displayName;
    const confirmed = await confirmAction(
      `${name} mit seinen Sounds aus „${profileName}“ entfernen?`,
      'Entfernen',
    );
    if (!confirmed) {
      return;
    }
    app.update((settings) => removeRule(settings, profileId, rule.id));
    app.announcer.polite(`${name} ist aus „${profileName}“ entfernt.`);
    await focusCard(neighbour?.id);
  }
</script>

<section class="rules" aria-labelledby={headingId}>
  <h2 id={headingId} class="section-title">Programme</h2>

  {#if profile.rules.length === 0}
    <div class="rules__empty">
      <Equalizer playing={false} size="large" />
      <p class="rules__empty-title">Noch ganz still hier.</p>
      <p>
        In „{profile.name}“ ist noch kein Programm. Füg eins hinzu – zum Beispiel Teams, Outlook
        oder Word – und gib ihm seinen eigenen Sound.
      </p>
    </div>
  {:else}
    <ul class="rules__list">
      {#each profile.rules as rule, index (rule.id)}
        <li>
          <RuleCard
            bind:this={cards[rule.id]}
            {app}
            {rule}
            channel={index + 1}
            onremove={() => remove(rule)}
          />
        </li>
      {/each}
    </ul>
  {/if}

  <button
    bind:this={addButton}
    type="button"
    class="button button--primary rules__add"
    onclick={() => {
      picker.show();
    }}
  >
    <span aria-hidden="true">＋</span> Programm hinzufügen
  </button>

  <ProgramPicker
    bind:this={picker}
    platform={app.capabilities.platform}
    {takenIds}
    onclose={handlePickerClose}
  />
</section>

<style>
  .rules {
    display: grid;
    gap: var(--space-4);
  }

  .rules .section-title {
    margin-block-end: 0;
  }

  .rules__list {
    display: grid;
    gap: var(--space-5);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .rules__empty {
    display: grid;
    justify-items: center;
    gap: var(--space-3);
    padding: var(--space-6) var(--space-5);
    border: var(--border-thick) dashed var(--color-line);
    border-radius: var(--radius-lg);
    background: var(--color-surface);
    text-align: center;
  }

  .rules__empty-title {
    font-family: var(--font-display);
    font-size: var(--text-lg);
    font-weight: var(--weight-display);
  }

  .rules__add {
    justify-self: start;
  }

  @media (forced-colors: active) {
    .rules__empty {
      border-color: CanvasText;
    }
  }
</style>
