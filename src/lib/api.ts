// The only module that talks to Tauri. Everything else imports these typed wrappers.
import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { ask, open, type DialogFilter } from '@tauri-apps/plugin-dialog';
import { AUDIO_EXTENSIONS } from './files';
import type {
  BuiltinSound,
  Capabilities,
  CommandError,
  PlaybackChanged,
  Platform,
  Program,
  Settings,
  SoundSpec,
} from './types';

export type { UnlistenFn };

/** A position in physical pixels, relative to the top-left corner of the webview. */
export interface PhysicalPoint {
  x: number;
  y: number;
}

export interface FileDropHandlers {
  /** Files are dragged over the window. */
  over(position: PhysicalPoint): void;
  drop(paths: string[], position: PhysicalPoint): void;
  /** The drag left the window or was cancelled. */
  leave(): void;
}

/** The backend rejects commands with `{ code, message }`. */
export function isCommandError(value: unknown): value is CommandError {
  return (
    typeof value === 'object' &&
    value !== null &&
    'code' in value &&
    typeof value.code === 'string' &&
    'message' in value &&
    typeof value.message === 'string'
  );
}

/**
 * A message that can be shown to the user for any rejection value. Only the backend's
 * own errors are worded for users; Tauri rejects with technical English strings.
 */
export function errorMessage(error: unknown, fallback: string): string {
  return isCommandError(error) ? error.message : fallback;
}

// Commands

export function getSettings(): Promise<Settings> {
  return invoke<Settings>('get_settings');
}

export async function saveSettings(settings: Settings): Promise<void> {
  await invoke('save_settings', { settings });
}

export function getCapabilities(): Promise<Capabilities> {
  return invoke<Capabilities>('get_capabilities');
}

export function listBuiltinSounds(): Promise<BuiltinSound[]> {
  return invoke<BuiltinSound[]>('list_builtin_sounds');
}

export function listRunningPrograms(): Promise<Program[]> {
  return invoke<Program[]>('list_running_programs');
}

export function programFromPath(path: string): Promise<Program> {
  return invoke<Program>('program_from_path', { path });
}

export async function testSound(sound: SoundSpec): Promise<void> {
  await invoke('test_sound', { sound });
}

export async function stopSound(): Promise<void> {
  await invoke('stop_sound');
}

export function getAutostart(): Promise<boolean> {
  return invoke<boolean>('get_autostart');
}

export async function setAutostart(enabled: boolean): Promise<void> {
  await invoke('set_autostart', { enabled });
}

// Events

export function onSettingsChanged(callback: (settings: Settings) => void): Promise<UnlistenFn> {
  return listen<Settings>('settings-changed', (event) => {
    callback(event.payload);
  });
}

export function onPlaybackChanged(callback: (playing: boolean) => void): Promise<UnlistenFn> {
  return listen<PlaybackChanged>('playback-changed', (event) => {
    callback(event.payload.playing);
  });
}

export function onFileDrop(handlers: FileDropHandlers): Promise<UnlistenFn> {
  return getCurrentWebview().onDragDropEvent(({ payload }) => {
    switch (payload.type) {
      case 'enter':
      case 'over':
        handlers.over(payload.position);
        break;
      case 'drop':
        handlers.drop(payload.paths, payload.position);
        break;
      case 'leave':
        handlers.leave();
        break;
    }
  });
}

/**
 * Runs `handler` before the window closes, e.g. to save pending changes.
 * The window stays open when the handler resolves to `false`.
 */
export function onCloseRequested(handler: () => Promise<boolean>): Promise<UnlistenFn> {
  return getCurrentWindow().onCloseRequested(async (event) => {
    if (!(await handler())) {
      event.preventDefault();
    }
  });
}

// Native dialogs

const SOUND_FILTERS: DialogFilter[] = [{ name: 'Audiodateien', extensions: [...AUDIO_EXTENSIONS] }];

const PROGRAM_FILTERS: Record<Platform, DialogFilter[]> = {
  windows: [{ name: 'Programme', extensions: ['exe'] }],
  macos: [{ name: 'Programme', extensions: ['app'] }],
  // Linux programs usually have no file extension.
  linux: [],
};

export function pickSoundFile(): Promise<string | null> {
  return open({
    title: 'Sounddatei wählen',
    multiple: false,
    directory: false,
    filters: SOUND_FILTERS,
  });
}

export function pickProgramFile(platform: Platform): Promise<string | null> {
  return open({
    title: 'Programmdatei wählen',
    multiple: false,
    directory: false,
    filters: PROGRAM_FILTERS[platform],
  });
}

/** Native yes/no question; resolves to `true` when the user confirms. */
export function confirmAction(message: string, confirmLabel: string): Promise<boolean> {
  return ask(message, {
    title: 'SoundStarter',
    kind: 'warning',
    okLabel: confirmLabel,
    cancelLabel: 'Abbrechen',
  });
}
