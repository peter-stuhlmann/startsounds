import { invoke } from '@tauri-apps/api/core';
import { listen, type EventCallback } from '@tauri-apps/api/event';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { ask, open } from '@tauri-apps/plugin-dialog';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import * as api from '../../src/lib/api';
import { settings, sound } from '../helpers/fixtures';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));
vi.mock('@tauri-apps/api/webview', () => ({ getCurrentWebview: vi.fn() }));
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: vi.fn() }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ ask: vi.fn(), open: vi.fn() }));

const unlisten = vi.fn();

beforeEach(() => {
  vi.mocked(invoke).mockResolvedValue(undefined);
  vi.mocked(listen).mockResolvedValue(unlisten);
});

describe('isCommandError', () => {
  it('recognises the backend error shape', () => {
    expect(api.isCommandError({ code: 'hotkey_invalid', message: 'Ungültig' })).toBe(true);
  });

  it.each([
    ['null', null],
    ['a string', 'kaputt'],
    ['an Error', new Error('kaputt')],
    ['a code only', { code: 'x' }],
    ['a message only', { message: 'x' }],
    ['a numeric code', { code: 1, message: 'x' }],
    ['a numeric message', { code: 'x', message: 1 }],
  ])('rejects %s', (_, value) => {
    expect(api.isCommandError(value)).toBe(false);
  });
});

describe('errorMessage', () => {
  it('uses the message of a command error', () => {
    expect(api.errorMessage({ code: 'x', message: 'Belegt' }, 'Fallback')).toBe('Belegt');
  });

  it.each([
    ['a technical string from Tauri', 'Command save_settings not found'],
    ['an empty string', ''],
    ['an Error', new Error('intern')],
    ['undefined', undefined],
  ])('falls back for %s', (_, value) => {
    expect(api.errorMessage(value, 'Fallback')).toBe('Fallback');
  });
});

describe('commands', () => {
  it.each([
    ['getSettings', () => api.getSettings(), 'get_settings'],
    ['getCapabilities', () => api.getCapabilities(), 'get_capabilities'],
    ['listBuiltinSounds', () => api.listBuiltinSounds(), 'list_builtin_sounds'],
    ['listRunningPrograms', () => api.listRunningPrograms(), 'list_running_programs'],
    ['getAutostart', () => api.getAutostart(), 'get_autostart'],
  ] as const)('%s invokes %s without arguments', async (_, call, command) => {
    vi.mocked(invoke).mockResolvedValueOnce('result');

    await expect(call()).resolves.toBe('result');
    expect(invoke).toHaveBeenCalledWith(command);
  });

  it('stops the sound and resolves without a value', async () => {
    vi.mocked(invoke).mockResolvedValueOnce(null);

    await expect(api.stopSound()).resolves.toBeUndefined();
    expect(invoke).toHaveBeenCalledWith('stop_sound');
  });

  it('saves the settings', async () => {
    const value = settings();
    await api.saveSettings(value);
    expect(invoke).toHaveBeenCalledWith('save_settings', { settings: value });
  });

  it('resolves a program from a path', async () => {
    await api.programFromPath('C:\\Programme\\Word\\winword.exe');
    expect(invoke).toHaveBeenCalledWith('program_from_path', {
      path: 'C:\\Programme\\Word\\winword.exe',
    });
  });

  it('tests a sound', async () => {
    const spec = sound();
    await api.testSound(spec);
    expect(invoke).toHaveBeenCalledWith('test_sound', { sound: spec });
  });

  it('changes the autostart', async () => {
    await api.setAutostart(true);
    expect(invoke).toHaveBeenCalledWith('set_autostart', { enabled: true });
  });

  it('passes backend errors through', async () => {
    const error = { code: 'hotkey_unavailable', message: 'Belegt' };
    vi.mocked(invoke).mockRejectedValueOnce(error);

    await expect(api.saveSettings(settings())).rejects.toBe(error);
  });
});

