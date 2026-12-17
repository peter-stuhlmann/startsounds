// Contract between the settings window and the Rust backend (design doc, section 6).
// JSON is camelCase. Keep this file in sync with the backend.

export type BuiltinSoundId = 'fanfare' | 'tada' | 'ding' | 'levelup' | 'powerdown' | 'boing';

export type SoundSource = { kind: 'builtin'; id: BuiltinSoundId } | { kind: 'file'; path: string };

export interface SoundSpec {
  source: SoundSource;
  /** 0–100 */
  volumePercent: number;
  /** 0–600, 0 = play the whole sound */
  maxSeconds: number;
}

export interface Program {
  id: string;
  displayName: string;
}

export interface Rule {
  id: string;
  program: Program;
  onStart: SoundSpec | null;
  onExit: SoundSpec | null;
  muteWhilePlaying: boolean;
}

export interface Profile {
  id: string;
  name: string;
  rules: Rule[];
}

export interface Hotkeys {
  stopSound: string | null;
  toggleQuiet: string | null;
}

export interface Settings {
  schemaVersion: 1;
  activeProfileId: string;
  quietMode: boolean;
  hotkeys: Hotkeys;
  profiles: Profile[];
}

export interface Capabilities {
  platform: 'windows' | 'macos' | 'linux';
  canMute: boolean;
  muteUnavailableReason: string | null;
  globalHotkeys: boolean;
}

export type Platform = Capabilities['platform'];

export interface BuiltinSound {
  id: BuiltinSoundId;
  name: string;
}

export interface CommandError {
  code: string;
  message: string;
}

/** Payload of the `playback-changed` event. */
export interface PlaybackChanged {
  playing: boolean;
}
