import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { tick } from 'svelte';
import { describe, expect, it, vi } from 'vitest';
import ProgramPicker from '../../src/components/ProgramPicker.svelte';
import * as api from '../../src/lib/api';
import type { Platform, Program } from '../../src/lib/types';
import { axeViolations } from '../helpers/axe';
import { OUTLOOK, TEAMS, WORD } from '../helpers/fixtures';

vi.mock(import('../../src/lib/api'), () => import('../helpers/mock-api'));

/** Calls the exported `show()`; type-aware linting cannot see into Svelte components. */
function show(view: { component: unknown }): void {
  (view.component as { show(): void }).show();
}

async function open(options: { programs?: Program[]; taken?: string[]; platform?: Platform } = {}) {
  vi.mocked(api.listRunningPrograms).mockResolvedValue(options.programs ?? [WORD, TEAMS, OUTLOOK]);
  const onclose = vi.fn<(program: Program | null) => void>();
  const view = render(ProgramPicker, {
    platform: options.platform ?? 'windows',
    takenIds: new Set(options.taken ?? []),
    onclose,
  });
  show(view);
  const user = userEvent.setup();
  const dialog = screen.getByRole('dialog', { name: 'Programm hinzufügen' });
  const search = screen.getByRole('combobox', { name: 'Laufende Programme durchsuchen' });
  await waitFor(() => {
    expect(api.listRunningPrograms).toHaveBeenCalled();
  });
  return { ...view, onclose, user, dialog, search };
}

const options = () => screen.queryAllByRole('option');
const status = () => within(screen.getByRole('dialog')).getByRole('status');

