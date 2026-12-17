<!-- The quiet mode switch: while it is on, programs play no sounds. -->
<script lang="ts">
  interface Props {
    checked: boolean;
    onchange: (checked: boolean) => void;
  }

  let { checked, onchange }: Props = $props();
  const uid = $props.id();
  const hintId = `${uid}-hint`;
</script>

<div class="quiet">
  <button
    type="button"
    role="switch"
    class="switch"
    aria-checked={checked}
    aria-describedby={checked ? hintId : undefined}
    onclick={() => {
      onchange(!checked);
    }}
  >
    <span class="switch__label">Ruhemodus</span>
    <span class="switch__track" aria-hidden="true"><span class="switch__thumb"></span></span>
    <span class="switch__state" aria-hidden="true">{checked ? 'An' : 'Aus'}</span>
  </button>
  {#if checked}
    <p id={hintId} class="hint">Programme bleiben still. Testen geht trotzdem.</p>
  {/if}
</div>

<style>
  .quiet {
    display: grid;
    justify-items: end;
    gap: var(--space-1);
    text-align: end;
  }

  .switch {
    display: inline-flex;
    align-items: center;
    gap: var(--space-3);
    min-block-size: var(--control-height);
    padding: var(--space-1) var(--space-3) var(--space-1) var(--space-4);
    border: var(--border-thin) solid var(--color-line-strong);
    border-radius: var(--radius-pill);
    background: var(--color-surface);
    color: var(--color-ink);
    font: inherit;
    font-weight: var(--weight-strong);
    cursor: pointer;
    box-shadow: var(--shadow-press);
  }

  .switch__track {
    position: relative;
    inline-size: 3rem;
    block-size: 1.625rem;
    border: var(--border-thin) solid var(--color-line-strong);
    border-radius: var(--radius-pill);
    background: var(--color-sunken);
  }

  .switch__thumb {
    position: absolute;
    inset-block-start: 0.1875rem;
    inset-inline-start: 0.1875rem;
    inline-size: 1rem;
    block-size: 1rem;
    border-radius: 50%;
    background: var(--color-line-strong);
    transition: transform var(--transition-fast);
  }

  .switch__state {
    min-inline-size: 2.25ch;
    text-align: start;
  }

  .switch[aria-checked='true'] .switch__track {
    background: var(--color-magenta);
  }

  .switch[aria-checked='true'] .switch__thumb {
    transform: translateX(1.375rem);
    background: var(--color-on-magenta);
  }

  .quiet .hint {
    max-inline-size: 18rem;
  }

  @media (forced-colors: active) {
    .switch,
    .switch__track {
      border-color: ButtonText;
    }

    .switch__thumb {
      background: ButtonText;
    }

    .switch[aria-checked='true'] .switch__track {
      background: Highlight;
    }

    .switch[aria-checked='true'] .switch__thumb {
      background: HighlightText;
    }
  }
</style>
