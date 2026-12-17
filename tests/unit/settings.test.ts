import { beforeEach, describe, expect, it, vi } from 'vitest';
import {
  activeProfileOf,
  addProfile,
  addRule,
  createDefaultSound,
  createRule,
  duplicateProfile,
  findSlot,
  hasProgram,
  parseMaxSeconds,
  profileNameError,
  programKey,
  removeProfile,
  removeRule,
  renameProfile,
  setActiveProfile,
  setHotkey,
  setMuteWhilePlaying,
  setQuietMode,
  setSound,
  slotKey,
  soundOf,
  updateRule,
} from '../../src/lib/settings';
import type { Settings } from '../../src/lib/types';
import { profile, rule, settings, sound, TEAMS, WORD } from '../helpers/fixtures';

let nextId = 0;

beforeEach(() => {
  nextId = 0;
  vi.spyOn(crypto, 'randomUUID').mockImplementation(() => {
    nextId += 1;
    return `00000000-0000-4000-8000-${String(nextId).padStart(12, '0')}`;
  });
});

const uuid = (n: number) => `00000000-0000-4000-8000-${String(n).padStart(12, '0')}`;

function profileNamed(name: string, id = name): Settings['profiles'][number] {
  return { id, name, rules: [] };
}

describe('defaults', () => {
  it('uses the fanfare at 80 % for at most 15 seconds', () => {
    expect(createDefaultSound()).toEqual({
      source: { kind: 'builtin', id: 'fanfare' },
      volumePercent: 80,
      maxSeconds: 15,
    });
  });

  it('returns a fresh object every time', () => {
    expect(createDefaultSound()).not.toBe(createDefaultSound());
  });

  it('creates a rule with the default start sound and no exit sound', () => {
    expect(createRule(WORD)).toEqual({
      id: uuid(1),
      program: WORD,
      onStart: createDefaultSound(),
      onExit: null,
      muteWhilePlaying: false,
    });
  });
});

describe('activeProfileOf', () => {
  it('finds the active profile', () => {
    expect(activeProfileOf(settings({ activeProfileId: 'evening' })).name).toBe('Feierabend');
  });

  it('falls back to the first profile for an unknown id', () => {
    expect(activeProfileOf(settings({ activeProfileId: 'gone' })).name).toBe('Büro');
  });

  it('fails loudly without any profile', () => {
    expect(() => activeProfileOf(settings({ profiles: [] }))).toThrow('no profile');
  });
});

describe('profileNameError', () => {
  it('accepts a normal name', () => {
    expect(profileNameError('Büro')).toBeNull();
  });

  it('accepts exactly 40 characters', () => {
    expect(profileNameError('x'.repeat(40))).toBeNull();
  });

  it.each(['', '   '])('rejects the empty name %j', (name) => {
    expect(profileNameError(name)).toBe('Bitte gib dem Profil einen Namen.');
  });

  it('rejects more than 40 characters', () => {
    expect(profileNameError('x'.repeat(41))).toBe('Der Name darf höchstens 40 Zeichen lang sein.');
  });

  it('counts an emoji as one character, as the backend does', () => {
    expect(profileNameError('😀'.repeat(40))).toBeNull();
    expect(profileNameError('😀'.repeat(41))).not.toBeNull();
  });
});

describe('addProfile', () => {
  it('appends an empty profile and makes it active', () => {
    const before = settings();
    const after = addProfile(before, 'Neues Profil');

    expect(after.profiles).toHaveLength(3);
    expect(after.profiles[2]).toEqual({ id: uuid(1), name: 'Neues Profil', rules: [] });
    expect(after.activeProfileId).toBe(uuid(1));
    expect(before.profiles).toHaveLength(2);
  });

  it('numbers the name when it is taken', () => {
    const taken = settings({
      profiles: [profileNamed('Neues Profil'), profileNamed('Neues Profil 2')],
    });

    expect(addProfile(taken, 'Neues Profil').profiles[2]?.name).toBe('Neues Profil 3');
  });

  it('shortens long names so the number still fits', () => {
    const long = 'x'.repeat(40);
    const after = addProfile(settings({ profiles: [profileNamed(long)] }), long);

    expect(after.profiles[1]?.name).toBe(`${'x'.repeat(38)} 2`);
  });
});

