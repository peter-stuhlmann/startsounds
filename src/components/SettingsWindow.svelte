<!-- The settings window once everything is loaded. -->
<script lang="ts">
  import { onMount } from 'svelte';
  import type { AppState } from '../lib/app-state.svelte';
  import { setQuietMode } from '../lib/settings';
  import Equalizer from './Equalizer.svelte';
  import GeneralSettings from './GeneralSettings.svelte';
  import ProfileBar from './ProfileBar.svelte';
  import QuietToggle from './QuietToggle.svelte';
  import RuleList from './RuleList.svelte';
  import StatusRegion from './StatusRegion.svelte';

  interface Props {
    app: AppState;
  }

  let { app }: Props = $props();

  onMount(() => app.connect());
</script>

<div class="window">
  <header class="masthead">
    <div class="masthead__brand">
      <Equalizer playing={app.playing} size="large" />
      <div>
        <h1 class="masthead__title">SoundStarter</h1>
        <p class="masthead__tagline">Dein Sound für jeden Programmstart</p>
      </div>
    </div>
    <QuietToggle
      checked={app.settings.quietMode}
      onchange={(quietMode: boolean) => {
        app.update((settings) => setQuietMode(settings, quietMode));
      }}
    />
  </header>

  <main class="window__main">
    <ProfileBar {app} />
    <RuleList {app} />
    <GeneralSettings {app} />
  </main>

  <footer class="window__status">
    <StatusRegion announcement={app.announcer.current} />
  </footer>
</div>

<style>
  /*
   * The status bar sticks to the bottom of the window. Keep focused controls clear of it
   * (WCAG 2.4.11): scrolling to the focus leaves room for the bar.
   */
  :global(html) {
    scroll-padding-block-end: var(--status-bar-reserve);
  }

  .window {
    display: grid;
    gap: var(--space-5);
    max-inline-size: 64rem;
    margin-inline: auto;
    padding: var(--space-5) clamp(var(--space-3), 4vw, var(--space-6)) 0;
  }

  .masthead {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4);
    padding-block-end: var(--space-4);
    border-block-end: 0.375rem solid;
    border-image: linear-gradient(90deg, var(--color-tangerine), var(--color-magenta)) 1;
  }

  .masthead__brand {
    display: flex;
    align-items: center;
    gap: var(--space-3);
  }

  .masthead__title {
    font-size: var(--text-xxl);
    letter-spacing: -0.03em;
  }

  .masthead__tagline {
    color: var(--color-ink-muted);
    font-weight: var(--weight-strong);
  }

  .window__main {
    display: grid;
    gap: var(--space-6);
  }

  .window__status {
    position: sticky;
    inset-block-end: 0;
    min-block-size: 3rem;
    padding: var(--space-1) var(--space-4);
    border: var(--border-thick) solid var(--color-line-strong);
    border-block-end: 0;
    border-radius: var(--radius-lg) var(--radius-lg) 0 0;
    background: var(--color-surface);
  }

  /* Short windows, e.g. zoomed to 200 %: a sticky bar would take too much room. */
  @media (max-height: 30rem) {
    :global(html) {
      scroll-padding-block-end: 0;
    }

    .window__status {
      position: static;
    }
  }

  @media (forced-colors: active) {
    .masthead {
      border-image: none;
      border-block-end-color: CanvasText;
    }

    .window__status {
      border-color: CanvasText;
    }
  }
</style>
