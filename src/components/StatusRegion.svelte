<!--
  The status bar. Both live regions always exist, so screen readers pick up changes; a new
  message id re-renders the text so repeats are announced. Messages that need no
  announcement (e.g. "Alles gespeichert.") and the standing hint are shown outside them.
-->
<script lang="ts">
  import type { Announcement } from '../lib/announcer.svelte';

  interface Props {
    announcement: Announcement | null;
  }

  let { announcement }: Props = $props();

  const IDLE_HINT = 'Änderungen werden automatisch gespeichert.';

  const polite = $derived(announcement?.politeness === 'polite' ? announcement : null);
  const assertive = $derived(announcement?.politeness === 'assertive' ? announcement : null);
  const silent = $derived.by(() => {
    if (announcement === null) {
      return IDLE_HINT;
    }
    return announcement.politeness === 'off' ? announcement.text : null;
  });
</script>

<div class="status">
  {#if silent !== null}
    <p class="status__idle">{silent}</p>
  {/if}
  <div class="status__region" role="status">
    {#if polite}
      {#key polite.id}
        <p class="status__message">{polite.text}</p>
      {/key}
    {/if}
  </div>
  <div class="status__region" role="alert">
    {#if assertive}
      {#key assertive.id}
        <p class="status__message status__message--error">{assertive.text}</p>
      {/key}
    {/if}
  </div>
</div>

<style>
  .status {
    display: grid;
  }

  .status__idle {
    padding: var(--space-2) 0;
    color: var(--color-ink-muted);
  }

  .status__message {
    padding: var(--space-2) 0;
    font-weight: var(--weight-strong);
  }

  .status__message--error {
    color: var(--color-danger);
  }

  .status__message--error::before {
    content: '⚠ ';
    content: '⚠ ' / '';
  }
</style>
