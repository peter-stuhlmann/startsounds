// Pure, immutable helpers for the settings model. Every helper returns the very same
// object when nothing changes, so callers can skip saving with a reference check.
import type { Hotkeys, Profile, Program, Rule, Settings, SoundSpec } from './types';

export type SoundSlot = 'start' | 'exit';
export type HotkeyName = keyof Hotkeys;

export const SLOTS: readonly SoundSlot[] = ['start', 'exit'];
export const HOTKEY_NAMES: readonly HotkeyName[] = ['stopSound', 'toggleQuiet'];
export const PROFILE_NAME_MAX_LENGTH = 40;
export const MAX_SECONDS_LIMIT = 600;
export const NEW_PROFILE_NAME = 'Neues Profil';
const COPY_SUFFIX = ' (Kopie)';

export function createDefaultSound(): SoundSpec {
  return { source: { kind: 'builtin', id: 'fanfare' }, volumePercent: 80, maxSeconds: 15 };
}

/** A new rule plays the default sound when the program starts. */
export function createRule(program: Program): Rule {
  return {
    id: crypto.randomUUID(),
    program,
    onStart: createDefaultSound(),
    onExit: null,
    muteWhilePlaying: false,
  };
}

// Profiles

/** The active profile; falls back to the first one if the id is unknown. */
export function activeProfileOf(settings: Settings): Profile {
  const profile =
    settings.profiles.find(({ id }) => id === settings.activeProfileId) ?? settings.profiles[0];
  if (profile === undefined) {
    throw new Error('Settings contain no profile.');
  }
  return profile;
}

/** Validation message for a profile name, or `null` when it is fine. */
export function profileNameError(name: string): string | null {
  if (name.trim().length === 0) {
    return 'Bitte gib dem Profil einen Namen.';
  }
  if (characterCount(name) > PROFILE_NAME_MAX_LENGTH) {
    return `Der Name darf höchstens ${String(PROFILE_NAME_MAX_LENGTH)} Zeichen lang sein.`;
  }
  return null;
}

/** Adds a profile with a unique name based on `name` and makes it active. */
export function addProfile(settings: Settings, name: string): Settings {
  const profile: Profile = {
    id: crypto.randomUUID(),
    name: uniqueProfileName(settings, name),
    rules: [],
  };
  return {
    ...settings,
    profiles: [...settings.profiles, profile],
    activeProfileId: profile.id,
  };
}

/** Copies a profile as "<Name> (Kopie)" right after the original and makes it active. */
export function duplicateProfile(settings: Settings, profileId: string): Settings {
  const index = settings.profiles.findIndex(({ id }) => id === profileId);
  const source = settings.profiles[index];
  if (source === undefined) {
    return settings;
  }
  const copy: Profile = {
    id: crypto.randomUUID(),
    name: uniqueProfileName(settings, fitName(source.name, COPY_SUFFIX)),
    rules: source.rules.map((rule) => ({ ...rule, id: crypto.randomUUID() })),
  };
  return {
    ...settings,
    profiles: [
      ...settings.profiles.slice(0, index + 1),
      copy,
      ...settings.profiles.slice(index + 1),
    ],
    activeProfileId: copy.id,
  };
}

export function renameProfile(settings: Settings, profileId: string, name: string): Settings {
  return updateProfile(settings, profileId, (profile) =>
    profile.name === name ? profile : { ...profile, name },
  );
}

/** Removes a profile. The last remaining profile cannot be removed. */
export function removeProfile(settings: Settings, profileId: string): Settings {
  const index = settings.profiles.findIndex(({ id }) => id === profileId);
  const neighbour = settings.profiles[index - 1] ?? settings.profiles[index + 1];
  if (index === -1 || neighbour === undefined) {
    return settings;
  }
  return {
    ...settings,
    profiles: settings.profiles.filter(({ id }) => id !== profileId),
    activeProfileId:
      settings.activeProfileId === profileId ? neighbour.id : settings.activeProfileId,
  };
}

export function setActiveProfile(settings: Settings, profileId: string): Settings {
  const exists = settings.profiles.some(({ id }) => id === profileId);
  return exists && settings.activeProfileId !== profileId
    ? { ...settings, activeProfileId: profileId }
    : settings;
}

// Rules

/** Program ids are compared case-insensitively (design doc, section 4). */
export function programKey(programId: string): string {
  return programId.toLowerCase();
}

export function hasProgram(profile: Profile, programId: string): boolean {
  const key = programKey(programId);
  return profile.rules.some((rule) => programKey(rule.program.id) === key);
}

/** Appends a rule (see `createRule`); a program is added at most once per profile. */
export function addRule(settings: Settings, profileId: string, rule: Rule): Settings {
  return updateProfile(settings, profileId, (profile) =>
    hasProgram(profile, rule.program.id)
      ? profile
      : { ...profile, rules: [...profile.rules, rule] },
  );
}