describe('duplicateProfile', () => {
  it('inserts a copy with new ids right after the original and makes it active', () => {
    const before = settings();
    const after = duplicateProfile(before, 'office');

    expect(after.profiles.map(({ name }) => name)).toEqual(['Büro', 'Büro (Kopie)', 'Feierabend']);
    const copy = after.profiles[1];
    expect(copy?.id).toBe(uuid(1));
    expect(copy?.rules).toEqual([{ ...rule(), id: uuid(2) }]);
    expect(after.activeProfileId).toBe(uuid(1));
  });

  it('numbers a second copy', () => {
    const once = duplicateProfile(settings(), 'office');
    const twice = duplicateProfile(once, 'office');

    expect(twice.profiles.map(({ name }) => name)).toEqual([
      'Büro',
      'Büro (Kopie) 2',
      'Büro (Kopie)',
      'Feierabend',
    ]);
  });

  it('shortens long names to fit the copy suffix', () => {
    const long = `${'y'.repeat(35)} abcd`;
    const after = duplicateProfile(settings({ profiles: [profileNamed(long, 'p')] }), 'p');

    expect(after.profiles[1]?.name).toBe(`${'y'.repeat(32)} (Kopie)`);
    expect(after.profiles[1]?.name.length).toBeLessThanOrEqual(40);
  });

  it('never cuts an emoji in half when shortening', () => {
    const long = `${'y'.repeat(31)}😀😀😀😀`;
    const name = duplicateProfile(settings({ profiles: [profileNamed(long, 'p')] }), 'p')
      .profiles[1]?.name;

    expect(name).toBe(`${'y'.repeat(31)}😀 (Kopie)`);
    expect(name).not.toMatch(/\p{Cs}/u); // no lone surrogate
    expect(Array.from(name ?? '')).toHaveLength(40);
  });

  it('ignores an unknown profile', () => {
    const before = settings();
    expect(duplicateProfile(before, 'gone')).toBe(before);
  });
});

describe('renameProfile', () => {
  it('renames the profile', () => {
    const after = renameProfile(settings(), 'evening', 'Abends');
    expect(after.profiles[1]?.name).toBe('Abends');
  });

  it('returns the same settings when the name does not change', () => {
    const before = settings();
    expect(renameProfile(before, 'office', 'Büro')).toBe(before);
  });

  it('returns the same settings for an unknown profile', () => {
    const before = settings();
    expect(renameProfile(before, 'gone', 'Neu')).toBe(before);
  });
});

describe('removeProfile', () => {
  it('removes an inactive profile and keeps the active one', () => {
    const after = removeProfile(settings(), 'evening');

    expect(after.profiles.map(({ id }) => id)).toEqual(['office']);
    expect(after.activeProfileId).toBe('office');
  });

  it('activates the previous profile when the active one is removed', () => {
    const after = removeProfile(settings({ activeProfileId: 'evening' }), 'evening');
    expect(after.activeProfileId).toBe('office');
  });

  it('activates the next profile when the first one is removed', () => {
    const after = removeProfile(settings(), 'office');
    expect(after.activeProfileId).toBe('evening');
  });

  it('never removes the last profile', () => {
    const before = settings({ profiles: [profile()] });
    expect(removeProfile(before, 'office')).toBe(before);
  });

  it('ignores an unknown profile', () => {
    const before = settings();
    expect(removeProfile(before, 'gone')).toBe(before);
  });
});

describe('setActiveProfile', () => {
  it('switches the active profile', () => {
    expect(setActiveProfile(settings(), 'evening').activeProfileId).toBe('evening');
  });

  it('returns the same settings for the active or an unknown profile', () => {
    const before = settings();
    expect(setActiveProfile(before, 'office')).toBe(before);
    expect(setActiveProfile(before, 'gone')).toBe(before);
  });
});

describe('programs', () => {
  it('compares program ids case-insensitively', () => {
    expect(programKey('MS-Teams.EXE')).toBe('ms-teams.exe');
    expect(hasProgram(profile(), 'MS-TEAMS.exe')).toBe(true);
    expect(hasProgram(profile(), WORD.id)).toBe(false);
  });
});

describe('addRule', () => {
  it('appends the rule to the profile', () => {
    const wordRule = rule({ id: 'rule-word', program: WORD });
    const after = addRule(settings(), 'office', wordRule);

    expect(after.profiles[0]?.rules).toEqual([rule(), wordRule]);
  });

  it('adds a program at most once per profile', () => {
    const before = settings();
    const duplicate = rule({ id: 'other', program: { ...TEAMS, id: 'MS-TEAMS.EXE' } });

    expect(addRule(before, 'office', duplicate)).toBe(before);
  });

  it('allows the same program in another profile', () => {
    const after = addRule(settings(), 'evening', rule({ id: 'evening-teams' }));
    expect(after.profiles[1]?.rules).toHaveLength(1);
  });
});

describe('updateRule', () => {
  it('replaces the rule', () => {
    const after = updateRule(settings(), 'office', 'rule-teams', (current) => ({
      ...current,
      muteWhilePlaying: true,
    }));
    expect(after.profiles[0]?.rules[0]?.muteWhilePlaying).toBe(true);
  });

  it('returns the same settings when the change returns the same rule', () => {
    const before = settings();
    expect(updateRule(before, 'office', 'rule-teams', (current) => current)).toBe(before);
  });

  it('returns the same settings for an unknown rule', () => {
    const before = settings();
    expect(updateRule(before, 'office', 'gone', () => rule())).toBe(before);
  });
});

