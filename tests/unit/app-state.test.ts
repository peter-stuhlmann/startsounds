import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import * as api from '../../src/lib/api';
import {
  loadAppState,
  SAVE_DELAY_MS,
  SAVED_MESSAGE,
  type AppState,
} from '../../src/lib/app-state.svelte';
import {
  renameProfile,
  setActiveProfile,
  setHotkey,
  setQuietMode,
  slotKey,
  type HotkeyName,
} from '../../src/lib/settings';
import type { Settings } from '../../src/lib/types';
import { createApp } from '../helpers/app';
import { profile, rule, settings, sound, WORD } from '../helpers/fixtures';
import { backend, unlisten } from '../helpers/mock-api';

vi.mock(import('../../src/lib/api'), () => import('../helpers/mock-api'));

const hotkeyError = (code = 'hotkey_unavailable') => ({ code, message: 'Schon belegt.' });

async function waitForSave(): Promise<void> {
  await vi.advanceTimersByTimeAsync(SAVE_DELAY_MS);
}

function lastSaved(): Settings | undefined {
  return vi.mocked(api.saveSettings).mock.lastCall?.[0];
}

/** Makes the next save wait until `finish` is called. */
function holdNextSave(): { finish: () => Promise<void> } {
  let resolve: () => void = () => undefined;
  vi.mocked(api.saveSettings).mockImplementationOnce(
    () =>
      new Promise<void>((resolveSave) => {
        resolve = resolveSave;
      }),
  );
  return {
    finish: async () => {
      resolve();
      await vi.advanceTimersByTimeAsync(0);
    },
  };
}

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
});

describe('loadAppState', () => {
  it('loads settings, capabilities, sounds and autostart', async () => {
    vi.mocked(api.getAutostart).mockResolvedValueOnce(true);

    const app = await loadAppState();

    expect(app.settings).toEqual(settings());
    expect(app.capabilities.platform).toBe('windows');
    expect(app.builtinSounds).toHaveLength(6);
    expect(app.autostart).toBe(true);
    expect(app.keyLabels).toEqual(new Map());
  });

  it('treats an unreadable autostart as unknown', async () => {
    vi.mocked(api.getAutostart).mockRejectedValueOnce({ code: 'autostart_failed', message: 'x' });

    expect((await loadAppState()).autostart).toBeNull();
  });

  it('fails when the settings cannot be loaded', async () => {
    vi.mocked(api.getSettings).mockRejectedValueOnce('Keine Verbindung');

    await expect(loadAppState()).rejects.toBe('Keine Verbindung');
  });
});

