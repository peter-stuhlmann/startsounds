// UI texts that more than one module needs.
import type { SoundSlot } from './settings';

export interface SlotText {
  /** Heading of the sound editor, e.g. "Beim Start". */
  readonly legend: string;
  /** For sentences, e.g. "Sound beim Start von Teams". */
  readonly phrase: string;
}

export const SLOT_TEXT: Readonly<Record<SoundSlot, SlotText>> = {
  start: { legend: 'Beim Start', phrase: 'beim Start' },
  exit: { legend: 'Beim Schließen', phrase: 'beim Schließen' },
};
