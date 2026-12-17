import '@testing-library/jest-dom/vitest';
import { cleanup } from '@testing-library/svelte';
import { afterEach } from 'vitest';

// Same as index.html.
document.documentElement.lang = 'de';

// jsdom lacks a few browser APIs that the settings window uses.

if (!('showModal' in HTMLDialogElement.prototype)) {
  Object.defineProperties(HTMLDialogElement.prototype, {
    showModal: {
      value(this: HTMLDialogElement) {
        this.open = true;
      },
    },
    close: {
      value(this: HTMLDialogElement) {
        if (this.open) {
          this.open = false;
          this.dispatchEvent(new Event('close'));
        }
      },
    },
  });
}

// axe-core probes the canvas API, which jsdom only offers with an extra native package.
Object.defineProperty(HTMLCanvasElement.prototype, 'getContext', { value: () => null });

if (!('scrollIntoView' in Element.prototype)) {
  Object.defineProperty(Element.prototype, 'scrollIntoView', {
    value: () => undefined,
    writable: true,
  });
}

afterEach(() => {
  cleanup();
});