describe('auto-save', () => {
  it('saves 300 ms after the last change and shows it without announcing it', async () => {
    const app = createApp();

    app.update((current) => setQuietMode(current, true));
    await vi.advanceTimersByTimeAsync(SAVE_DELAY_MS - 1);
    app.update((current) => renameProfile(current, 'office', 'Office'));
    await vi.advanceTimersByTimeAsync(SAVE_DELAY_MS - 1);
    expect(api.saveSettings).not.toHaveBeenCalled();

    await vi.advanceTimersByTimeAsync(1);
    expect(api.saveSettings).toHaveBeenCalledOnce();
    expect(lastSaved()?.quietMode).toBe(true);
    expect(lastSaved()?.profiles[0]?.name).toBe('Office');
    expect(app.announcer.current).toMatchObject({ text: SAVED_MESSAGE, politeness: 'off' });
  });

  it('ignores changes that change nothing', async () => {
    const app = createApp();

    app.update((current) => current);
    await waitForSave();

    expect(api.saveSettings).not.toHaveBeenCalled();
  });

  it('does not save a change that was undone in time', async () => {
    const app = createApp();

    app.update((current) => setQuietMode(current, true));
    app.update((current) => setQuietMode(current, false));
    await waitForSave();

    expect(api.saveSettings).not.toHaveBeenCalled();
    await expect(app.flush()).resolves.toBe(true);
  });

  it('announces the first save that works after a failed one', async () => {
    const app = createApp();
    vi.mocked(api.saveSettings).mockRejectedValueOnce({ code: 'invalid_settings', message: 'x' });
    app.update((current) => setQuietMode(current, true));
    await waitForSave();

    app.update((current) => renameProfile(current, 'office', 'Office'));
    await waitForSave();
    expect(app.announcer.current).toMatchObject({ text: SAVED_MESSAGE, politeness: 'polite' });

    app.update((current) => renameProfile(current, 'office', 'Büro'));
    await waitForSave();
    expect(app.announcer.current?.politeness).toBe('off');
  });

  it('derives the active profile from the settings', () => {
    const app = createApp();
    expect(app.activeProfile.name).toBe('Büro');

    app.update((current) => ({ ...current, activeProfileId: 'evening' }));
    expect(app.activeProfile.name).toBe('Feierabend');
  });

  it('announces other save errors and keeps the changes', async () => {
    const app = createApp();
    vi.mocked(api.saveSettings).mockRejectedValueOnce({
      code: 'invalid_settings',
      message: 'Profilname fehlt.',
    });

    app.update((current) => setQuietMode(current, true));
    await waitForSave();

    expect(app.settings.quietMode).toBe(true);
    expect(app.announcer.current).toMatchObject({
      text: 'Nicht gespeichert: Profilname fehlt.',
      politeness: 'assertive',
    });
  });

  it('names unknown save errors', async () => {
    const app = createApp();
    vi.mocked(api.saveSettings).mockRejectedValueOnce(new Error('IPC down'));

    app.update((current) => setQuietMode(current, true));
    await waitForSave();

    expect(app.announcer.current?.text).toBe('Nicht gespeichert: Unbekannter Fehler.');
  });

  describe('rejected hotkeys', () => {
    it.each(['hotkey_invalid', 'hotkey_unavailable'])(
      'puts back the hotkey, shows %s at the field and saves the rest',
      async (code) => {
        const app = createApp();
        vi.mocked(api.saveSettings).mockRejectedValueOnce(hotkeyError(code));

        app.setHotkey('stopSound', 'Alt+F4');
        app.update((current) => setQuietMode(current, true));
        await waitForSave();

        expect(app.settings.hotkeys.stopSound).toBe('CommandOrControl+Alt+Shift+S');
        expect(app.hotkeyErrors).toEqual({ stopSound: 'Schon belegt.', toggleQuiet: null });
        expect(app.announcer.current).toMatchObject({
          text: 'Tastenkürzel nicht gespeichert: Schon belegt.',
          politeness: 'assertive',
        });

        await waitForSave();
        expect(api.saveSettings).toHaveBeenCalledTimes(2);
        expect(lastSaved()?.hotkeys.stopSound).toBe('CommandOrControl+Alt+Shift+S');
        expect(lastSaved()?.quietMode).toBe(true);
        expect(app.hotkeyErrors.stopSound).toBe('Schon belegt.');
        // The rest is saved, but the error stays visible.
        expect(app.announcer.current?.text).toBe('Tastenkürzel nicht gespeichert: Schon belegt.');
      },
    );

    it('saves nothing more when only the hotkey had changed', async () => {
      const app = createApp();
      vi.mocked(api.saveSettings).mockRejectedValueOnce(hotkeyError());

      app.setHotkey('stopSound', 'Alt+F4');
      await waitForSave();
      await waitForSave();

      expect(api.saveSettings).toHaveBeenCalledOnce();
      expect(app.hotkeyErrors.stopSound).toBe('Schon belegt.');
      expect(app.announcer.current).toMatchObject({
        text: 'Tastenkürzel nicht gespeichert: Schon belegt.',
        politeness: 'assertive',
      });
      await expect(app.flush()).resolves.toBe(true);
    });

    it('announces saving again once the hotkey is fixed', async () => {
      const app = createApp();
      vi.mocked(api.saveSettings).mockRejectedValueOnce(hotkeyError());
      app.setHotkey('stopSound', 'Alt+F4');
      await waitForSave();

      app.setHotkey('stopSound', 'Alt+F8');
      await waitForSave();

      expect(lastSaved()?.hotkeys.stopSound).toBe('Alt+F8');
      expect(app.announcer.current).toMatchObject({ text: SAVED_MESSAGE, politeness: 'polite' });
    });

    it('clears the error when the hotkey is changed again', async () => {
      const app = createApp();
      vi.mocked(api.saveSettings).mockRejectedValueOnce(hotkeyError());

      app.setHotkey('toggleQuiet', 'Alt+KeyQ');
      await waitForSave();
      expect(app.hotkeyErrors.toggleQuiet).toBe('Schon belegt.');

      app.setHotkey('toggleQuiet', 'Alt+KeyW');
      expect(app.hotkeyErrors.toggleQuiet).toBeNull();
    });

    it('keeps a hotkey that was changed again while saving', async () => {
      const app = createApp();
      let reject: (reason: unknown) => void = () => undefined;
      vi.mocked(api.saveSettings).mockImplementationOnce(
        () =>
          new Promise((_, rejectSave) => {
            reject = rejectSave;
          }),
      );

      app.setHotkey('stopSound', 'Alt+KeyA');
      await waitForSave();
      app.setHotkey('stopSound', 'Alt+KeyB');
      reject(hotkeyError());
      await vi.advanceTimersByTimeAsync(0);

      expect(app.settings.hotkeys.stopSound).toBe('Alt+KeyB');
      expect(app.hotkeyErrors.stopSound).toBeNull();
      expect(app.announcer.current?.text).toBe('Nicht gespeichert: Schon belegt.');
    });

    it('announces a hotkey error that no changed hotkey explains', async () => {
      const app = createApp();
      vi.mocked(api.saveSettings).mockRejectedValueOnce(hotkeyError());

      app.update((current) => setQuietMode(current, true));
      await waitForSave();

      expect(app.hotkeyErrors).toEqual({ stopSound: null, toggleQuiet: null });
      expect(app.announcer.current?.text).toBe('Nicht gespeichert: Schon belegt.');
    });

    it.each<HotkeyName>(['stopSound', 'toggleQuiet'])(
      'reverts both hotkeys when both were rejected (%s first)',
      async (first) => {
        const app = createApp();
        vi.mocked(api.saveSettings).mockRejectedValueOnce(hotkeyError());
        const second: HotkeyName = first === 'stopSound' ? 'toggleQuiet' : 'stopSound';

        app.update((current) => setHotkey(setHotkey(current, first, 'F1'), second, 'F2'));
        await waitForSave();

        expect(app.settings.hotkeys).toEqual(settings().hotkeys);
        expect(app.hotkeyErrors).toEqual({
          stopSound: 'Schon belegt.',
          toggleQuiet: 'Schon belegt.',
        });
      },
    );
  });
});

