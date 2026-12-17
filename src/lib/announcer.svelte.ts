/** `off`: shown, but not announced (like `aria-live="off"`). */
export type Politeness = 'polite' | 'assertive' | 'off';

export interface Announcement {
  /** Changes with every message, so repeated texts are announced again. */
  readonly id: number;
  readonly text: string;
  readonly politeness: Politeness;
}

/**
 * Status messages for the status bar: polite for progress, assertive for errors, and
 * silent ones that screen readers need not hear (e.g. after every auto-save).
 */
export class Announcer {
  current: Announcement | null = $state.raw(null);
  #lastId = 0;

  polite(text: string): void {
    this.#announce(text, 'polite');
  }

  assertive(text: string): void {
    this.#announce(text, 'assertive');
  }

  /** Shows a message without announcing it. An error stays until something is announced. */
  show(text: string): void {
    if (this.current?.politeness !== 'assertive') {
      this.#announce(text, 'off');
    }
  }

  #announce(text: string, politeness: Politeness): void {
    this.#lastId += 1;
    this.current = { id: this.#lastId, text, politeness };
  }
}
