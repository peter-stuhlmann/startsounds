import { fireEvent, render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import HotkeyRecorder from '../../src/components/HotkeyRecorder.svelte';
import type { Platform } from '../../src/lib/types';

function setup(
  props: Partial<{ value: string | null; platform: Platform; error: string | null }> = {},
) {
  const onchange = vi.fn<(accelerator: string | null) => void>();
  const user = userEvent.setup();
  const { rerender } = render(HotkeyRecorder, {
    label: 'Sound stoppen',
    value: 'CommandOrControl+Alt+Shift+S',
    platform: 'windows',
    keyLabels: new Map(),
    error: null,
    onchange,
    ...props,
  });
  const record = screen.getByRole('button', {
    name: /^(Aufnehmen|Drück die Tasten …): Sound stoppen$/,
  });
  const status = () => screen.getByRole('status');
  return { onchange, user, record, status, rerender };
}

describe('HotkeyRecorder', () => {
  it('shows the current hotkey readable for everyone', () => {
    const { record } = setup();

    expect(screen.getByRole('group', { name: 'Sound stoppen' })).toBeInTheDocument();
    expect(screen.getByText('Strg+Alt+Umschalt+S')).toHaveAttribute('aria-hidden', 'true');
    expect(record).toHaveAccessibleDescription('Strg + Alt + Umschalt + S');
  });

  it('uses Mac symbols on macOS with words for screen readers', () => {
    const { record } = setup({ platform: 'macos' });

    expect(screen.getByText('⌘⌥⇧S')).toBeInTheDocument();
    expect(record).toHaveAccessibleDescription('Befehl + Wahl + Umschalt + S');
  });

  it('says when there is no hotkey and cannot remove nothing', () => {
    setup({ value: null });

    expect(screen.getByText('Kein Tastenkürzel')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Entfernen: Sound stoppen' })).toBeDisabled();
  });

  it('records a valid combination', async () => {
    const { onchange, user, record, status } = setup();

    await user.click(record);
    expect(record).toHaveAccessibleName('Drück die Tasten …: Sound stoppen');
    expect(status()).toHaveTextContent(
      'Drück jetzt die Tastenkombination, zum Beispiel Strg + Alt + S. Escape bricht ab.',
    );

    await user.keyboard('{Control>}{Alt>}{Shift>}k{/Shift}{/Alt}{/Control}');

    expect(onchange).toHaveBeenCalledWith('CommandOrControl+Alt+Shift+KeyK');
    expect(record).toHaveAccessibleName('Aufnehmen: Sound stoppen');
    expect(status()).toHaveTextContent('Neues Tastenkürzel: Strg + Alt + Umschalt + K.');
  });

  it('clears the success message when the backend rejects the hotkey', async () => {
    const { user, record, status, rerender } = setup();
    await user.click(record);
    await user.keyboard('{Alt>}k{/Alt}');
    expect(status()).toHaveTextContent('Neues Tastenkürzel: Alt + K.');

    await rerender({ error: 'Alt+K ist schon belegt.' });

    expect(status().textContent).toBe('');
    expect(screen.getByText('Alt+K ist schon belegt.')).toBeInTheDocument();
  });

  it('refuses Strg+Alt with a letter, which types characters like AltGr', async () => {
    const { onchange, user, record, status } = setup();

    await user.click(record);
    await user.keyboard('{Control>}{Alt>}q{/Alt}{/Control}');

    expect(onchange).not.toHaveBeenCalled();
    expect(status()).toHaveTextContent(
      'Strg + Alt mit dieser Taste tippt auf manchen Tastaturen ein Zeichen wie @ oder €. Nimm Umschalt dazu.',
    );
  });

  it('refuses ⌥ with a letter on macOS, which types characters', async () => {
    const { onchange, user, record, status } = setup({ platform: 'macos' });

    await user.click(record);
    await user.keyboard('{Alt>}e{/Alt}');

    expect(onchange).not.toHaveBeenCalled();
    expect(status()).toHaveTextContent(
      'Wahl (⌥) mit dieser Taste tippt ein Zeichen. Nimm Befehl (⌘) oder Control (⌃) dazu.',
    );
  });

  it('refuses AltGr', async () => {
    const { onchange, user, record, status } = setup();

    await user.click(record);
    await fireEvent.keyDown(record, {
      code: 'KeyQ',
      key: '@',
      ctrlKey: true,
      altKey: true,
      modifierAltGraph: true,
    });

    expect(onchange).not.toHaveBeenCalled();
    expect(status()).toHaveTextContent(
      'AltGr tippt Zeichen wie @ oder € und geht deshalb nicht. Nimm Strg oder Alt.',
    );
  });

  it('keeps listening while only modifiers are held', async () => {
    const { onchange, user, record } = setup();

    await user.click(record);
    await user.keyboard('{Control>}');

    expect(onchange).not.toHaveBeenCalled();
    expect(record).toHaveAccessibleName('Drück die Tasten …: Sound stoppen');
    await user.keyboard('{/Control}');
  });

  it('asks for a modifier when a plain key is pressed', async () => {
    const { onchange, user, record, status } = setup();

    await user.click(record);
    await user.keyboard('s');

    expect(onchange).not.toHaveBeenCalled();
    expect(status()).toHaveTextContent(
      'Nimm Strg oder Alt dazu. Nur F1 bis F24 gehen auch allein.',
    );
  });

  it('names the Mac modifiers in the hint', async () => {
    const { user, record, status } = setup({ platform: 'macos' });

    await user.click(record);
    await user.keyboard('s');

    expect(status()).toHaveTextContent('Nimm Befehl (⌘), Control (⌃) oder Wahl (⌥) dazu.');
  });

  it('rejects keys that cannot be used', async () => {
    const { onchange, user, record, status } = setup();

    await user.click(record);
    await user.keyboard('{Control>}{CapsLock}{/Control}');

    expect(onchange).not.toHaveBeenCalled();
    expect(status()).toHaveTextContent(
      'Diese Taste geht nicht. Nimm einen Buchstaben, eine Ziffer, F1 bis F24 oder eine Taste wie Leertaste oder Pfeil.',
    );

    await user.keyboard('{Control>}-{/Control}');
    expect(onchange).not.toHaveBeenCalled();
  });

  it('does not activate the button with Space or Enter while recording', async () => {
    const { onchange, user, record } = setup();

    await user.click(record);
    await user.keyboard(' ');
    await user.keyboard('{Enter}');

    expect(onchange).not.toHaveBeenCalled();
    expect(record).toHaveAccessibleName('Drück die Tasten …: Sound stoppen');
  });

  it('cancels with Escape', async () => {
    const { onchange, user, record, status } = setup();

    await user.click(record);
    await user.keyboard('{Escape}');

    expect(onchange).not.toHaveBeenCalled();
    expect(record).toHaveAccessibleName('Aufnehmen: Sound stoppen');
    expect(status()).toHaveTextContent('Aufnahme abgebrochen.');
  });

  it('cancels with a second click', async () => {
    const { user, record, status } = setup();

    await user.click(record);
    await user.click(record);

    expect(record).toHaveAccessibleName('Aufnehmen: Sound stoppen');
    expect(status()).toHaveTextContent('Aufnahme abgebrochen.');
  });

  it('never traps the keyboard: Tab moves on and ends the recording', async () => {
    const { onchange, user, record, status } = setup();

    await user.click(record);
    await user.tab();

    expect(record).not.toHaveFocus();
    expect(screen.getByRole('button', { name: 'Entfernen: Sound stoppen' })).toHaveFocus();
    expect(record).toHaveAccessibleName('Aufnehmen: Sound stoppen');
    expect(status().textContent).toBe('');
    expect(onchange).not.toHaveBeenCalled();
  });

  it('ignores keys and blur while not recording', async () => {
    const { onchange, user, record, status } = setup();

    record.focus();
    await user.keyboard('{Control>}k{/Control}');
    await user.tab();

    expect(onchange).not.toHaveBeenCalled();
    expect(status().textContent).toBe('');
  });

  it('removes the hotkey and keeps the focus in the field', async () => {
    const { onchange, user, record, status } = setup();

    await user.click(screen.getByRole('button', { name: 'Entfernen: Sound stoppen' }));

    expect(onchange).toHaveBeenCalledWith(null);
    expect(status()).toHaveTextContent('Tastenkürzel entfernt.');
    // "Entfernen" is disabled once there is no hotkey; the focus must not fall to the page.
    expect(record).toHaveFocus();
  });

  it('links an error message to the field', () => {
    const { record } = setup({ error: 'Strg+Alt+K ist schon belegt.' });

    expect(screen.getByText('Strg+Alt+K ist schon belegt.')).toBeInTheDocument();
    expect(record).toHaveAccessibleDescription(
      'Strg + Alt + Umschalt + S Strg+Alt+K ist schon belegt.',
    );
  });
});