describe('flush', () => {
  it('saves pending changes at once', async () => {
    const app = createApp();
    app.update((current) => setQuietMode(current, true));

    await expect(app.flush()).resolves.toBe(true);
    expect(api.saveSettings).toHaveBeenCalledOnce();
  });

  it('saves the rest after a rejected hotkey in the same go', async () => {
    const app = createApp();
    vi.mocked(api.saveSettings).mockRejectedValueOnce(hotkeyError());
    app.setHotkey('stopSound', 'Alt+F4');
    app.update((current) => setQuietMode(current, true));

    await expect(app.flush()).resolves.toBe(true);
    expect(api.saveSettings).toHaveBeenCalledTimes(2);
    expect(lastSaved()?.quietMode).toBe(true);
  });

  it('reports unsaved changes when saving fails', async () => {
    const app = createApp();
    vi.mocked(api.saveSettings).mockRejectedValueOnce({ code: 'invalid_settings', message: 'x' });
    app.update((current) => setQuietMode(current, true));

    await expect(app.flush()).resolves.toBe(false);
  });

  it('has nothing to do without changes', async () => {
    await expect(createApp().flush()).resolves.toBe(true);
    expect(api.saveSettings).not.toHaveBeenCalled();
  });
});

describe('applyTrayChange', () => {
  it('takes over the active profile and the quiet mode and announces both', () => {
    const app = createApp();

    app.applyTrayChange(settings({ activeProfileId: 'evening', quietMode: true }));

    expect(app.activeProfile.name).toBe('Feierabend');
    expect(app.settings.quietMode).toBe(true);
    expect(app.announcer.current).toMatchObject({
      text: 'Profil „Feierabend“ ist jetzt aktiv. Ruhemodus ist an.',
      politeness: 'polite',
    });
  });

  it('announces when the quiet mode goes off', () => {
    const app = createApp({ settings: settings({ quietMode: true }) });

    app.applyTrayChange(settings({ quietMode: false }));

    expect(app.announcer.current?.text).toBe('Ruhemodus ist aus.');
  });

  it('stays silent when nothing changed', () => {
    const app = createApp();

    app.applyTrayChange(settings());

    expect(app.announcer.current).toBeNull();
  });

  it('does not save what the backend already has', async () => {
    const app = createApp();

    app.applyTrayChange(settings({ quietMode: true }));

    await expect(app.flush()).resolves.toBe(true);
    expect(api.saveSettings).not.toHaveBeenCalled();
  });

  it('keeps local edits and saves them together with the tray change', async () => {
    const app = createApp();
    app.update((current) => renameProfile(current, 'office', 'Office'));

    app.applyTrayChange(settings({ quietMode: true }));
    await waitForSave();

    expect(lastSaved()?.profiles[0]?.name).toBe('Office');
    expect(lastSaved()?.quietMode).toBe(true);
  });

  describe("echoes of the window's own saves", () => {
    it('ignores an echo that arrives while the save is still running', async () => {
      const app = createApp();
      const save = holdNextSave();
      app.update((current) => setActiveProfile(current, 'evening'));
      await waitForSave();

      // Arrow keys on the profile list: the next change is made before the echo arrives.
      app.update((current) => setActiveProfile(current, 'office'));
      app.applyTrayChange(settings({ activeProfileId: 'evening' }));

      expect(app.activeProfile.id).toBe('office');
      expect(app.announcer.current).toBeNull();
      await save.finish();
      await waitForSave();
      expect(lastSaved()?.activeProfileId).toBe('office');
    });

    it('ignores a late echo of an older save', async () => {
      const app = createApp();
      app.update((current) => setQuietMode(current, true));
      await waitForSave();
      app.update((current) => setQuietMode(current, false));

      app.applyTrayChange(settings({ quietMode: true }));

      expect(app.settings.quietMode).toBe(false);
      await waitForSave();
      expect(lastSaved()?.quietMode).toBe(false);
    });

    it('takes over a tray change made during a save and saves it again afterwards', async () => {
      const app = createApp();
      const save = holdNextSave();
      app.update((current) => renameProfile(current, 'office', 'Office'));
      await waitForSave();

      app.applyTrayChange(settings({ quietMode: true }));
      expect(app.settings.quietMode).toBe(true);
      expect(app.announcer.current?.text).toBe('Ruhemodus ist an.');

      await save.finish();
      await waitForSave();
      expect(api.saveSettings).toHaveBeenCalledTimes(2);
      expect(lastSaved()).toMatchObject({ quietMode: true });
      expect(lastSaved()?.profiles[0]?.name).toBe('Office');
    });

    it('does not save again when a save is running and nothing was taken over', async () => {
      const app = createApp();
      const save = holdNextSave();
      app.update((current) => setQuietMode(current, true));
      await waitForSave();

      app.applyTrayChange(settings({ quietMode: true }));
      await save.finish();
      await waitForSave();

      expect(api.saveSettings).toHaveBeenCalledOnce();
    });
  });
});

