// jsdom cannot compute colours, so axe's contrast rule is off in the component tests.
// Instead, this test reads the palette and the documented colour pairs from tokens.css
// and checks them against WCAG 2.2 AA in both themes.
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';

// Vitest runs from the project root.
const tokens = readFileSync(resolve('src/styles/tokens.css'), 'utf8');

const MINIMUM = { text: 4.5, ui: 3 } as const;

type Palette = ReadonlyMap<string, string>;

interface Pair {
  kind: keyof typeof MINIMUM;
  foreground: string;
  background: string;
}

const darkStart = tokens.indexOf('@media (prefers-color-scheme: dark)');

function readPalette(css: string): Palette {
  return new Map(
    [...css.matchAll(/(--color-[\w-]+):\s*(#[0-9a-f]{6})\s*;/gi)].map(
      ([, name = '', value = '']) => [name, value.toLowerCase()],
    ),
  );
}

function readPairs(css: string): Pair[] {
  return [...css.matchAll(/@contrast (text|ui) (--[\w-]+) on (--[\w-]+)/g)].map(
    ([, kind = '', foreground = '', background = '']) => ({
      kind: kind === 'text' ? 'text' : 'ui',
      foreground,
      background,
    }),
  );
}

function luminance(hex: string): number {
  const [red = 0, green = 0, blue = 0] = [1, 3, 5].map((start) => {
    const channel = Number.parseInt(hex.slice(start, start + 2), 16) / 255;
    return channel <= 0.04045 ? channel / 12.92 : ((channel + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
}

function contrast(first: string, second: string): number {
  const [lighter, darker] = [luminance(first), luminance(second)].sort((a, b) => b - a);
  return ((lighter ?? 0) + 0.05) / ((darker ?? 0) + 0.05);
}

const themes = {
  light: readPalette(tokens.slice(0, darkStart)),
  dark: readPalette(tokens.slice(darkStart)),
};
const pairs = readPairs(tokens);

describe('contrast helper', () => {
  it('matches known WCAG values', () => {
    expect(contrast('#000000', '#ffffff')).toBeCloseTo(21, 5);
    expect(contrast('#777777', '#ffffff')).toBeCloseTo(4.48, 2);
    expect(contrast('#ffffff', '#ffffff')).toBe(1);
  });
});

describe('design tokens', () => {
  it('documents the colour pairs', () => {
    expect(darkStart).toBeGreaterThan(0);
    expect(pairs.length).toBeGreaterThanOrEqual(20);
  });

  it('defines the same colours in both themes', () => {
    expect([...themes.dark.keys()].sort()).toEqual([...themes.light.keys()].sort());
  });

  describe.each(Object.entries(themes))('%s theme', (_, palette) => {
    it.each(pairs)('$kind: $foreground on $background', ({ kind, foreground, background }) => {
      const fg = palette.get(foreground);
      const bg = palette.get(background);
      expect(fg, `${foreground} is not defined`).toBeDefined();
      expect(bg, `${background} is not defined`).toBeDefined();
      expect(contrast(fg ?? '', bg ?? '')).toBeGreaterThanOrEqual(MINIMUM[kind]);
    });
  });
});