describe('ProgramPicker', () => {
  it('opens as a modal dialog with the focus in the search field', async () => {
    const { dialog, search } = await open();

    expect(dialog).toHaveAttribute('open');
    expect(dialog).toHaveAccessibleDescription(
      'Such ein laufendes Programm aus oder wähle eine Programmdatei.',
    );
    expect(search).toHaveFocus();
  });

  it('says that it is loading', async () => {
    vi.mocked(api.listRunningPrograms).mockReturnValue(new Promise(() => undefined));
    const view = render(ProgramPicker, {
      platform: 'windows',
      takenIds: new Set<string>(),
      onclose: vi.fn(),
    });

    show(view);

    expect(await screen.findByText('Suche laufende Programme …')).toBeInTheDocument();
    expect(screen.getByRole('combobox')).toHaveAttribute('aria-expanded', 'false');
  });

  it('lists the running programs alphabetically', async () => {
    const { search } = await open();

    await waitFor(() => {
      expect(options()).toHaveLength(3);
    });
    expect(options().map((option) => option.textContent)).toEqual([
      expect.stringContaining('Microsoft Teams'),
      expect.stringContaining('Microsoft Word'),
      expect.stringContaining('Outlook'),
    ]);
    expect(status()).toHaveTextContent('3 Programme');
    expect(search).toHaveAttribute('aria-expanded', 'true');
    expect(search).toHaveAttribute('aria-autocomplete', 'list');
    expect(search).toHaveAttribute('aria-controls', screen.getByRole('listbox').id);
    expect(search).not.toHaveAttribute('aria-activedescendant');
  });

  it('has no accessibility violations', async () => {
    const { dialog } = await open({ taken: ['ms-teams.exe'] });
    await waitFor(() => {
      expect(options()).toHaveLength(3);
    });

    expect(await axeViolations(dialog)).toEqual([]);
  });

  describe('filtering', () => {
    it('filters by name or id, ignoring case', async () => {
      const { search, user } = await open();
      await waitFor(() => {
        expect(options()).toHaveLength(3);
      });

      await user.type(search, 'MICROSOFT');
      expect(options()).toHaveLength(2);

      await user.clear(search);
      await user.type(search, 'outlook.EXE');
      expect(options()).toHaveLength(1);
      expect(status()).toHaveTextContent('1 Programm');
    });

    it('says when nothing matches', async () => {
      const { search, user } = await open();
      await waitFor(() => {
        expect(options()).toHaveLength(3);
      });

      await user.type(search, ' excel ');

      expect(options()).toHaveLength(0);
      expect(status()).toHaveTextContent('Kein laufendes Programm passt zu „excel“.');
      expect(search).toHaveAttribute('aria-expanded', 'false');
    });

    it('says when no programs run at all', async () => {
      await open({ programs: [] });

      await waitFor(() => {
        expect(status()).toHaveTextContent('Gerade laufen keine Programme, die ich erkenne.');
      });
    });
  });

  describe('keyboard', () => {
    async function ready() {
      const opened = await open();
      await waitFor(() => {
        expect(options()).toHaveLength(3);
      });
      return opened;
    }

    function expectActive(search: HTMLElement, name: string) {
      const active = screen.getByRole('option', { selected: true });
      expect(active).toHaveTextContent(name);
      expect(search).toHaveAttribute('aria-activedescendant', active.id);
    }

    it('moves through the options with the arrow keys, wrapping around', async () => {
      const { search, user } = await ready();

      await user.keyboard('{ArrowDown}');
      expectActive(search, 'Microsoft Teams');
      await user.keyboard('{ArrowDown}{ArrowDown}');
      expectActive(search, 'Outlook');
      await user.keyboard('{ArrowDown}');
      expectActive(search, 'Microsoft Teams');
      await user.keyboard('{ArrowUp}');
      expectActive(search, 'Outlook');
    });

    it('jumps with Home and End once an option is active', async () => {
      const { search, user } = await ready();

      await user.keyboard('{ArrowUp}{Home}');
      expectActive(search, 'Microsoft Teams');
      await user.keyboard('{End}');
      expectActive(search, 'Outlook');
    });

    it('leaves Home and End to the text field before that', async () => {
      const { search, user } = await ready();

      await user.keyboard('{Home}');

      expect(screen.queryByRole('option', { selected: true })).not.toBeInTheDocument();
      expect(search).not.toHaveAttribute('aria-activedescendant');
    });

    it('starts over after typing', async () => {
      const { search, user } = await ready();

      await user.keyboard('{ArrowDown}');
      await user.type(search, 'o');

      expect(search).not.toHaveAttribute('aria-activedescendant');
    });

    it('picks the active option with Enter', async () => {
      const { dialog, onclose, user } = await ready();

      await user.keyboard('{ArrowDown}{ArrowDown}{Enter}');

      expect(onclose).toHaveBeenCalledWith(WORD);
      expect(dialog).not.toHaveAttribute('open');
    });

    it('ignores Enter without an active option', async () => {
      const { dialog, onclose, user } = await ready();

      await user.keyboard('{Enter}');

      expect(onclose).not.toHaveBeenCalled();
      expect(dialog).toHaveAttribute('open');
    });

    it('also handles keys when an option itself has the focus', async () => {
      const { search, user } = await ready();
      options()[1]?.focus();

      await user.keyboard('{ArrowDown}');

      expectActive(search, 'Microsoft Teams');
    });
  });

  it('picks a program by click and keeps the focus in the search field meanwhile', async () => {
    const { onclose, user } = await open();
    await waitFor(() => {
      expect(options()).toHaveLength(3);
    });
    const outlook = screen.getByRole('option', { name: /Outlook/ });

    const pointerDown = new Event('pointerdown', { bubbles: true, cancelable: true });
    outlook.dispatchEvent(pointerDown);
    expect(pointerDown.defaultPrevented).toBe(true);

    await user.click(outlook);

    expect(onclose).toHaveBeenCalledWith(OUTLOOK);
  });

  it('shows programs that are already in the profile but does not add them twice', async () => {
    const { dialog, onclose, user } = await open({ taken: ['ms-teams.exe'] });
    await waitFor(() => {
      expect(options()).toHaveLength(3);
    });
    const teams = screen.getByRole('option', { name: /Microsoft Teams/ });

    expect(teams).toHaveAttribute('aria-disabled', 'true');
    expect(teams).toHaveTextContent('schon dabei');

    await user.click(teams);
    await user.keyboard('{ArrowDown}{Enter}');

    expect(onclose).not.toHaveBeenCalled();
    expect(dialog).toHaveAttribute('open');
    expect(within(dialog).getAllByRole('alert').at(-1)).toHaveTextContent(
      'Microsoft Teams ist schon in diesem Profil.',
    );
  });

  describe('loading errors', () => {
    it('explains the error and loads again on request', async () => {
      vi.mocked(api.listRunningPrograms)
        .mockRejectedValueOnce({ code: 'x', message: 'Zugriff verweigert.' })
        .mockResolvedValueOnce([WORD]);
      const view = render(ProgramPicker, {
        platform: 'windows',
        takenIds: new Set<string>(),
        onclose: vi.fn(),
      });
      const user = userEvent.setup();
      show(view);

      expect(
        await screen.findByText(
          'Die laufenden Programme lassen sich nicht laden: Zugriff verweigert.',
        ),
      ).toBeInTheDocument();
      expect(status()).toHaveTextContent('');

      await user.click(screen.getByRole('button', { name: 'Erneut versuchen' }));

      await waitFor(() => {
        expect(options()).toHaveLength(1);
      });
      expect(screen.queryByRole('button', { name: 'Erneut versuchen' })).not.toBeInTheDocument();
    });

    it('names unknown errors', async () => {
      vi.mocked(api.listRunningPrograms).mockRejectedValueOnce(new Error('intern'));
      const view = render(ProgramPicker, {
        platform: 'windows',
        takenIds: new Set<string>(),
        onclose: vi.fn(),
      });

      show(view);

      expect(
        await screen.findByText(
          'Die laufenden Programme lassen sich nicht laden: Unbekannter Fehler.',
        ),
      ).toBeInTheDocument();
    });
  });

  describe('closing', () => {
    it('closes on Escape without a result', async () => {
      const { dialog, onclose } = await open();

      await fireEvent(dialog, new Event('cancel', { cancelable: true }));

      expect(dialog).not.toHaveAttribute('open');
      expect(onclose).toHaveBeenCalledWith(null);
    });

    it('closes with "Abbrechen" without a result', async () => {
      const { onclose, user } = await open();

      await user.click(screen.getByRole('button', { name: 'Abbrechen' }));

      expect(onclose).toHaveBeenCalledWith(null);
    });

    it('starts fresh when opened again', async () => {
      const { search, user, ...view } = await open({ taken: ['outlook.exe'] });
      await waitFor(() => {
        expect(options()).toHaveLength(3);
      });
      await user.type(search, 'outlook');
      await user.keyboard('{ArrowDown}{Enter}');
      await user.click(screen.getByRole('button', { name: 'Abbrechen' }));

      show(view);
      await tick();

      expect(search).toHaveValue('');
      expect(within(screen.getByRole('dialog')).getAllByRole('alert').at(-1)).toHaveTextContent('');
    });
  });

  describe('program file', () => {
    it('adds the program of a chosen file', async () => {
      vi.mocked(api.pickProgramFile).mockResolvedValueOnce('C:\\Programme\\Word\\winword.exe');
      const { onclose, user } = await open({ platform: 'macos' });

      await user.click(screen.getByRole('button', { name: 'Programmdatei wählen …' }));

      expect(api.pickProgramFile).toHaveBeenCalledWith('macos');
      expect(api.programFromPath).toHaveBeenCalledWith('C:\\Programme\\Word\\winword.exe');
      expect(onclose).toHaveBeenCalledWith(WORD);
    });

    it('does nothing when the file dialog is cancelled', async () => {
      const { dialog, onclose, user } = await open();

      await user.click(screen.getByRole('button', { name: 'Programmdatei wählen …' }));

      expect(api.programFromPath).not.toHaveBeenCalled();
      expect(onclose).not.toHaveBeenCalled();
      expect(dialog).toHaveAttribute('open');
    });

    it('explains files that are no program', async () => {
      vi.mocked(api.pickProgramFile).mockResolvedValueOnce('/home/me/notes.txt');
      vi.mocked(api.programFromPath).mockRejectedValueOnce({
        code: 'unknown_program',
        message: 'Das ist kein Programm.',
      });
      const { dialog, onclose, user } = await open();

      await user.click(screen.getByRole('button', { name: 'Programmdatei wählen …' }));

      expect(onclose).not.toHaveBeenCalled();
      expect(within(dialog).getAllByRole('alert').at(-1)).toHaveTextContent(
        'Das ist kein Programm.',
      );
    });

    it('has a fallback text for unexpected errors', async () => {
      vi.mocked(api.pickProgramFile).mockRejectedValueOnce(undefined);
      const { dialog, user } = await open();

      await user.click(screen.getByRole('button', { name: 'Programmdatei wählen …' }));

      expect(within(dialog).getAllByRole('alert').at(-1)).toHaveTextContent(
        'Mit dieser Datei kann ich leider nichts anfangen.',
      );
    });

    it('does not add a program from a file twice', async () => {
      vi.mocked(api.pickProgramFile).mockResolvedValueOnce('/usr/bin/winword');
      const { onclose, user } = await open({ taken: ['WINWORD.EXE'.toLowerCase()] });

      await user.click(screen.getByRole('button', { name: 'Programmdatei wählen …' }));

      expect(onclose).not.toHaveBeenCalled();
      expect(screen.getByText('Microsoft Word ist schon in diesem Profil.')).toBeInTheDocument();
    });
  });
});