describe('playback', () => {
  it('marks the editor that started a test', async () => {
    const app = createApp();
    const key = slotKey('rule-teams', 'start');

    await app.testSound(key, sound());

    expect(api.testSound).toHaveBeenCalledWith(sound());
    expect(app.activeTest).toBe(key);
  });

  it('follows the playback state and forgets the test when playback ends', async () => {
    const app = createApp();
    await app.testSound('key', sound());

    app.setPlaying(true);
    expect(app.playing).toBe(true);
    expect(app.activeTest).toBe('key');

    app.setPlaying(false);
    expect(app.playing).toBe(false);
    expect(app.activeTest).toBeNull();
  });

  it('announces a failed test', async () => {
    const app = createApp();
    vi.mocked(api.testSound).mockRejectedValueOnce({
      code: 'playback_failed',
      message: 'Datei fehlt.',
    });

    await app.testSound('key', sound());

    expect(app.activeTest).toBeNull();
    expect(app.announcer.current).toMatchObject({ text: 'Datei fehlt.', politeness: 'assertive' });
  });

  it('keeps a newer test when an older one fails', async () => {
    const app = createApp();
    let reject: (reason: unknown) => void = () => undefined;
    vi.mocked(api.testSound).mockImplementationOnce(
      () =>
        new Promise((_, rejectTest) => {
          reject = rejectTest;
        }),
    );

    const older = app.testSound('older', sound());
    await app.testSound('newer', sound());
    reject('kaputt');
    await older;

    expect(app.activeTest).toBe('newer');
  });

  it('stops the sound', async () => {
    const app = createApp();
    await app.testSound('key', sound());

    await app.stopSound();

    expect(api.stopSound).toHaveBeenCalledOnce();
    expect(app.activeTest).toBeNull();
  });

  it('announces when stopping fails', async () => {
    const app = createApp();
    vi.mocked(api.stopSound).mockRejectedValueOnce(undefined);

    await app.stopSound();

    expect(app.announcer.current?.text).toBe('Der Sound lässt sich nicht stoppen.');
  });
});

