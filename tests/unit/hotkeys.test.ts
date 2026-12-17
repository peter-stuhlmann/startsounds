import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  describeAccelerator,
  interpretKeyPress,
  loadKeyLabels,
  type KeyPress,
} from '../../src/lib/hotkeys';

const noLabels = new Map<string, string>();
/** A German QWERTZ keyboard: the key at the US "Y" position is labelled "Z". */
const qwertz = new Map([
  ['KeyY', 'z'],
  ['KeyZ', 'y'],
  ['KeyQ', 'q'],
  ['KeyP', 'ü'],
  ['Minus', 'ß'],
  ['Space', ' '],
]);

type Modifiers = Partial<Pick<KeyPress, 'ctrlKey' | 'metaKey' | 'altKey' | 'shiftKey'>> & {
  /** AltGr is held (Windows also reports Ctrl and Alt then). */
  altGraph?: boolean;
};

function press(code: string, { altGraph = false, ...modifiers }: Modifiers = {}): KeyPress {
  return {
    code,
    ctrlKey: false,
    metaKey: false,
    altKey: false,
    shiftKey: false,
    ...modifiers,
    getModifierState: (key) => key === 'AltGraph' && altGraph,
  };
}

describe('interpretKeyPress', () => {
  it('cancels on Escape', () => {
    expect(interpretKeyPress(press('Escape'), 'windows', noLabels)).toEqual({ kind: 'cancel' });
    expect(interpretKeyPress(press('Escape', { ctrlKey: true }), 'windows', noLabels)).toEqual({
      kind: 'cancel',
    });
  });

  it('lets Tab through so the focus can move on', () => {
    expect(interpretKeyPress(press('Tab', { shiftKey: true }), 'linux', noLabels)).toEqual({
      kind: 'pass',
    });
  });

  it.each(['ShiftLeft', 'ControlRight', 'AltLeft', 'MetaRight', 'OSLeft'])(
    'keeps waiting after the modifier %s alone',
    (code) => {
      expect(interpretKeyPress(press(code, { ctrlKey: true }), 'windows', noLabels)).toEqual({
        kind: 'waiting',
      });
    },
  );

  it.each(['CapsLock', 'ContextMenu', 'F25', 'IntlBackslash'])('rejects the key %s', (code) => {
    expect(interpretKeyPress(press(code, { ctrlKey: true }), 'windows', noLabels)).toEqual({
      kind: 'unsupported',
    });
  });

  // Their codes name the US layout: on a German keyboard "ß" would be registered as "-".
  it.each([
    'Minus',
    'Equal',
    'BracketLeft',
    'BracketRight',
    'Backslash',
    'Semicolon',
    'Quote',
    'Backquote',
    'Comma',
    'Period',
    'Slash',
  ])('rejects the punctuation key %s', (code) => {
    expect(interpretKeyPress(press(code, { ctrlKey: true }), 'windows', noLabels)).toEqual({
      kind: 'unsupported',
    });
  });

  it.each([
    ['plain letter', press('KeyS')],
    ['Shift only', press('KeyS', { shiftKey: true })],
    ['Windows key only', press('KeyS', { metaKey: true })],
  ])('needs Ctrl or Alt on Windows: %s', (_, keyPress) => {
    expect(interpretKeyPress(keyPress, 'windows', noLabels)).toEqual({ kind: 'needs-modifier' });
  });

  it('builds the full accelerator on Windows', () => {
    const result = interpretKeyPress(
      press('KeyS', { ctrlKey: true, altKey: true, shiftKey: true, metaKey: true }),
      'windows',
      noLabels,
    );
    expect(result).toEqual({
      kind: 'accelerator',
      accelerator: 'CommandOrControl+Super+Alt+Shift+KeyS',
    });
  });

  it.each([
    [press('Digit1', { altKey: true }), 'Alt+Digit1'],
    [press('Space', { ctrlKey: true }), 'CommandOrControl+Space'],
    [press('ArrowUp', { ctrlKey: true, shiftKey: true }), 'CommandOrControl+Shift+ArrowUp'],
    [press('Numpad5', { altKey: true }), 'Alt+Numpad5'],
    [press('F5'), 'F5'],
    [press('F24', { shiftKey: true }), 'Shift+F24'],
  ])('accepts %o as %s', (keyPress, accelerator) => {
    expect(interpretKeyPress(keyPress, 'linux', noLabels)).toEqual({
      kind: 'accelerator',
      accelerator,
    });
  });

  describe('combinations that type characters', () => {
    it.each(['windows', 'linux'] as const)('rejects AltGr on %s', (platform) => {
      const altGr = press('KeyQ', { ctrlKey: true, altKey: true, altGraph: true });
      expect(interpretKeyPress(altGr, platform, qwertz)).toEqual({ kind: 'alt-graph' });
      expect(interpretKeyPress(press('F5', { altGraph: true }), platform, qwertz)).toEqual({
        kind: 'alt-graph',
      });
    });

    it('ignores an AltGraph state on macOS, where ⌥ is checked instead', () => {
      const keyPress = press('KeyS', { metaKey: true, altKey: true, altGraph: true });
      expect(interpretKeyPress(keyPress, 'macos', noLabels)).toEqual({
        kind: 'accelerator',
        accelerator: 'CommandOrControl+Alt+KeyS',
      });
    });

    it.each([
      ['KeyQ', 'windows'],
      ['KeyE', 'windows'],
      ['Digit7', 'windows'],
      ['Digit0', 'linux'],
      ['Space', 'linux'],
    ] as const)('needs Shift with Ctrl+Alt+%s on %s, like AltGr', (code, platform) => {
      const keyPress = press(code, { ctrlKey: true, altKey: true });
      expect(interpretKeyPress(keyPress, platform, qwertz)).toEqual({ kind: 'types-character' });
    });

    it('accepts Ctrl+Alt with Shift or with keys that type nothing', () => {
      const accelerator = (keyPress: KeyPress) => interpretKeyPress(keyPress, 'windows', qwertz);
      expect(accelerator(press('KeyQ', { ctrlKey: true, altKey: true, shiftKey: true }))).toEqual({
        kind: 'accelerator',
        accelerator: 'CommandOrControl+Alt+Shift+KeyQ',
      });
      expect(accelerator(press('F5', { ctrlKey: true, altKey: true }))).toEqual({
        kind: 'accelerator',
        accelerator: 'CommandOrControl+Alt+F5',
      });
      expect(accelerator(press('ArrowUp', { ctrlKey: true, altKey: true }))).toEqual({
        kind: 'accelerator',
        accelerator: 'CommandOrControl+Alt+ArrowUp',
      });
    });

    it.each([
      ['KeyE', {}],
      ['KeyL', { shiftKey: true }],
      ['Digit8', {}],
      ['Space', {}],
    ] as const)('needs ⌘ or ⌃ with ⌥+%s on macOS', (code, modifiers) => {
      const keyPress = press(code, { altKey: true, ...modifiers });
      expect(interpretKeyPress(keyPress, 'macos', noLabels)).toEqual({ kind: 'types-character' });
    });

    it('accepts ⌥ on macOS together with ⌘ or ⌃, or with keys that type nothing', () => {
      const accelerator = (keyPress: KeyPress) => interpretKeyPress(keyPress, 'macos', noLabels);
      expect(accelerator(press('KeyE', { altKey: true, metaKey: true }))).toEqual({
        kind: 'accelerator',
        accelerator: 'CommandOrControl+Alt+KeyE',
      });
      expect(accelerator(press('KeyE', { altKey: true, ctrlKey: true }))).toEqual({
        kind: 'accelerator',
        accelerator: 'Control+Alt+KeyE',
      });
      expect(accelerator(press('F5', { altKey: true }))).toEqual({
        kind: 'accelerator',
        accelerator: 'Alt+F5',
      });
    });
  });

  it('uses Cmd as CommandOrControl and Ctrl as Control on macOS', () => {
    expect(interpretKeyPress(press('KeyS', { metaKey: true }), 'macos', noLabels)).toEqual({
      kind: 'accelerator',
      accelerator: 'CommandOrControl+KeyS',
    });
    expect(
      interpretKeyPress(press('KeyS', { ctrlKey: true, altKey: true }), 'macos', noLabels),
    ).toEqual({ kind: 'accelerator', accelerator: 'Control+Alt+KeyS' });
  });

  it('translates letters through the keyboard layout on Windows and Linux', () => {
    const labelledZ = press('KeyY', { ctrlKey: true });

    expect(interpretKeyPress(labelledZ, 'windows', qwertz)).toEqual({
      kind: 'accelerator',
      accelerator: 'CommandOrControl+KeyZ',
    });
    expect(interpretKeyPress(labelledZ, 'linux', qwertz)).toEqual({
      kind: 'accelerator',
      accelerator: 'CommandOrControl+KeyZ',
    });
  });

  it('keeps the physical key on macOS', () => {
    expect(interpretKeyPress(press('KeyY', { metaKey: true }), 'macos', qwertz)).toEqual({
      kind: 'accelerator',
      accelerator: 'CommandOrControl+KeyY',
    });
  });

  it('keeps the code when the layout has no plain letter for it', () => {
    expect(interpretKeyPress(press('KeyP', { altKey: true }), 'windows', qwertz)).toEqual({
      kind: 'accelerator',
      accelerator: 'Alt+KeyP',
    });
    expect(interpretKeyPress(press('KeyA', { altKey: true }), 'windows', qwertz)).toEqual({
      kind: 'accelerator',
      accelerator: 'Alt+KeyA',
    });
  });
});

