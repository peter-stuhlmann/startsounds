// jsdom has no layout, so these rules cannot be seen in a rendered component. The test
// guards the CSS that keeps focused controls visible next to the sticky status bar.
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';

const read = (path: string) => readFileSync(resolve(path), 'utf8');

describe('sticky status bar (WCAG 2.4.11 Focus Not Obscured)', () => {
  const settingsWindow = read('src/components/SettingsWindow.svelte');

  it('keeps room for the bar when the focus scrolls into view', () => {
    expect(read('src/styles/tokens.css')).toMatch(/--status-bar-reserve:\s*\d+(\.\d+)?rem;/);
    expect(settingsWindow).toMatch(
      /:global\(html\)\s*\{\s*scroll-padding-block-end:\s*var\(--status-bar-reserve\);/,
    );
  });

  it('stops sticking in short windows, e.g. at 200 % zoom', () => {
    const shortWindow = /@media \(max-height: 30rem\) \{([\s\S]*?)\n {2}\}/.exec(
      settingsWindow,
    )?.[1];

    expect(shortWindow).toMatch(/scroll-padding-block-end:\s*0;/);
    expect(shortWindow).toMatch(/\.window__status\s*\{\s*position:\s*static;/);
  });
});

describe('decorative warning signs', () => {
  it('are not read out by screen readers', () => {
    const declarations = [
      read('src/styles/base.css'),
      read('src/components/StatusRegion.svelte'),
    ].join('\n');

    expect(declarations.match(/content: '⚠ ';/g)).toHaveLength(2);
    expect(declarations.match(/content: '⚠ ' \/ '';/g)).toHaveLength(2);
  });
});