describe('removeRule', () => {
  it('removes the rule', () => {
    expect(removeRule(settings(), 'office', 'rule-teams').profiles[0]?.rules).toEqual([]);
  });

  it('returns the same settings for an unknown rule', () => {
    const before = settings();
    expect(removeRule(before, 'office', 'gone')).toBe(before);
  });
});

describe('sounds', () => {
  it('reads the sound of a slot', () => {
    const exit = sound({ volumePercent: 10 });
    const withExit = rule({ onExit: exit });

    expect(soundOf(withExit, 'start')).toEqual(sound());
    expect(soundOf(withExit, 'exit')).toBe(exit);
  });

  it('sets the start sound and keeps muting', () => {
    const muted = settings({ profiles: [profile({ rules: [rule({ muteWhilePlaying: true })] })] });
    const next = sound({ volumePercent: 5 });
    const changed = setSound(muted, 'office', 'rule-teams', 'start', next).profiles[0]?.rules[0];

    expect(changed?.onStart).toBe(next);
    expect(changed?.muteWhilePlaying).toBe(true);
  });

  it('stops muting when the start sound is switched off', () => {
    const muted = settings({ profiles: [profile({ rules: [rule({ muteWhilePlaying: true })] })] });
    const changed = setSound(muted, 'office', 'rule-teams', 'start', null).profiles[0]?.rules[0];

    expect(changed?.onStart).toBeNull();
    expect(changed?.muteWhilePlaying).toBe(false);
  });

  it('sets the exit sound', () => {
    const next = sound();
    const changed = setSound(settings(), 'office', 'rule-teams', 'exit', next).profiles[0]
      ?.rules[0];
    expect(changed?.onExit).toBe(next);
  });
});

describe('setMuteWhilePlaying', () => {
  it('switches muting on and off', () => {
    const on = setMuteWhilePlaying(settings(), 'office', 'rule-teams', true);
    expect(on.profiles[0]?.rules[0]?.muteWhilePlaying).toBe(true);

    const off = setMuteWhilePlaying(on, 'office', 'rule-teams', false);
    expect(off.profiles[0]?.rules[0]?.muteWhilePlaying).toBe(false);
  });

  it('cannot mute without a start sound', () => {
    const silent = settings({ profiles: [profile({ rules: [rule({ onStart: null })] })] });
    expect(setMuteWhilePlaying(silent, 'office', 'rule-teams', true)).toBe(silent);
  });
});

describe('parseMaxSeconds', () => {
  it.each([
    ['0', 0],
    ['15', 15],
    [' 600 ', 600],
    ['007', 7],
  ])('reads %j as %i', (text, expected) => {
    expect(parseMaxSeconds(text)).toBe(expected);
  });

  it.each(['', ' ', '601', '1000', '-1', '1.5', '1e2', 'abc'])('rejects %j', (text) => {
    expect(parseMaxSeconds(text)).toBeNull();
  });
});

describe('slots', () => {
  it('builds distinct keys per rule and slot', () => {
    expect(slotKey('rule-1', 'start')).not.toBe(slotKey('rule-1', 'exit'));
    expect(slotKey('rule-1', 'start')).not.toBe(slotKey('rule-2', 'start'));
  });

  it('finds the rule and slot for a key', () => {
    const office = profile({ rules: [rule(), rule({ id: 'rule-word', program: WORD })] });

    expect(findSlot(office, slotKey('rule-word', 'exit'))).toEqual({
      rule: office.rules[1],
      slot: 'exit',
    });
  });

  it('finds nothing for unknown or missing keys', () => {
    expect(findSlot(profile(), slotKey('gone', 'start'))).toBeUndefined();
    expect(findSlot(profile(), null)).toBeUndefined();
  });
});

describe('quiet mode and hotkeys', () => {
  it('switches the quiet mode', () => {
    expect(setQuietMode(settings(), true).quietMode).toBe(true);
  });

  it('returns the same settings when the quiet mode does not change', () => {
    const before = settings();
    expect(setQuietMode(before, false)).toBe(before);
  });

  it('sets and clears hotkeys', () => {
    const changed = setHotkey(settings(), 'stopSound', 'F9');
    expect(changed.hotkeys).toEqual({
      stopSound: 'F9',
      toggleQuiet: 'CommandOrControl+Alt+Shift+R',
    });

    expect(setHotkey(changed, 'toggleQuiet', null).hotkeys.toggleQuiet).toBeNull();
  });

  it('returns the same settings when the hotkey does not change', () => {
    const before = settings();
    expect(setHotkey(before, 'stopSound', 'CommandOrControl+Alt+Shift+S')).toBe(before);
  });
});