describe('describeAccelerator', () => {
  it('reads the default hotkey on Windows and Linux', () => {
    expect(describeAccelerator('CommandOrControl+Alt+Shift+S', 'windows', noLabels)).toEqual({
      visual: 'Strg+Alt+Umschalt+S',
      spoken: 'Strg + Alt + Umschalt + S',
    });
    expect(describeAccelerator('CommandOrControl+Alt+Shift+KeyS', 'linux', noLabels).visual).toBe(
      'Strg+Alt+Umschalt+S',
    );
  });

  it('uses symbols on macOS and words for screen readers', () => {
    expect(describeAccelerator('CommandOrControl+Alt+Shift+S', 'macos', noLabels)).toEqual({
      visual: '⌘⌥⇧S',
      spoken: 'Befehl + Wahl + Umschalt + S',
    });
    expect(describeAccelerator('Control+Super+KeyK', 'macos', noLabels)).toEqual({
      visual: '⌃⌘K',
      spoken: 'Control + Befehl + K',
    });
  });

  it.each([
    ['windows', 'Win', 'Windows-Taste'],
    ['linux', 'Super', 'Super'],
  ] as const)('names the system key on %s', (platform, visual, spoken) => {
    expect(describeAccelerator('Super+Alt+KeyM', platform, noLabels)).toEqual({
      visual: `${visual}+Alt+M`,
      spoken: `${spoken} + Alt + M`,
    });
  });

  it.each(['CmdOrCtrl', 'CommandOrCtrl', 'CmdOrControl', 'commandorcontrol', 'Control', 'Ctrl'])(
    'understands the alias %s',
    (alias) => {
      expect(describeAccelerator(`${alias}+KeyA`, 'windows', noLabels).visual).toBe('Strg+A');
    },
  );

  it.each(['Option', 'Meta', 'Command', 'Cmd'])('understands the alias %s on macOS', (alias) => {
    expect(describeAccelerator(`${alias}+KeyA`, 'macos', noLabels).visual).toMatch(/^[⌥⌘]A$/);
  });

  it.each([
    ['Digit7', '7', '7'],
    ['Numpad3', 'Num 3', 'Ziffernblock 3'],
    ['F12', 'F12', 'F12'],
    ['Space', 'Leertaste', 'Leertaste'],
    ['ArrowLeft', '←', 'Pfeil nach links'],
    ['Delete', 'Entf', 'Entfernen'],
    ['NumpadAdd', 'Num +', 'Ziffernblock Plus'],
    ['q', 'Q', 'Q'],
    ['MediaPlayPause', 'MediaPlayPause', 'MediaPlayPause'],
  ])('names the key %s', (code, visual, spoken) => {
    expect(describeAccelerator(`Alt+${code}`, 'windows', noLabels)).toEqual({
      visual: `Alt+${visual}`,
      spoken: `Alt + ${spoken}`,
    });
  });

  it('uses Mac symbols for special keys where they exist', () => {
    expect(describeAccelerator('Alt+Enter', 'macos', noLabels)).toEqual({
      visual: '⌥↩',
      spoken: 'Wahl + Eingabe',
    });
    expect(describeAccelerator('Alt+ArrowUp', 'macos', noLabels)).toEqual({
      visual: '⌥↑',
      spoken: 'Wahl + Pfeil nach oben',
    });
  });

  it('shows the layout label of physical keys on macOS', () => {
    expect(describeAccelerator('CommandOrControl+KeyY', 'macos', qwertz).visual).toBe('⌘Z');
    expect(describeAccelerator('CommandOrControl+Minus', 'macos', qwertz).visual).toBe('⌘ß');
    expect(describeAccelerator('CommandOrControl+Space', 'macos', qwertz).visual).toBe(
      '⌘Leertaste',
    );
  });

  it('ignores layout labels on Windows, where letters are already translated', () => {
    expect(describeAccelerator('CommandOrControl+KeyZ', 'windows', qwertz).visual).toBe('Strg+Z');
  });
});

describe('loadKeyLabels', () => {
  afterEach(() => {
    Reflect.deleteProperty(navigator, 'keyboard');
  });

  function stubKeyboard(getLayoutMap: () => Promise<ReadonlyMap<string, string>>): void {
    Object.defineProperty(navigator, 'keyboard', { value: { getLayoutMap }, configurable: true });
  }

  it('reads the layout map when the browser offers it', async () => {
    stubKeyboard(() => Promise.resolve(qwertz));
    await expect(loadKeyLabels()).resolves.toBe(qwertz);
  });

  it('returns an empty map without keyboard support', async () => {
    await expect(loadKeyLabels()).resolves.toEqual(new Map());
  });

  it('returns an empty map when the browser refuses', async () => {
    stubKeyboard(vi.fn(() => Promise.reject(new Error('not allowed'))));
    await expect(loadKeyLabels()).resolves.toEqual(new Map());
  });
});
