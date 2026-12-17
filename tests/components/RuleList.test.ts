import { render, screen, waitFor, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { tick } from 'svelte';
import { describe, expect, it, vi } from 'vitest';
import RuleList from '../../src/components/RuleList.svelte';
import * as api from '../../src/lib/api';
import type { Rule } from '../../src/lib/types';
import { createApp } from '../helpers/app';
import { axeViolations } from '../helpers/axe';
import { OUTLOOK, profile, rule, settings, TEAMS, WORD } from '../helpers/fixtures';

vi.mock(import('../../src/lib/api'), () => import('../helpers/mock-api'));

const wordRule = rule({ id: 'rule-word', program: WORD });
const outlookRule = rule({ id: 'rule-outlook', program: OUTLOOK });

function setup(rules: Rule[] = [rule()]) {
  const app = createApp({ settings: settings({ profiles: [profile({ rules })] }) });
  const view = render(RuleList, { app });
  return { app, user: userEvent.setup(), ...view };
}

const addButton = () => screen.getByRole('button', { name: 'Programm hinzufügen' });
const heading = (name: string) => screen.getByRole('heading', { level: 3, name });

describe('RuleList', () => {
  it('invites to add a program while the profile has none', async () => {
    const { container } = setup([]);

    expect(screen.getByRole('heading', { level: 2, name: 'Programme' })).toBeInTheDocument();
    expect(screen.getByText('Noch ganz still hier.')).toBeInTheDocument();
    expect(screen.getByText(/In „Büro“ ist noch kein Programm/)).toBeInTheDocument();
    expect(screen.queryByRole('list')).not.toBeInTheDocument();
    expect(addButton()).toBeInTheDocument();
    expect(await axeViolations(container)).toEqual([]);
  });

  it('shows one numbered card per program', () => {
    setup([rule(), wordRule]);

    const cards = within(screen.getByRole('list')).getAllByRole('article');
    expect(cards.map((card) => card.getAttribute('aria-labelledby') !== null)).toEqual([
      true,
      true,
    ]);
    expect(screen.getByText('CH 1')).toBeInTheDocument();
    expect(screen.getByText('CH 2')).toBeInTheDocument();
  });

  describe('adding', () => {
    it('adds the picked program and moves the focus to its card', async () => {
      vi.mocked(api.listRunningPrograms).mockResolvedValue([TEAMS, WORD]);
      const { app, user } = setup();

      await user.click(addButton());
      const dialog = screen.getByRole('dialog', { name: 'Programm hinzufügen' });
      expect(dialog).toHaveAttribute('open');
      const word = await within(dialog).findByRole('option', { name: /Microsoft Word/ });
      expect(within(dialog).getByRole('option', { name: /Microsoft Teams/ })).toHaveAttribute(
        'aria-disabled',
        'true',
      );

      await user.click(word);

      expect(app.activeProfile.rules.map(({ program }) => program.id)).toEqual([TEAMS.id, WORD.id]);
      expect(app.activeProfile.rules[1]?.onStart?.source).toEqual({
        kind: 'builtin',
        id: 'fanfare',
      });
      expect(app.announcer.current?.text).toBe('Microsoft Word ist dabei.');
      await waitFor(() => {
        expect(heading('Microsoft Word')).toHaveFocus();
      });

      // Every edit replaces the rule object; the focus must stay where the user is.
      const exitSound = screen.getByRole('checkbox', {
        name: 'Sound abspielen beim Schließen von Microsoft Word',
      });
      await user.click(exitSound);
      await tick();
      expect(app.activeProfile.rules[1]?.onExit).not.toBeNull();
      expect(exitSound).toHaveFocus();
    });

    it('adds a program from a program file', async () => {
      vi.mocked(api.pickProgramFile).mockResolvedValueOnce('C:\\Programme\\Word\\winword.exe');
      const { app, user } = setup();

      await user.click(addButton());
      await user.click(screen.getByRole('button', { name: 'Programmdatei wählen …' }));

      expect(api.pickProgramFile).toHaveBeenCalledWith('windows');
      expect(app.activeProfile.rules.map(({ program }) => program.id)).toEqual([TEAMS.id, WORD.id]);
    });

    it('returns the focus to the button when the dialog is cancelled', async () => {
      const { app, user } = setup();

      await user.click(addButton());
      await user.click(screen.getByRole('button', { name: 'Abbrechen' }));

      expect(addButton()).toHaveFocus();
      expect(app.activeProfile.rules).toHaveLength(1);
    });
  });

  describe('removing', () => {
    it('asks first and keeps the program when the answer is no', async () => {
      vi.mocked(api.confirmAction).mockResolvedValueOnce(false);
      const { app, user } = setup();

      await user.click(screen.getByRole('button', { name: 'Microsoft Teams entfernen' }));

      expect(api.confirmAction).toHaveBeenCalledWith(
        'Microsoft Teams mit seinen Sounds aus „Büro“ entfernen?',
        'Entfernen',
      );
      expect(app.activeProfile.rules).toHaveLength(1);
    });

    it('removes the program and focuses the next card', async () => {
      const { app, user } = setup([rule(), wordRule, outlookRule]);

      await user.click(screen.getByRole('button', { name: 'Microsoft Word entfernen' }));

      expect(app.activeProfile.rules.map(({ id }) => id)).toEqual(['rule-teams', 'rule-outlook']);
      expect(app.announcer.current?.text).toBe('Microsoft Word ist aus „Büro“ entfernt.');
      await waitFor(() => {
        expect(heading('Outlook')).toHaveFocus();
      });

      const mute = screen.getByRole('checkbox', {
        name: 'Programm Outlook stummschalten, solange der Start-Sound läuft',
      });
      await user.click(mute);
      await tick();
      expect(mute).toHaveFocus();
    });

    it('removes from the profile that was asked about, even if the tray switched it', async () => {
      let answer: (confirmed: boolean) => void = () => undefined;
      vi.mocked(api.confirmAction).mockReturnValueOnce(
        new Promise((resolve) => {
          answer = resolve;
        }),
      );
      const twoProfiles = settings({
        profiles: [
          profile({ rules: [rule(), wordRule] }),
          { id: 'evening', name: 'Feierabend', rules: [outlookRule] },
        ],
      });
      const app = createApp({ settings: twoProfiles });
      render(RuleList, { app });
      const user = userEvent.setup();

      await user.click(screen.getByRole('button', { name: 'Microsoft Teams entfernen' }));
      app.applyTrayChange({ ...twoProfiles, activeProfileId: 'evening' });
      answer(true);

      await waitFor(() => {
        expect(app.settings.profiles[0]?.rules.map(({ id }) => id)).toEqual(['rule-word']);
      });
      expect(app.settings.profiles[1]?.rules.map(({ id }) => id)).toEqual(['rule-outlook']);
      expect(app.activeProfile.id).toBe('evening');
      expect(app.announcer.current?.text).toBe('Microsoft Teams ist aus „Büro“ entfernt.');
      await waitFor(() => {
        expect(addButton()).toHaveFocus();
      });
    });

    it('focuses the previous card when the last one is removed', async () => {
      const { user } = setup([rule(), wordRule]);

      await user.click(screen.getByRole('button', { name: 'Microsoft Word entfernen' }));

      await waitFor(() => {
        expect(heading('Microsoft Teams')).toHaveFocus();
      });
    });

    it('focuses "Programm hinzufügen" when no card is left', async () => {
      const { user } = setup();

      await user.click(screen.getByRole('button', { name: 'Microsoft Teams entfernen' }));

      await waitFor(() => {
        expect(addButton()).toHaveFocus();
      });
      expect(screen.getByText('Noch ganz still hier.')).toBeInTheDocument();
    });
  });
});