export function updateRule(
  settings: Settings,
  profileId: string,
  ruleId: string,
  change: (rule: Rule) => Rule,
): Settings {
  return updateProfile(settings, profileId, (profile) => {
    const rules = updateById(profile.rules, ruleId, change);
    return rules === profile.rules ? profile : { ...profile, rules };
  });
}

export function removeRule(settings: Settings, profileId: string, ruleId: string): Settings {
  return updateProfile(settings, profileId, (profile) =>
    profile.rules.some(({ id }) => id === ruleId)
      ? { ...profile, rules: profile.rules.filter(({ id }) => id !== ruleId) }
      : profile,
  );
}

export function soundOf(rule: Rule, slot: SoundSlot): SoundSpec | null {
  return slot === 'start' ? rule.onStart : rule.onExit;
}

/** Sets or clears a sound. Without a start sound there is nothing to mute while playing. */
export function setSound(
  settings: Settings,
  profileId: string,
  ruleId: string,
  slot: SoundSlot,
  sound: SoundSpec | null,
): Settings {
  return updateRule(settings, profileId, ruleId, (rule) =>
    slot === 'start'
      ? { ...rule, onStart: sound, muteWhilePlaying: sound !== null && rule.muteWhilePlaying }
      : { ...rule, onExit: sound },
  );
}

export function setMuteWhilePlaying(
  settings: Settings,
  profileId: string,
  ruleId: string,
  mute: boolean,
): Settings {
  return updateRule(settings, profileId, ruleId, (rule) => {
    const muteWhilePlaying = mute && rule.onStart !== null;
    return rule.muteWhilePlaying === muteWhilePlaying ? rule : { ...rule, muteWhilePlaying };
  });
}

/** Parses the "max. duration" field: whole seconds from 0 to 600, otherwise `null`. */
export function parseMaxSeconds(text: string): number | null {
  const trimmed = text.trim();
  if (!/^\d{1,3}$/.test(trimmed)) {
    return null;
  }
  const seconds = Number(trimmed);
  return seconds <= MAX_SECONDS_LIMIT ? seconds : null;
}

// Slots: one sound editor per rule and slot, identified by a string key.

export function slotKey(ruleId: string, slot: SoundSlot): string {
  return `${slot}:${ruleId}`;
}

export function findSlot(
  profile: Profile,
  key: string | null,
): { rule: Rule; slot: SoundSlot } | undefined {
  for (const rule of profile.rules) {
    const slot = SLOTS.find((candidate) => slotKey(rule.id, candidate) === key);
    if (slot !== undefined) {
      return { rule, slot };
    }
  }
  return undefined;
}

// Quiet mode and hotkeys

export function setQuietMode(settings: Settings, quietMode: boolean): Settings {
  return settings.quietMode === quietMode ? settings : { ...settings, quietMode };
}

export function setHotkey(
  settings: Settings,
  name: HotkeyName,
  accelerator: string | null,
): Settings {
  return settings.hotkeys[name] === accelerator
    ? settings
    : { ...settings, hotkeys: { ...settings.hotkeys, [name]: accelerator } };
}

// Internals

function updateProfile(
  settings: Settings,
  profileId: string,
  change: (profile: Profile) => Profile,
): Settings {
  const profiles = updateById(settings.profiles, profileId, change);
  return profiles === settings.profiles ? settings : { ...settings, profiles };
}

/** Replaces the item with the given id; returns `items` itself when nothing changed. */
function updateById<T extends { id: string }>(items: T[], id: string, change: (item: T) => T): T[] {
  const index = items.findIndex((item) => item.id === id);
  const item = items[index];
  if (item === undefined) {
    return items;
  }
  const updated = change(item);
  return updated === item
    ? items
    : items.map((other, position) => (position === index ? updated : other));
}

function uniqueProfileName(settings: Settings, base: string): string {
  const taken = new Set(settings.profiles.map(({ name }) => name));
  for (let number = 1; ; number += 1) {
    const candidate = fitName(base, number === 1 ? '' : ` ${String(number)}`);
    if (!taken.has(candidate)) {
      return candidate;
    }
  }
}

/**
 * `base + suffix`, shortening `base` so that the result fits the name limit. Counts and
 * cuts whole characters: half an emoji would make the name invalid Unicode.
 */
function fitName(base: string, suffix: string): string {
  const room = PROFILE_NAME_MAX_LENGTH - characterCount(suffix);
  return Array.from(base).slice(0, room).join('').trimEnd() + suffix;
}

/** Length in Unicode characters, as the backend counts it ("😀" is one, not two). */
function characterCount(text: string): number {
  return Array.from(text).length;
}