describe('autostart', () => {
  it.each([
    [true, 'SoundStarter startet ab jetzt mit dem System.'],
    [false, 'SoundStarter startet nicht mehr mit dem System.'],
  ])('switches the autostart to %s', async (enabled, message) => {
    const app = createApp({ autostart: !enabled });

    await app.setAutostart(enabled);

    expect(api.setAutostart).toHaveBeenCalledWith(enabled);
    expect(app.autostart).toBe(enabled);
    expect(app.autostartError).toBeNull();
    expect(app.announcer.current?.text).toBe(message);
  });

  it('switches back and explains when it fails', async () => {
    const app = createApp({ autostart: false });
    vi.mocked(api.setAutostart).mockRejectedValueOnce({
      code: 'autostart_failed',
      message: 'Keine Berechtigung.',
    });

    await app.setAutostart(true);

    expect(app.autostart).toBe(false);
    expect(app.autostartError).toBe('Keine Berechtigung.');
    expect(app.announcer.current).toMatchObject({
      text: 'Keine Berechtigung.',
      politeness: 'assertive',
    });
  });

  it('clears an old error on the next attempt', async () => {
    const app = createApp();
    vi.mocked(api.setAutostart).mockRejectedValueOnce('kaputt');
    await app.setAutostart(true);

    await app.setAutostart(true);

    expect(app.autostartError).toBeNull();
  });
});

describe('drag and drop', () => {
  const twoRules = settings({
    profiles: [
      profile({
        rules: [rule(), rule({ id: 'rule-word', program: WORD, onStart: null })],
      }),
    ],
  });

  function pointAt(zone: string | null) {
    document.body.innerHTML =
      zone === null
        ? '<p id="target">Nichts</p>'
        : `<div data-drop-zone="${zone}"><span id="target"></span></div>`;
    const target = document.getElementById('target');
    Object.defineProperty(document, 'elementFromPoint', {
      value: () => target,
      configurable: true,
    });
    return { x: 10, y: 10 };
  }

  afterEach(() => {
    document.body.innerHTML = '';
  });

  it('highlights the zone under the pointer and clears it on leave', () => {
    const app = createApp();

    app.dragOver(pointAt('start:rule-teams'));
    expect(app.dropZone).toBe('start:rule-teams');

    app.dragLeave();
    expect(app.dropZone).toBeNull();
  });

  it('uses the dropped file and keeps volume and duration', () => {
    const app = createApp();
    app.dragOver(pointAt('start:rule-teams'));

    app.dropFiles(['C:\\Musik\\intro.mp3'], pointAt('start:rule-teams'));

    expect(app.dropZone).toBeNull();
    expect(app.activeProfile.rules[0]?.onStart).toEqual({
      ...sound(),
      source: { kind: 'file', path: 'C:\\Musik\\intro.mp3' },
    });
    expect(app.announcer.current).toMatchObject({
      text: '„intro.mp3“ spielt jetzt beim Start von Microsoft Teams.',
      politeness: 'polite',
    });
  });

  it('switches a silent slot on with the default sound settings', () => {
    const app = createApp({ settings: twoRules });

    app.dropFiles(['/notes.txt', '/music/bye.ogg', '/music/other.wav'], pointAt('exit:rule-word'));

    expect(app.activeProfile.rules[1]?.onExit).toEqual({
      source: { kind: 'file', path: '/music/bye.ogg' },
      volumePercent: 80,
      maxSeconds: 15,
    });
    expect(app.announcer.current?.text).toBe(
      '„bye.ogg“ spielt jetzt beim Schließen von Microsoft Word. Die anderen Dateien habe ich ignoriert.',
    );
  });

  it('explains where to drop when the pointer is outside every zone', () => {
    const app = createApp();

    app.dropFiles(['/music/song.mp3'], pointAt(null));

    expect(app.announcer.current?.text).toBe(
      'Zieh die Datei direkt auf „Beim Start“ oder „Beim Schließen“ eines Programms.',
    );
    expect(app.settings).toEqual(settings());
  });

  it('ignores zones of rules that no longer exist', () => {
    const app = createApp();

    app.dropFiles(['/music/song.mp3'], pointAt('start:removed-rule'));

    expect(app.settings).toEqual(settings());
  });

  it('rejects files that are no sounds', () => {
    const app = createApp();

    app.dropFiles(['/docs/brief.pdf'], pointAt('start:rule-teams'));

    expect(app.announcer.current).toMatchObject({
      text: 'Das ist keine Sounddatei. Es gehen MP3, WAV, FLAC, OGG und M4A.',
      politeness: 'assertive',
    });
    expect(app.settings).toEqual(settings());
  });
});

