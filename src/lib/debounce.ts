/**
 * Runs an async task `delayMs` after the last `schedule()` call. Runs never overlap:
 * a run that is due while another one is in progress waits for it.
 */
export class DebouncedTask {
  readonly #delayMs: number;
  readonly #task: () => Promise<void>;
  #timer: ReturnType<typeof setTimeout> | undefined;
  #queue: Promise<void> = Promise.resolve();

  constructor(delayMs: number, task: () => Promise<void>) {
    this.#delayMs = delayMs;
    this.#task = task;
  }

  /** A run is scheduled and waits for its delay. */
  get pending(): boolean {
    return this.#timer !== undefined;
  }

  schedule(): void {
    clearTimeout(this.#timer);
    this.#timer = setTimeout(() => {
      void this.flush();
    }, this.#delayMs);
  }

  /** Runs the task now (after a run in progress) instead of waiting for the delay. */
  flush(): Promise<void> {
    clearTimeout(this.#timer);
    this.#timer = undefined;
    const run = this.#queue.then(() => this.#task());
    // A failed run must not block later runs.
    this.#queue = run.catch(() => undefined);
    return run;
  }
}
