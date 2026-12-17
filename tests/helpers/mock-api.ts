// Stand-in for src/lib/api.ts. Use it in a test file with
//   vi.mock(import('../../src/lib/api'), () => import('../helpers/mock-api'));
// Commands resolve with sensible defaults; override them per test. Event handlers
// are captured in `backend`, so tests can play the backend's part.
import { vi } from 'vitest';
import type * as Api from '../../src/lib/api';
import type { Settings } from '../../src/lib/types';
import { BUILTIN_SOUNDS, capabilities, settings, WORD } from './fixtures';

const actual = await vi.importActual<typeof Api>('../../src/lib/api');

export const isCommandError = actual.isCommandError;
export const errorMessage = actual.errorMessage;

export const getSettings = vi.fn<typeof Api.getSettings>(() => Promise.resolve(settings()));
export const saveSettings = vi.fn<typeof Api.saveSettings>(() => Promise.resolve());
export const getCapabilities = vi.fn<typeof Api.getCapabilities>(() =>
  Promise.resolve(capabilities()),
);
export const listBuiltinSounds = vi.fn<typeof Api.listBuiltinSounds>(() =>
  Promise.resolve(BUILTIN_SOUNDS),
);
export const listRunningPrograms = vi.fn<typeof Api.listRunningPrograms>(() => Promise.resolve([]));
export const programFromPath = vi.fn<typeof Api.programFromPath>(() => Promise.resolve(WORD));
export const testSound = vi.fn<typeof Api.testSound>(() => Promise.resolve());
export const stopSound = vi.fn<typeof Api.stopSound>(() => Promise.resolve());
export const getAutostart = vi.fn<typeof Api.getAutostart>(() => Promise.resolve(false));
export const setAutostart = vi.fn<typeof Api.setAutostart>(() => Promise.resolve());
export const pickSoundFile = vi.fn<typeof Api.pickSoundFile>(() => Promise.resolve(null));
export const pickProgramFile = vi.fn<typeof Api.pickProgramFile>(() => Promise.resolve(null));
export const confirmAction = vi.fn<typeof Api.confirmAction>(() => Promise.resolve(true));

interface Backend {
  settingsChanged: ((settings: Settings) => void) | null;
  playbackChanged: ((playing: boolean) => void) | null;
  fileDrop: Api.FileDropHandlers | null;
  closeRequested: (() => Promise<boolean>) | null;
}

/** The handlers the window registered most recently. */
export const backend: Backend = {
  settingsChanged: null,
  playbackChanged: null,
  fileDrop: null,
  closeRequested: null,
};

export const unlisten = vi.fn<Api.UnlistenFn>();

export const onSettingsChanged = vi.fn<typeof Api.onSettingsChanged>((callback) => {
  backend.settingsChanged = callback;
  return Promise.resolve(unlisten);
});
export const onPlaybackChanged = vi.fn<typeof Api.onPlaybackChanged>((callback) => {
  backend.playbackChanged = callback;
  return Promise.resolve(unlisten);
});
export const onFileDrop = vi.fn<typeof Api.onFileDrop>((handlers) => {
  backend.fileDrop = handlers;
  return Promise.resolve(unlisten);
});
export const onCloseRequested = vi.fn<typeof Api.onCloseRequested>((handler) => {
  backend.closeRequested = handler;
  return Promise.resolve(unlisten);
});
