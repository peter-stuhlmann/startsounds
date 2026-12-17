import type { Program } from './types';

const LOCALE = 'de';

export function sortPrograms(programs: readonly Program[]): Program[] {
  return [...programs].sort((a, b) =>
    a.displayName.localeCompare(b.displayName, LOCALE, { sensitivity: 'base' }),
  );
}

/** Case-insensitive search in the display name and the program id. */
export function filterPrograms(programs: readonly Program[], query: string): Program[] {
  const needle = query.trim().toLocaleLowerCase(LOCALE);
  return programs.filter(
    ({ displayName, id }) =>
      displayName.toLocaleLowerCase(LOCALE).includes(needle) ||
      id.toLocaleLowerCase(LOCALE).includes(needle),
  );
}

/**
 * Next active option for a navigation key in a listbox with `count` options,
 * following the ARIA combobox pattern; `null` when the key is not handled.
 * Home and End only move between options once an option is active; before that
 * they move the text cursor.
 */
export function moveActiveIndex(key: string, current: number, count: number): number | null {
  if (count === 0) {
    return null;
  }
  const last = count - 1;
  switch (key) {
    case 'ArrowDown':
      return current >= last ? 0 : current + 1;
    case 'ArrowUp':
      return current <= 0 ? last : current - 1;
    case 'Home':
      return current < 0 ? null : 0;
    case 'End':
      return current < 0 ? null : last;
    default:
      return null;
  }
}
