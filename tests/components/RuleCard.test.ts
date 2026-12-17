import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { tick } from 'svelte';
import { describe, expect, it, vi } from 'vitest';
import RuleCard from '../../src/components/RuleCard.svelte';
import * as api from '../../src/lib/api';
import type { Capabilities, Rule } from '../../src/lib/types';
import { createApp } from '../helpers/app';
import { capabilities, profile, rule, settings, sound } from '../helpers/fixtures';

vi.mock(import('../../src/lib/api'), () => import('../helpers/mock-api'));

function setup(options: { rule?: Rule; capabilities?: Capabilities } = {}) {
  const current = options.rule ?? rule();
  const app = createApp({
    settings: settings({ profiles: [profile({ rules: [current] })] }),
    capabilities: options.capabilities ?? capabilities(),
  });
  const onremove = vi.fn();
  const view = render(RuleCard, { app, rule: current, channel: 2, onremove });
  /** The card shows the rule from the app, like RuleList does. */
  const sync = () => view.rerender({ rule: app.activeProfile.rules[0] ?? current });
  return { app, onremove, user: userEvent.setup(), sync, ...view };
}

const startSound = () =>
  screen.getByRole('checkbox', { name: 'Sound abspielen beim Start von Microsoft Teams' });

const mute = () =>
  screen.getByRole('checkbox', {
    name: 'Programm Microsoft Teams stummschalten, solange der Start-Sound läuft',
  });

describe('RuleCard', () => {
  it('is an article named after the program and shows its id', () => {
    setup();

    expect(screen.getByRole('article', { name: 'Microsoft Teams' })).toBeInTheDocument();
    expect(screen.getByRole('heading', { level: 3, name: 'Microsoft Teams' })).toBeInTheDocument();
    expect(screen.getByText('ms-teams.exe')).toBeInTheDocument();
    expect(screen.getByText('CH 2')).toHaveAttribute('aria-hidden', 'true');
  });

  it('has one sound editor for the start and one for the exit', () => {
    setup();

    expect(screen.getByRole('group', { name: 'Beim Start' })).toBeInTheDocument();
    expect(screen.getByRole('group', { name: 'Beim Schließen' })).toBeInTheDocument();
  });

  it('saves sound changes for this rule', async () => {
    const { app, user } = setup();

    await user.click(screen.getByRole('checkbox', { name: /beim Schließen von Microsoft Teams$/ }));

    expect(app.activeProfile.rules[0]?.onExit).toEqual({
      source: { kind: 'builtin', id: 'fanfare' },
      volumePercent: 80,
      maxSeconds: 15,
    });
  });

  it('tests and stops sounds through the app', async () => {
    const { app, user } = setup();

    await user.click(
      screen.getByRole('button', { name: 'Sound beim Start von Microsoft Teams testen' }),
    );
    expect(api.testSound).toHaveBeenCalledWith(sound());
    expect(app.activeTest).toBe('start:rule-teams');

    await user.click(
      screen.getByRole('button', { name: 'Sound beim Start von Microsoft Teams stoppen' }),
    );
    expect(api.stopSound).toHaveBeenCalledOnce();
  });

  it('highlights the drop zone under the pointer', async () => {
    const { app, container } = setup();

    app.dropZone = 'exit:rule-teams';
    await tick();

    expect(container.querySelector('.sound--exit.sound--drop')).not.toBeNull();
    expect(container.querySelector('.sound--start.sound--drop')).toBeNull();
  });

  describe('muting', () => {
    it('switches muting on and off', async () => {
      const { app, user, sync } = setup();

      expect(mute()).toBeEnabled();
      expect(mute()).not.toHaveAccessibleDescription();
      await user.click(mute());
      expect(app.activeProfile.rules[0]?.muteWhilePlaying).toBe(true);

      await sync();
      expect(mute()).toBeChecked();
    });

    it('comes back when the start sound is switched off and on again', async () => {
      const { app, user, sync } = setup({ rule: rule({ muteWhilePlaying: true }) });

      await user.click(startSound());
      await sync();
      expect(app.activeProfile.rules[0]?.muteWhilePlaying).toBe(false);
      expect(mute()).not.toBeChecked();

      await user.click(startSound());
      await sync();
      expect(app.activeProfile.rules[0]?.muteWhilePlaying).toBe(true);
      expect(mute()).toBeChecked();
    });

    it('stays off when it was off before the start sound was switched off', async () => {
      const { app, user, sync } = setup();

      await user.click(startSound());
      await sync();
      await user.click(startSound());
      await sync();

      expect(app.activeProfile.rules[0]?.onStart).toEqual(sound());
      expect(app.activeProfile.rules[0]?.muteWhilePlaying).toBe(false);
    });

    it('is only possible with a start sound', () => {
      setup({ rule: rule({ onStart: null }) });

      expect(mute()).toBeDisabled();
      expect(mute()).toHaveAccessibleDescription('Geht nur, wenn beim Start ein Sound spielt.');
    });

    it('explains why the system cannot mute', () => {
      setup({
        capabilities: capabilities({
          canMute: false,
          muteUnavailableReason: 'Erst ab macOS 14.2 möglich.',
        }),
      });

      expect(mute()).toBeDisabled();
      expect(mute()).toHaveAccessibleDescription('Erst ab macOS 14.2 möglich.');
    });

    it('has a general explanation when the backend gives no reason', () => {
      setup({ capabilities: capabilities({ canMute: false }) });

      expect(mute()).toHaveAccessibleDescription('Auf diesem System geht das leider nicht.');
    });
  });

  it('asks the list to remove it', async () => {
    const { onremove, user } = setup();

    await user.click(screen.getByRole('button', { name: 'Microsoft Teams entfernen' }));

    expect(onremove).toHaveBeenCalledOnce();
  });

  it('moves the focus to its heading on request, and only then', async () => {
    const { component, user, sync } = setup();
    const heading = screen.getByRole('heading', { level: 3 });

    // ESLint cannot see the types of Svelte components; `focus` is exported by the card.
    (component as { focus(): void }).focus();
    expect(heading).toHaveFocus();

    // Editing the card replaces its rule object; that must not pull the focus back.
    await user.click(mute());
    await sync();
    expect(mute()).toHaveFocus();
  });
});
