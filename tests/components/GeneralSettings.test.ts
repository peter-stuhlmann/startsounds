import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { tick } from 'svelte';
import { describe, expect, it, vi } from 'vitest';
import GeneralSettings from '../../src/components/GeneralSettings.svelte';
import * as api from '../../src/lib/api';
import type { InitialData } from '../../src/lib/app-state.svelte';
import { createApp } from '../helpers/app';
import { capabilities } from '../helpers/fixtures';

vi.mock(import('../../src/lib/api'), () => import('../helpers/mock-api'));

function setup(overrides: Partial<InitialData> = {}) {
  const app = createApp(overrides);
  render(GeneralSettings, { app });
  return { app, user: userEvent.setup() };
}

const autostart = () => screen.getByRole('checkbox', { name: 'Mit dem System starten' });

describe('GeneralSettings', () => {
  it('records both hotkeys', async () => {
    const { app, user } = setup();

    expect(screen.getByRole('heading', { level: 2, name: 'Allgemein' })).toBeInTheDocument();
    expect(screen.getByRole('group', { name: 'Sound stoppen' })).toBeInTheDocument();
    expect(screen.getByRole('group', { name: 'Ruhemodus umschalten' })).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Aufnehmen: Ruhemodus umschalten' }));
    await user.keyboard('{Alt>}q{/Alt}');
    expect(app.settings.hotkeys.toggleQuiet).toBe('Alt+KeyQ');

    await user.click(screen.getByRole('button', { name: 'Entfernen: Sound stoppen' }));
    expect(app.settings.hotkeys.stopSound).toBeNull();
  });

  it('shows hotkey errors at their field', async () => {
    const { app } = setup();

    app.hotkeyErrors = { stopSound: null, toggleQuiet: 'Schon belegt.' };
    await tick();

    expect(
      screen.getByRole('button', { name: 'Aufnehmen: Ruhemodus umschalten' }),
    ).toHaveAccessibleDescription('Strg + Alt + Umschalt + R Schon belegt.');
  });

  it('points to the command line where global hotkeys are not available', () => {
    setup({ capabilities: capabilities({ platform: 'linux', globalHotkeys: false }) });

    expect(screen.queryByRole('group', { name: 'Sound stoppen' })).not.toBeInTheDocument();
    expect(screen.getByText('soundstarter --stop')).toBeInTheDocument();
    expect(screen.getByText('soundstarter --toggle-quiet')).toBeInTheDocument();
  });

  describe('autostart', () => {
    it('shows and changes the autostart', async () => {
      const { user } = setup({ autostart: true });

      expect(autostart()).toBeChecked();
      expect(autostart()).not.toHaveAccessibleDescription();

      await user.click(autostart());

      expect(api.setAutostart).toHaveBeenCalledWith(false);
      expect(autostart()).not.toBeChecked();
    });

    it('explains a failed change at the checkbox', async () => {
      vi.mocked(api.setAutostart).mockRejectedValueOnce({
        code: 'autostart_failed',
        message: 'Keine Berechtigung.',
      });
      const { user } = setup({ autostart: false });

      await user.click(autostart());

      expect(autostart()).not.toBeChecked();
      expect(autostart()).toHaveAccessibleDescription('Keine Berechtigung.');
      expect(screen.getByText('Keine Berechtigung.')).toHaveClass('field-error');
    });

    it('is disabled with a hint when its state is unknown', () => {
      setup({ autostart: null });

      expect(autostart()).toBeDisabled();
      expect(autostart()).toHaveAccessibleDescription(
        'Der Autostart lässt sich gerade nicht abfragen.',
      );
      expect(screen.getByText('Der Autostart lässt sich gerade nicht abfragen.')).toHaveClass(
        'hint',
      );
    });
  });
});
