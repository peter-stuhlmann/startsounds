import { describe, expect, it } from 'vitest';
import { filterPrograms, moveActiveIndex, sortPrograms } from '../../src/lib/programs';
import type { Program } from '../../src/lib/types';

const programs: Program[] = [
  { id: 'winword.exe', displayName: 'Microsoft Word' },
  { id: 'ms-teams.exe', displayName: 'Microsoft Teams' },
  { id: 'photoshop.exe', displayName: 'Adobe Photoshop' },
  { id: 'Ünzip', displayName: 'ünzip' },
];

describe('sortPrograms', () => {
  it('sorts by display name, ignoring case and accents, without changing the input', () => {
    const sorted = sortPrograms(programs);
    expect(sorted.map(({ displayName }) => displayName)).toEqual([
      'Adobe Photoshop',
      'Microsoft Teams',
      'Microsoft Word',
      'ünzip',
    ]);
    expect(programs[0]?.displayName).toBe('Microsoft Word');
  });
});

describe('filterPrograms', () => {
  it('returns everything for an empty or blank query', () => {
    expect(filterPrograms(programs, '')).toHaveLength(4);
    expect(filterPrograms(programs, '   ')).toHaveLength(4);
  });

  it('matches the display name case-insensitively', () => {
    expect(filterPrograms(programs, 'TEAMS')).toEqual([programs[1]]);
  });

  it('matches the program id', () => {
    expect(filterPrograms(programs, 'winword')).toEqual([programs[0]]);
  });

  it('handles German umlauts', () => {
    expect(filterPrograms(programs, 'ÜNZ')).toEqual([programs[3]]);
  });

  it('returns nothing when nothing matches', () => {
    expect(filterPrograms(programs, 'excel')).toEqual([]);
  });
});

describe('moveActiveIndex', () => {
  it('handles nothing when the list is empty', () => {
    expect(moveActiveIndex('ArrowDown', -1, 0)).toBeNull();
  });

  it.each([
    ['ArrowDown', -1, 0],
    ['ArrowDown', 0, 1],
    ['ArrowDown', 2, 0],
    ['ArrowUp', -1, 2],
    ['ArrowUp', 0, 2],
    ['ArrowUp', 2, 1],
    ['Home', 2, 0],
    ['End', 0, 2],
  ])('%s from %i goes to %i in a list of three', (key, current, expected) => {
    expect(moveActiveIndex(key, current, 3)).toBe(expected);
  });

  it('leaves Home and End to the text field while no option is active', () => {
    expect(moveActiveIndex('Home', -1, 3)).toBeNull();
    expect(moveActiveIndex('End', -1, 3)).toBeNull();
  });

  it('ignores other keys', () => {
    expect(moveActiveIndex('a', 0, 3)).toBeNull();
  });
});
