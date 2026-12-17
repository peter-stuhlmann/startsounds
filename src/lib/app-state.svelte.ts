// State of the settings window: the settings being edited, auto-save, playback and
// drag & drop. Components read this state and change it through its methods.
import * as api from './api';
import { Announcer } from './announcer.svelte';
import { DebouncedTask } from './debounce';
import { dropZoneAt } from './drop-zone';
import { AUDIO_FORMAT_LIST, fileName, isAudioFile } from './files';
import { loadKeyLabels, type KeyLabels } from './hotkeys';
import { jsonEqual } from './json';
import {
  activeProfileOf,
  createDefaultSound,
  findSlot,
  HOTKEY_NAMES,
  setActiveProfile,
  setHotkey,
  setQuietMode,
  setSound,
  soundOf,
  type HotkeyName,
} from './settings';
import { SLOT_TEXT } from './text';
import type { BuiltinSound, Capabilities, Profile, Settings, SoundSpec } from './types';

export const SAVE_DELAY_MS = 300;
export const SAVED_MESSAGE = 'Alles gespeichert.';

const HOTKEY_ERROR_CODES: ReadonlySet<string> = new Set(['hotkey_invalid', 'hotkey_unavailable']);

export type HotkeyErrors = Readonly<Record<HotkeyName, string | null>>;

export interface InitialData {
  settings: Settings;
  capabilities: Capabilities;
  builtinSounds: readonly BuiltinSound[];
  /** `null` when the autostart state could not be read. */
  autostart: boolean | null;
  keyLabels: KeyLabels;
}

/** Loads everything the window needs before it can show the settings. */
export async function loadAppState(): Promise<AppState> {
  const [settings, capabilities, builtinSounds, autostart, keyLabels] = await Promise.all([
    api.getSettings(),
    api.getCapabilities(),
    api.listBuiltinSounds(),
    api.getAutostart().catch(() => null),
    loadKeyLabels(),
  ]);
  return new AppState({ settings, capabilities, builtinSounds, autostart, keyLabels });
}

export class AppState {
  readonly capabilities: Capabilities;
  readonly builtinSounds: readonly BuiltinSound[];
  readonly keyLabels: KeyLabels;
  readonly announcer = new Announcer();

  settings: Settings;
  readonly activeProfile: Profile;
  autostart: boolean | null;
  autostartError: string | null = $state(null);
  hotkeyErrors: HotkeyErrors = $state.raw({ stopSound: null, toggleQuiet: null });
  /** A sound is playing (test or program sound). */
  playing = $state(false);
  /** Slot key of the sound editor whose test sound was started last. */
  activeTest: string | null = $state(null);
  /** Slot key of the drop zone under the pointer while files are dragged. */
  dropZone: string | null = $state(null);

  /** What the backend has stored, as far as this window knows. */
  #saved: Settings;
  /** The settings being saved right now. */
  #sending: Settings | null = null;
  /** A save failed; the next successful one is announced. */
  #saveFailed = false;
  #closeWarningShown = false;
  readonly #saver = new DebouncedTask(SAVE_DELAY_MS, () => this.#save());

  constructor(data: InitialData) {
    this.capabilities = data.capabilities;
    this.builtinSounds = data.builtinSounds;
    this.keyLabels = data.keyLabels;
    this.settings = $state.raw(data.settings);
    this.activeProfile = $derived(activeProfileOf(this.settings));
    this.autostart = $state(data.autostart);
    this.#saved = data.settings;
  }

  /** Applies a pure settings change and saves it shortly after. */
  update(change: (settings: Settings) => Settings): void {
    const next = change(this.settings);
    if (next !== this.settings) {
      this.settings = next;
      this.#saver.schedule();
    }
  }

  setHotkey(name: HotkeyName, accelerator: string | null): void {
    this.hotkeyErrors = { ...this.hotkeyErrors, [name]: null };
    this.update((settings) => setHotkey(settings, name, accelerator));
  }

  /** Saves pending changes now; resolves to `true` when nothing is left unsaved. */
  async flush(): Promise<boolean> {
    await this.#saver.flush();
    if (this.#saver.pending) {
      // A rejected hotkey was put back and the rest is due again: save that, too.
      await this.#saver.flush();
    }
    return this.settings === this.#saved;
  }

