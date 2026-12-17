import { render, screen, waitFor } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import ProfileBar from '../../src/components/ProfileBar.svelte';
import * as api from '../../src/lib/api';
import type { Settings } from '../../src/lib/types';
import { createApp } from '../helpers/app';
import { profile, settings } from '../helpers/fixtures';

vi.mock(import('../../src/lib/api'), () => import('../helpers/mock-api'));

function setup(initial: Settings = settings()) {
  const app = createApp({ settings: initial });
  const { container } = render(ProfileBar, { app });
  return { app, container, user: userEvent.setup() };
}

const select = () => screen.getByRole('combobox', { name: 'Aktives Profil' });
const nameField = () => screen.getByRole<HTMLInputElement>('textbox', { name: 'Name des Profils' });
const deleteButton = () => screen.getByRole('button', { name: /^Löschen/ });

describe('ProfileBar', () => {
  it('shows the active profile', () => {
    setup();

    expect(screen.getByRole('region', { name: 'Profil' })).toBeInTheDocument();
    expect(select()).toHaveValue('office');
    expect(screen.getAllByRole('option').map((option) => option.textContent)).toEqual([
      'Büro',
      'Feierabend',
    ]);
    expect(nameField()).toHaveValue('Büro');
    expect(nameField()).toHaveAttribute('maxlength', '40');
  });

  it('switches the active profile', async () => {
    const { app, user } = setup();

    await user.selectOptions(select(), 'Feierabend');

    expect(app.settings.activeProfileId).toBe('evening');
    expect(nameField()).toHaveValue('Feierabend');
  });

  describe('name', () => {
    it('renames while typing, saves only trimmed names and tidies the field on leaving', async () => {
      const { app, user } = setup();

      await user.clear(nameField());
      await user.type(nameField(), '  Home office ');
      // Saved as it is if the window closes now; the field keeps what was typed.
      expect(app.activeProfile.name).toBe('Home office');
      expect(nameField()).toHaveValue('  Home office ');

      await user.tab();
      expect(app.activeProfile.name).toBe('Home office');
      expect(nameField()).toHaveValue('Home office');
    });

    it('refuses an empty name and explains why', async () => {
      const { app, user } = setup();

      await user.clear(nameField());
      await user.type(nameField(), '   ');
      await user.tab();

      expect(app.activeProfile.name).toBe('Büro');
      expect(nameField()).toHaveValue('   ');
      expect(nameField()).toHaveAttribute('aria-invalid', 'true');
      expect(nameField()).toHaveAccessibleDescription('Bitte gib dem Profil einen Namen.');
    });

    it('announces name errors through a region that is always there', async () => {
      const { container, user } = setup();
      const live = container.querySelector('.field-error[aria-live="polite"]');
      expect(live).toBeEmptyDOMElement();

      await user.clear(nameField());

      expect(live).toHaveTextContent('Bitte gib dem Profil einen Namen.');
      expect(nameField()).toHaveAccessibleDescription('Bitte gib dem Profil einen Namen.');
    });

    it('forgets an invalid draft when another profile is chosen', async () => {
      const { user } = setup();
      await user.clear(nameField());

      await user.selectOptions(select(), 'Feierabend');

      expect(nameField()).toHaveValue('Feierabend');
      expect(nameField()).toHaveAttribute('aria-invalid', 'false');
      expect(nameField()).not.toHaveAccessibleDescription();
    });
  });

  it('adds a new profile and puts the focus into its name', async () => {
    const { app, user } = setup();

    await user.click(screen.getByRole('button', { name: 'Neues Profil' }));

    expect(app.activeProfile.name).toBe('Neues Profil');
    expect(app.settings.profiles).toHaveLength(3);
    expect(app.announcer.current?.text).toBe('Profil „Neues Profil“ ist angelegt und aktiv.');
    await waitFor(() => {
      expect(nameField()).toHaveFocus();
    });
    expect(nameField().selectionStart).toBe(0);
    expect(nameField().selectionEnd).toBe('Neues Profil'.length);
  });

  it('duplicates the active profile', async () => {
    const { app, user } = setup();

    await user.click(screen.getByRole('button', { name: 'Duplizieren: Profil „Büro“' }));

    expect(app.activeProfile.name).toBe('Büro (Kopie)');
    expect(app.activeProfile.rules).toHaveLength(1);
    expect(app.announcer.current?.text).toBe('Profil „Büro (Kopie)“ ist angelegt und aktiv.');
  });

  describe('deleting', () => {
    it('asks first and keeps the profile when the answer is no', async () => {
      vi.mocked(api.confirmAction).mockResolvedValueOnce(false);
      const { app, user } = setup();

      await user.click(deleteButton());

      expect(api.confirmAction).toHaveBeenCalledWith(
        'Profil „Büro“ mit allen Programmen löschen?',
        'Löschen',
      );
      expect(app.settings.profiles).toHaveLength(2);
    });

    it('deletes the profile and returns the focus to the profile choice', async () => {
      const { app, user } = setup();

      await user.click(deleteButton());

      expect(app.settings.profiles.map(({ name }) => name)).toEqual(['Feierabend']);
      expect(app.announcer.current?.text).toBe(
        'Profil „Büro“ ist gelöscht. Aktiv ist jetzt „Feierabend“.',
      );
      expect(select()).toHaveFocus();
    });

    it('cannot delete the last profile and says so', () => {
      setup(settings({ profiles: [profile()] }));

      expect(deleteButton()).toBeDisabled();
      expect(deleteButton()).toHaveAccessibleDescription('Ein Profil bleibt immer.');
    });

    it('can delete while there is more than one profile', () => {
      setup();

      expect(deleteButton()).toBeEnabled();
      expect(deleteButton()).not.toHaveAccessibleDescription();
    });
  });
});
