// Hotkeys are stored as Tauri accelerator strings, e.g. "CommandOrControl+Alt+Shift+KeyS".
// This module turns key presses into accelerators and accelerators into readable text.
import type { Platform } from './types';

/** Keyboard layout labels by `KeyboardEvent.code`, e.g. "KeyY" -> "z" on a German keyboard. */
export type KeyLabels = ReadonlyMap<string, string>;

export type KeyPress = Pick<
  KeyboardEvent,
  'code' | 'ctrlKey' | 'metaKey' | 'altKey' | 'shiftKey' | 'getModifierState'
>;

export type KeyPressResult =
  | { kind: 'accelerator'; accelerator: string }
  /** Escape: stop recording. */
  | { kind: 'cancel' }
  /** Tab: leave it to the browser so keyboard users are never trapped. */
  | { kind: 'pass' }
  /** Only modifiers so far: keep listening. */
  | { kind: 'waiting' }
  | { kind: 'needs-modifier' }
  /**
   * The combination types a character on some keyboards (AltGr, Strg+Alt or ⌥ with a
   * letter or digit, e.g. "@" or "€"); as a global hotkey it would swallow that character.
   */
  | { kind: 'types-character' }
  /** AltGr itself: it types characters on Windows and Linux. */
  | { kind: 'alt-graph' }
  | { kind: 'unsupported' };

export interface KeyName {
  /** What sighted users see, e.g. "⌘" or "Strg". */
  visual: string;
  /** What screen readers announce, e.g. "Befehl". */
  spoken: string;
}

type Modifier = 'primary' | 'control' | 'alt' | 'shift' | 'super';

const MODIFIER_CODES: ReadonlySet<string> = new Set([
  'ShiftLeft',
  'ShiftRight',
  'ControlLeft',
  'ControlRight',
  'AltLeft',
  'AltRight',
  'MetaLeft',
  'MetaRight',
  'OSLeft',
  'OSRight',
]);

const FUNCTION_KEY = /^F(?:[1-9]|1\d|2[0-4])$/;
const CHARACTER_KEY = /^(?:Key[A-Z]|Digit\d)$/;
const CHARACTER_CODE = /^(?:Key|Digit)(.)$/;
const LETTER_KEY = /^Key[A-Z]$/;
/** Keys that type something together with AltGr or ⌥. */
const TYPING_KEY = /^(?:Key[A-Z]|Digit\d|Space)$/;

const MODIFIER_ALIASES: Readonly<Record<string, Modifier>> = {
  commandorcontrol: 'primary',
  cmdorctrl: 'primary',
  commandorctrl: 'primary',
  cmdorcontrol: 'primary',
  control: 'control',
  ctrl: 'control',
  alt: 'alt',
  option: 'alt',
  shift: 'shift',
  super: 'super',
  meta: 'super',
  command: 'super',
  cmd: 'super',
};

const same = (text: string): KeyName => ({ visual: text, spoken: text });

const MODIFIER_NAMES: Readonly<Record<Platform, Readonly<Record<Modifier, KeyName>>>> = {
  windows: {
    primary: same('Strg'),
    control: same('Strg'),
    alt: same('Alt'),
    shift: same('Umschalt'),
    super: { visual: 'Win', spoken: 'Windows-Taste' },
  },
  linux: {
    primary: same('Strg'),
    control: same('Strg'),
    alt: same('Alt'),
    shift: same('Umschalt'),
    super: same('Super'),
  },
  macos: {
    primary: { visual: '⌘', spoken: 'Befehl' },
    control: { visual: '⌃', spoken: 'Control' },
    alt: { visual: '⌥', spoken: 'Wahl' },
    shift: { visual: '⇧', spoken: 'Umschalt' },
    super: { visual: '⌘', spoken: 'Befehl' },
  },
};

interface NamedKey extends KeyName {
  /** Symbol used on macOS instead of `visual`. */
  mac?: string;
}

const NAMED_KEYS: ReadonlyMap<string, NamedKey> = new Map<string, NamedKey>([
  ['Space', same('Leertaste')],
  ['Enter', { ...same('Eingabe'), mac: '↩' }],
  ['Backspace', { ...same('Rücktaste'), mac: '⌫' }],
  ['Delete', { visual: 'Entf', spoken: 'Entfernen', mac: '⌦' }],
  ['Insert', { visual: 'Einfg', spoken: 'Einfügen' }],
  ['Home', { ...same('Pos1'), mac: '↖' }],
  ['End', { ...same('Ende'), mac: '↘' }],
  ['PageUp', { visual: 'Bild↑', spoken: 'Bild auf', mac: '⇞' }],
  ['PageDown', { visual: 'Bild↓', spoken: 'Bild ab', mac: '⇟' }],
  ['ArrowUp', { visual: '↑', spoken: 'Pfeil nach oben' }],
  ['ArrowDown', { visual: '↓', spoken: 'Pfeil nach unten' }],
  ['ArrowLeft', { visual: '←', spoken: 'Pfeil nach links' }],
  ['ArrowRight', { visual: '→', spoken: 'Pfeil nach rechts' }],
  ['NumpadAdd', { visual: 'Num +', spoken: 'Ziffernblock Plus' }],
  ['NumpadSubtract', { visual: 'Num -', spoken: 'Ziffernblock Minus' }],
  ['NumpadMultiply', { visual: 'Num *', spoken: 'Ziffernblock Mal' }],
  ['NumpadDivide', { visual: 'Num /', spoken: 'Ziffernblock Geteilt' }],
  ['NumpadDecimal', { visual: 'Num ,', spoken: 'Ziffernblock Komma' }],
  ['NumpadEnter', { visual: 'Num Eingabe', spoken: 'Ziffernblock Eingabe' }],
  ...Array.from({ length: 10 }, (_, digit): [string, NamedKey] => [
    `Numpad${String(digit)}`,
    { visual: `Num ${String(digit)}`, spoken: `Ziffernblock ${String(digit)}` },
  ]),
]);