  /**
   * The backend reports its settings after every change: after a click in the tray menu,
   * which can only switch the profile or the quiet mode, and as an echo of every save of
   * this window. A value counts as a tray change only if it differs from everything this
   * window has saved or is saving, so a late echo never undoes a newer local edit.
   */
  applyTrayChange(remote: Settings): void {
    const known = this.#sending === null ? [this.#saved] : [this.#saved, this.#sending];
    const takeProfile = known.every((ours) => ours.activeProfileId !== remote.activeProfileId);
    const takeQuiet = known.every((ours) => ours.quietMode !== remote.quietMode);
    const merge = (local: Settings): Settings => {
      const withProfile = takeProfile ? setActiveProfile(local, remote.activeProfileId) : local;
      return takeQuiet ? setQuietMode(withProfile, remote.quietMode) : withProfile;
    };

    const before = this.settings;
    this.settings = merge(before);
    this.#saved = before === this.#saved ? this.settings : merge(this.#saved);
    if (this.#sending !== null && this.settings !== before) {
      // The save in progress may overwrite the tray change in the backend: save again.
      this.#saver.schedule();
    }

    const messages: string[] = [];
    if (this.settings.activeProfileId !== before.activeProfileId) {
      messages.push(`Profil „${this.activeProfile.name}“ ist jetzt aktiv.`);
    }
    if (this.settings.quietMode !== before.quietMode) {
      messages.push(this.settings.quietMode ? 'Ruhemodus ist an.' : 'Ruhemodus ist aus.');
    }
    if (messages.length > 0) {
      this.announcer.polite(messages.join(' '));
    }
  }

  // Playback

  setPlaying(playing: boolean): void {
    this.playing = playing;
    if (!playing) {
      this.activeTest = null;
    }
  }

  async testSound(slotKey: string, sound: SoundSpec): Promise<void> {
    this.activeTest = slotKey;
    try {
      await api.testSound(sound);
    } catch (error) {
      if (this.activeTest === slotKey) {
        this.activeTest = null;
      }
      this.announcer.assertive(api.errorMessage(error, 'Der Sound lässt sich nicht abspielen.'));
    }
  }

  async stopSound(): Promise<void> {
    this.activeTest = null;
    try {
      await api.stopSound();
    } catch (error) {
      this.announcer.assertive(api.errorMessage(error, 'Der Sound lässt sich nicht stoppen.'));
    }
  }

  // Autostart

  async setAutostart(enabled: boolean): Promise<void> {
    const previous = this.autostart;
    this.autostart = enabled;
    this.autostartError = null;
    try {
      await api.setAutostart(enabled);
      this.announcer.polite(
        enabled
          ? 'SoundStarter startet ab jetzt mit dem System.'
          : 'SoundStarter startet nicht mehr mit dem System.',
      );
    } catch (error) {
      this.autostart = previous;
      this.autostartError = api.errorMessage(error, 'Der Autostart lässt sich nicht ändern.');
      this.announcer.assertive(this.autostartError);
    }
  }

  // Drag & drop of sound files

  dragOver(point: api.PhysicalPoint): void {
    this.dropZone = dropZoneAt(point, window.devicePixelRatio);
  }

  dragLeave(): void {
    this.dropZone = null;
  }

  dropFiles(paths: readonly string[], point: api.PhysicalPoint): void {
    this.dropZone = null;
    const target = findSlot(this.activeProfile, dropZoneAt(point, window.devicePixelRatio));
    if (target === undefined) {
      this.announcer.polite(
        'Zieh die Datei direkt auf „Beim Start“ oder „Beim Schließen“ eines Programms.',
      );
      return;
    }
    const path = paths.find(isAudioFile);
    if (path === undefined) {
      this.announcer.assertive(`Das ist keine Sounddatei. Es gehen ${AUDIO_FORMAT_LIST}.`);
      return;
    }
    const { rule, slot } = target;
    const sound: SoundSpec = {
      ...(soundOf(rule, slot) ?? createDefaultSound()),
      source: { kind: 'file', path },
    };
    this.update((settings) => setSound(settings, this.activeProfile.id, rule.id, slot, sound));
    const ignored = paths.length > 1 ? ' Die anderen Dateien habe ich ignoriert.' : '';
    this.announcer.polite(
      `„${fileName(path)}“ spielt jetzt ${SLOT_TEXT[slot].phrase} von ${rule.program.displayName}.${ignored}`,
    );
  }

