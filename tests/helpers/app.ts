import { AppState, type InitialData } from '../../src/lib/app-state.svelte';
import { initialData } from './fixtures';

/** An AppState with test data. Mock src/lib/api.ts before using it. */
export function createApp(overrides: Partial<InitialData> = {}): AppState {
  return new AppState(initialData(overrides));
}