/**
 * Interprets a key press while a hotkey is being recorded. At least one of Ctrl/Cmd/Alt
 * is required; F1–F24 may stand alone. Punctuation keys are not offered: their codes name
 * the US layout, so "ß" would be registered as "-".
 */
export function interpretKeyPress(
  press: KeyPress,
  platform: Platform,
  labels: KeyLabels,
): KeyPressResult {
  if (press.code === 'Escape') {
    return { kind: 'cancel' };
  }
  if (press.code === 'Tab') {
    return { kind: 'pass' };
  }
  if (MODIFIER_CODES.has(press.code)) {
    return { kind: 'waiting' };
  }
  if (!isSupportedKey(press.code)) {
    return { kind: 'unsupported' };
  }
  const isMac = platform === 'macos';
  if (!isMac && press.getModifierState('AltGraph')) {
    return { kind: 'alt-graph' };
  }
  const hasRequiredModifier = press.ctrlKey || press.altKey || (isMac && press.metaKey);
  if (!hasRequiredModifier && !FUNCTION_KEY.test(press.code)) {
    return { kind: 'needs-modifier' };
  }
  if (TYPING_KEY.test(press.code) && typesCharacter(press, isMac)) {
    return { kind: 'types-character' };
  }
  const modifiers: [boolean, string][] = [
    [isMac ? press.metaKey : press.ctrlKey, 'CommandOrControl'],
    [isMac && press.ctrlKey, 'Control'],
    [!isMac && press.metaKey, 'Super'],
    [press.altKey, 'Alt'],
    [press.shiftKey, 'Shift'],
  ];
  const parts = modifiers.filter(([pressed]) => pressed).map(([, name]) => name);
  return {
    kind: 'accelerator',
    accelerator: [...parts, keyToken(press.code, platform, labels)].join('+'),
  };
}

/** Readable text for an accelerator: "Strg+Alt+Umschalt+S" or "⌘⌥⇧S" on macOS. */
export function describeAccelerator(
  accelerator: string,
  platform: Platform,
  labels: KeyLabels,
): KeyName {
  const names = accelerator.split('+').map((token) => describeToken(token, platform, labels));
  return {
    visual: names.map(({ visual }) => visual).join(platform === 'macos' ? '' : '+'),
    spoken: names.map(({ spoken }) => spoken).join(' + '),
  };
}

/** Reads the keyboard layout where the browser supports it (Chromium/WebView2). */
export async function loadKeyLabels(): Promise<KeyLabels> {
  const { keyboard } = navigator as Navigator & {
    keyboard?: { getLayoutMap(): Promise<KeyLabels> };
  };
  try {
    return (await keyboard?.getLayoutMap()) ?? new Map();
  } catch {
    return new Map();
  }
}

/**
 * Windows treats Strg+Alt like AltGr ("@" is Strg+Alt+Q on a German keyboard); Shift on
 * top makes it safe. On macOS, ⌥ with a letter, digit or space types a character unless
 * ⌘ or ⌃ is held as well.
 */
function typesCharacter(press: KeyPress, isMac: boolean): boolean {
  return isMac
    ? press.altKey && !press.metaKey && !press.ctrlKey
    : press.ctrlKey && press.altKey && !press.shiftKey;
}

function isSupportedKey(code: string): boolean {
  return CHARACTER_KEY.test(code) || FUNCTION_KEY.test(code) || NAMED_KEYS.has(code);
}

/**
 * Windows and Linux register hotkeys by the character a key produces in the current
 * layout, macOS by the physical key. So on Windows and Linux letters are translated
 * through the layout: the key labelled "Z" on a German keyboard (code "KeyY") becomes "KeyZ".
 */
function keyToken(code: string, platform: Platform, labels: KeyLabels): string {
  if (platform === 'macos' || !LETTER_KEY.test(code)) {
    return code;
  }
  const letter = labels.get(code)?.toUpperCase();
  return letter !== undefined && /^[A-Z]$/.test(letter) ? `Key${letter}` : code;
}

function describeToken(token: string, platform: Platform, labels: KeyLabels): KeyName {
  const modifier = MODIFIER_ALIASES[token.toLowerCase()];
  return modifier === undefined
    ? describeKey(token, platform, labels)
    : MODIFIER_NAMES[platform][modifier];
}

function describeKey(code: string, platform: Platform, labels: KeyLabels): KeyName {
  // macOS stores physical keys, so show the label of the current layout where known.
  const label = platform === 'macos' ? labels.get(code) : undefined;
  if (label !== undefined && /^\S$/u.test(label)) {
    return same(capitalize(label));
  }
  const named = NAMED_KEYS.get(code);
  if (named !== undefined) {
    return platform === 'macos'
      ? { visual: named.mac ?? named.visual, spoken: named.spoken }
      : { visual: named.visual, spoken: named.spoken };
  }
  return same(capitalize(CHARACTER_CODE.exec(code)?.[1] ?? code));
}

/** Upper case for single characters ("s" -> "S"); "ß" and key names stay as they are. */
function capitalize(key: string): string {
  const upper = key.toUpperCase();
  return key.length === 1 && upper.length === 1 ? upper : key;
}