  // Backend events

  /** Subscribes to the backend; returns a function that unsubscribes again. */
  connect(): () => void {
    const settingsChanges = api.onSettingsChanged((remote) => {
      this.applyTrayChange(remote);
    });
    void settingsChanges.then(() => this.#catchUp());
    const subscriptions = [
      settingsChanges,
      api.onPlaybackChanged((playing) => {
        this.setPlaying(playing);
      }),
      api.onFileDrop({
        over: (point) => {
          this.dragOver(point);
        },
        drop: (paths, point) => {
          this.dropFiles(paths, point);
        },
        leave: () => {
          this.dragLeave();
        },
      }),
      api.onCloseRequested(() => this.#mayClose()),
    ];
    return () => {
      for (const subscription of subscriptions) {
        void subscription.then((unlisten) => {
          unlisten();
        });
      }
    };
  }

  /** The window loaded the settings before it listened: fetch tray changes made meanwhile. */
  async #catchUp(): Promise<void> {
    try {
      this.applyTrayChange(await api.getSettings());
    } catch {
      // Keep the loaded settings; later tray changes still arrive as events.
    }
  }

  /** Saves before the window closes. If that fails, warn once and keep the window open. */
  async #mayClose(): Promise<boolean> {
    if ((await this.flush()) || this.#closeWarningShown) {
      return true;
    }
    this.#closeWarningShown = true;
    this.announcer.assertive(
      'Deine letzte Änderung ist nicht gespeichert. Schließ das Fenster noch einmal, um sie zu verwerfen.',
    );
    return false;
  }

  // Auto-save

  async #save(): Promise<void> {
    const snapshot = this.settings;
    if (jsonEqual(snapshot, this.#saved)) {
      // Nothing new, e.g. a change undone in time or a rejected hotkey that was put back.
      this.#saved = snapshot;
      return;
    }
    this.#sending = snapshot;
    try {
      await api.saveSettings(snapshot);
      this.#saved = snapshot;
      this.#closeWarningShown = false;
      this.#announceSaved();
    } catch (error) {
      this.#handleSaveError(error, snapshot);
    } finally {
      this.#sending = null;
    }
  }

  /**
   * Saving happens all the time, so it is only shown. Screen readers hear about it when
   * it works again after a failure, unless a rejected hotkey is still shown at its field.
   */
  #announceSaved(): void {
    const hotkeyRejected = HOTKEY_NAMES.some((name) => this.hotkeyErrors[name] !== null);
    if (this.#saveFailed && !hotkeyRejected) {
      this.#saveFailed = false;
      this.announcer.polite(SAVED_MESSAGE);
    } else {
      this.announcer.show(SAVED_MESSAGE);
    }
  }

  /**
   * A rejected hotkey is shown at its field and put back to the stored value, so the
   * remaining changes can still be saved. Other errors are announced.
   */
  #handleSaveError(error: unknown, snapshot: Settings): void {
    const message = api.errorMessage(error, 'Unbekannter Fehler.');
    const rejected = isHotkeyError(error)
      ? HOTKEY_NAMES.filter(
          (name) =>
            snapshot.hotkeys[name] !== this.#saved.hotkeys[name] &&
            this.settings.hotkeys[name] === snapshot.hotkeys[name],
        )
      : [];
    this.#saveFailed = true;
    if (rejected.length === 0) {
      this.announcer.assertive(`Nicht gespeichert: ${message}`);
      return;
    }
    let settings = this.settings;
    let hotkeyErrors = this.hotkeyErrors;
    for (const name of rejected) {
      settings = setHotkey(settings, name, this.#saved.hotkeys[name]);
      hotkeyErrors = { ...hotkeyErrors, [name]: message };
    }
    this.settings = settings;
    this.hotkeyErrors = hotkeyErrors;
    this.announcer.assertive(`Tastenkürzel nicht gespeichert: ${message}`);
    this.#saver.schedule();
  }
}

function isHotkeyError(error: unknown): boolean {
  return api.isCommandError(error) && HOTKEY_ERROR_CODES.has(error.code);
}