describe('events', () => {
  function capturedListener<T>(): EventCallback<T> {
    const listener = vi.mocked(listen).mock.calls[0]?.[1];
    if (listener === undefined) {
      throw new Error('listen was not called');
    }
    return listener;
  }

  it('forwards settings-changed payloads', async () => {
    const callback = vi.fn();

    await expect(api.onSettingsChanged(callback)).resolves.toBe(unlisten);
    expect(listen).toHaveBeenCalledWith('settings-changed', expect.any(Function));

    const payload = settings({ quietMode: true });
    capturedListener()({ event: 'settings-changed', id: 1, payload });
    expect(callback).toHaveBeenCalledWith(payload);
  });

  it('forwards the playing flag of playback-changed', async () => {
    const callback = vi.fn();

    await api.onPlaybackChanged(callback);
    expect(listen).toHaveBeenCalledWith('playback-changed', expect.any(Function));

    capturedListener()({ event: 'playback-changed', id: 2, payload: { playing: true } });
    expect(callback).toHaveBeenCalledWith(true);
  });
});

describe('onFileDrop', () => {
  it('translates the drag and drop events of the webview', async () => {
    const onDragDropEvent = vi.fn().mockResolvedValue(unlisten);
    vi.mocked(getCurrentWebview).mockReturnValue({ onDragDropEvent } as never);
    const handlers = { over: vi.fn(), drop: vi.fn(), leave: vi.fn() };

    await expect(api.onFileDrop(handlers)).resolves.toBe(unlisten);
    const handle = onDragDropEvent.mock.calls[0]?.[0] as (event: { payload: unknown }) => void;
    const position = { x: 10, y: 20 };

    handle({ payload: { type: 'enter', paths: ['/a.mp3'], position } });
    handle({ payload: { type: 'over', position } });
    expect(handlers.over).toHaveBeenCalledTimes(2);
    expect(handlers.over).toHaveBeenCalledWith(position);

    handle({ payload: { type: 'drop', paths: ['/a.mp3'], position } });
    expect(handlers.drop).toHaveBeenCalledWith(['/a.mp3'], position);

    handle({ payload: { type: 'leave' } });
    expect(handlers.leave).toHaveBeenCalledOnce();
  });
});

describe('onCloseRequested', () => {
  async function requestClose(allowed: boolean) {
    const onCloseRequested = vi.fn().mockResolvedValue(unlisten);
    vi.mocked(getCurrentWindow).mockReturnValue({ onCloseRequested } as never);
    await api.onCloseRequested(() => Promise.resolve(allowed));
    const handle = onCloseRequested.mock.calls[0]?.[0] as (event: {
      preventDefault: () => void;
    }) => Promise<void>;
    const event = { preventDefault: vi.fn() };
    await handle(event);
    return event;
  }

  it('lets the window close when the handler allows it', async () => {
    expect((await requestClose(true)).preventDefault).not.toHaveBeenCalled();
  });

  it('keeps the window open when the handler refuses', async () => {
    expect((await requestClose(false)).preventDefault).toHaveBeenCalledOnce();
  });
});

describe('dialogs', () => {
  it('picks a sound file with an audio filter', async () => {
    vi.mocked(open).mockResolvedValueOnce('/music/song.mp3');

    await expect(api.pickSoundFile()).resolves.toBe('/music/song.mp3');
    expect(open).toHaveBeenCalledWith({
      title: 'Sounddatei wählen',
      multiple: false,
      directory: false,
      filters: [{ name: 'Audiodateien', extensions: ['mp3', 'wav', 'flac', 'ogg', 'm4a'] }],
    });
  });

  it.each([
    ['windows', [{ name: 'Programme', extensions: ['exe'] }]],
    ['macos', [{ name: 'Programme', extensions: ['app'] }]],
    ['linux', []],
  ] as const)('picks a program file on %s', async (platform, filters) => {
    vi.mocked(open).mockResolvedValueOnce(null);

    await expect(api.pickProgramFile(platform)).resolves.toBeNull();
    expect(open).toHaveBeenCalledWith(expect.objectContaining({ filters, multiple: false }));
  });

  it('asks before destructive actions', async () => {
    vi.mocked(ask).mockResolvedValueOnce(true);

    await expect(api.confirmAction('Profil löschen?', 'Löschen')).resolves.toBe(true);
    expect(ask).toHaveBeenCalledWith('Profil löschen?', {
      title: 'SoundStarter',
      kind: 'warning',
      okLabel: 'Löschen',
      cancelLabel: 'Abbrechen',
    });
  });
});