describe('catching up after subscribing', () => {
  it('fetches the settings again once it listens, for tray changes made meanwhile', async () => {
    vi.mocked(api.getSettings).mockResolvedValueOnce(settings({ activeProfileId: 'evening' }));
    const app = createApp();

    app.connect();
    await vi.advanceTimersByTimeAsync(0);

    expect(app.activeProfile.id).toBe('evening');
    expect(app.announcer.current?.text).toBe('Profil „Feierabend“ ist jetzt aktiv.');
  });

  it('keeps the loaded settings when fetching them again fails', async () => {
    vi.mocked(api.getSettings).mockRejectedValueOnce('offline');
    const app = createApp();

    app.connect();
    await vi.advanceTimersByTimeAsync(0);

    expect(app.settings).toEqual(settings());
    expect(app.announcer.current).toBeNull();
  });
});

describe('connect', () => {
  let app: AppState;
  let disconnect: () => void;

  beforeEach(() => {
    app = createApp();
    disconnect = app.connect();
  });

  it('follows tray changes and playback', () => {
    backend.settingsChanged?.(settings({ quietMode: true }));
    expect(app.settings.quietMode).toBe(true);

    backend.playbackChanged?.(true);
    expect(app.playing).toBe(true);
  });

  it('routes file drops', () => {
    document.body.innerHTML = '<div data-drop-zone="exit:rule-teams"><i id="t"></i></div>';
    const target = document.getElementById('t');
    Object.defineProperty(document, 'elementFromPoint', {
      value: () => target,
      configurable: true,
    });

    backend.fileDrop?.over({ x: 1, y: 1 });
    expect(app.dropZone).toBe('exit:rule-teams');
    backend.fileDrop?.leave();
    expect(app.dropZone).toBeNull();
    backend.fileDrop?.drop(['/a.wav'], { x: 1, y: 1 });
    expect(app.activeProfile.rules[0]?.onExit?.source).toEqual({ kind: 'file', path: '/a.wav' });

    document.body.innerHTML = '';
  });

  it('unsubscribes from everything', async () => {
    disconnect();
    await vi.advanceTimersByTimeAsync(0);

    expect(unlisten).toHaveBeenCalledTimes(4);
  });

  describe('closing the window', () => {
    it('saves pending changes first', async () => {
      app.update((current) => setQuietMode(current, true));

      await expect(backend.closeRequested?.()).resolves.toBe(true);
      expect(api.saveSettings).toHaveBeenCalledOnce();
    });

    it('closes after a rejected hotkey without a warning', async () => {
      vi.mocked(api.saveSettings).mockRejectedValueOnce(hotkeyError());
      app.setHotkey('toggleQuiet', 'Alt+F9');

      await expect(backend.closeRequested?.()).resolves.toBe(true);
    });

    it('warns once when saving fails, then lets the window close', async () => {
      vi.mocked(api.saveSettings).mockRejectedValue({ code: 'invalid_settings', message: 'x' });
      app.update((current) => setQuietMode(current, true));

      await expect(backend.closeRequested?.()).resolves.toBe(false);
      expect(app.announcer.current).toMatchObject({
        text: 'Deine letzte Änderung ist nicht gespeichert. Schließ das Fenster noch einmal, um sie zu verwerfen.',
        politeness: 'assertive',
      });

      await expect(backend.closeRequested?.()).resolves.toBe(true);
    });

    it('warns again after a later successful save', async () => {
      vi.mocked(api.saveSettings).mockRejectedValueOnce({ code: 'invalid_settings', message: 'x' });
      app.update((current) => setQuietMode(current, true));
      await expect(backend.closeRequested?.()).resolves.toBe(false);
      await expect(app.flush()).resolves.toBe(true);

      vi.mocked(api.saveSettings).mockRejectedValueOnce({ code: 'invalid_settings', message: 'x' });
      app.update((current) => setQuietMode(current, false));

      await expect(backend.closeRequested?.()).resolves.toBe(false);
    });
  });
});
