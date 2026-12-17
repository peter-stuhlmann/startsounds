import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { DebouncedTask } from '../../src/lib/debounce';

describe('DebouncedTask', () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it('runs once after the last call to schedule', async () => {
    const task = vi.fn(() => Promise.resolve());
    const debounced = new DebouncedTask(300, task);

    debounced.schedule();
    await vi.advanceTimersByTimeAsync(200);
    debounced.schedule();
    await vi.advanceTimersByTimeAsync(299);
    expect(task).not.toHaveBeenCalled();

    await vi.advanceTimersByTimeAsync(1);
    expect(task).toHaveBeenCalledTimes(1);
  });

  it('tells whether a run waits for its delay', async () => {
    const debounced = new DebouncedTask(300, () => Promise.resolve());
    expect(debounced.pending).toBe(false);

    debounced.schedule();
    expect(debounced.pending).toBe(true);

    await debounced.flush();
    expect(debounced.pending).toBe(false);

    debounced.schedule();
    await vi.advanceTimersByTimeAsync(300);
    expect(debounced.pending).toBe(false);
  });

  it('runs immediately on flush and cancels the pending timer', async () => {
    const task = vi.fn(() => Promise.resolve());
    const debounced = new DebouncedTask(300, task);

    debounced.schedule();
    await debounced.flush();
    expect(task).toHaveBeenCalledTimes(1);

    await vi.advanceTimersByTimeAsync(1000);
    expect(task).toHaveBeenCalledTimes(1);
  });

  it('never overlaps runs', async () => {
    const order: string[] = [];
    let finishFirst = (): void => undefined;
    const task = vi
      .fn<() => Promise<void>>()
      .mockImplementationOnce(
        () =>
          new Promise((resolve) => {
            order.push('first started');
            finishFirst = () => {
              order.push('first finished');
              resolve();
            };
          }),
      )
      .mockImplementationOnce(() => {
        order.push('second started');
        return Promise.resolve();
      });
    const debounced = new DebouncedTask(300, task);

    const first = debounced.flush();
    const second = debounced.flush();
    await Promise.resolve();
    expect(order).toEqual(['first started']);

    finishFirst();
    await Promise.all([first, second]);
    expect(order).toEqual(['first started', 'first finished', 'second started']);
  });

  it('keeps working after a failed run', async () => {
    const task = vi
      .fn<() => Promise<void>>()
      .mockRejectedValueOnce(new Error('boom'))
      .mockResolvedValueOnce(undefined);
    const debounced = new DebouncedTask(300, task);

    await expect(debounced.flush()).rejects.toThrow('boom');
    await expect(debounced.flush()).resolves.toBeUndefined();
    expect(task).toHaveBeenCalledTimes(2);
  });
});
