import type { InitialData } from '../../src/lib/app-state.svelte';
import type {
  BuiltinSound,
  Capabilities,
  Profile,
  Program,
  Rule,
  Settings,
  SoundSpec,
} from '../../src/lib/types';

export const TEAMS: Program = { id: 'ms-teams.exe', displayName: 'Microsoft Teams' };
export const WORD: Program = { id: 'winword.exe', displayName: 'Microsoft Word' };
export const OUTLOOK: Program = { id: 'outlook.exe', displayName: 'Outlook' };

export const BUILTIN_SOUNDS: BuiltinSound[] = [
  { id: 'fanfare', name: 'Fanfare' },
  { id: 'tada', name: 'Tada' },
  { id: 'ding', name: 'Ding' },
  { id: 'levelup', name: 'Level-up' },
  { id: 'powerdown', name: 'Power-down' },
  { id: 'boing', name: 'Boing' },
];

export function capabilities(overrides: Partial<Capabilities> = {}): Capabilities {
  return {
    platform: 'windows',
    canMute: true,
    muteUnavailableReason: null,
    globalHotkeys: true,
    ...overrides,
  };
}

export function sound(overrides: Partial<SoundSpec> = {}): SoundSpec {
  return {
    source: { kind: 'builtin', id: 'tada' },
    volumePercent: 70,
    maxSeconds: 10,
    ...overrides,
  };
}

export function rule(overrides: Partial<Rule> = {}): Rule {
  return {
    id: 'rule-teams',
    program: TEAMS,
    onStart: sound(),
    onExit: null,
    muteWhilePlaying: false,
    ...overrides,
  };
}

export function profile(overrides: Partial<Profile> = {}): Profile {
  return { id: 'office', name: 'Büro', rules: [rule()], ...overrides };
}

/** "Büro" (active, with Microsoft Teams) and "Feierabend" (no programs). */
export function settings(overrides: Partial<Settings> = {}): Settings {
  return {
    schemaVersion: 1,
    activeProfileId: 'office',
    quietMode: false,
    hotkeys: {
      stopSound: 'CommandOrControl+Alt+Shift+S',
      toggleQuiet: 'CommandOrControl+Alt+Shift+R',
    },
    profiles: [profile(), { id: 'evening', name: 'Feierabend', rules: [] }],
    ...overrides,
  };
}

export function initialData(overrides: Partial<InitialData> = {}): InitialData {
  return {
    settings: settings(),
    capabilities: capabilities(),
    builtinSounds: BUILTIN_SOUNDS,
    autostart: false,
    keyLabels: new Map(),
    ...overrides,
  };
}
