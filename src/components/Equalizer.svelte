<!--
  Decorative equalizer bars: the logo, and a level meter that dances while a sound plays.
  Hidden from assistive technology; the playing state is always also given as text.
-->
<script lang="ts">
  interface Props {
    playing: boolean;
    size: 'small' | 'large';
  }

  let { playing, size }: Props = $props();
</script>

<span class="eq eq--{size}" class:eq--playing={playing} aria-hidden="true">
  <span class="eq__bar"></span>
  <span class="eq__bar"></span>
  <span class="eq__bar"></span>
  <span class="eq__bar"></span>
  <span class="eq__bar"></span>
</span>

<style>
  .eq {
    display: inline-flex;
    flex: none;
    align-items: flex-end;
    gap: 0.1875rem;
    block-size: 1.5rem;
  }

  .eq--large {
    gap: 0.3125rem;
    block-size: 3rem;
  }

  .eq__bar {
    inline-size: 0.3125rem;
    border-radius: var(--radius-pill);
    background: linear-gradient(to top, var(--color-tangerine), var(--color-magenta));
    transform-origin: bottom;
  }

  .eq--large .eq__bar {
    inline-size: 0.5625rem;
  }

  .eq__bar:nth-child(1) {
    block-size: 45%;
  }

  .eq__bar:nth-child(2) {
    block-size: 80%;
  }

  .eq__bar:nth-child(3) {
    block-size: 100%;
  }

  .eq__bar:nth-child(4) {
    block-size: 65%;
  }

  .eq__bar:nth-child(5) {
    block-size: 35%;
  }

  .eq--playing .eq__bar {
    animation: bounce 0.9s ease-in-out infinite alternate;
  }

  .eq--playing .eq__bar:nth-child(2) {
    animation-delay: -0.3s;
  }

  .eq--playing .eq__bar:nth-child(3) {
    animation-delay: -0.6s;
  }

  .eq--playing .eq__bar:nth-child(4) {
    animation-delay: -0.15s;
  }

  .eq--playing .eq__bar:nth-child(5) {
    animation-delay: -0.45s;
  }

  @keyframes bounce {
    from {
      transform: scaleY(0.25);
    }

    to {
      transform: scaleY(1);
    }
  }

  @media (forced-colors: active) {
    .eq__bar {
      background: CanvasText;
    }
  }
</style>
