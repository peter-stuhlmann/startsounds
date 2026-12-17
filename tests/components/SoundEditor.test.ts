import { fireEvent, render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import SoundEditor from '../../src/components/SoundEditor.svelte';
import * as api from '../../src/lib/api';
import { dropZoneAt } from '../../src/lib/drop-zone';
import type { SoundSlot } from '../../src/lib/settings';
import type { SoundSpec } from '../../src/lib/types';
import { BUILTIN_SOUNDS, sound } from '../helpers/fixtures';

vi.mock(import('../../src/lib/api'), () => import('../helpers/mock-api'));

interface Options {
  slot?: SoundSlot;
  sound?: SoundSpec | null;
  testing?: boolean;
  playing?: boolean;
  dropActive?: boolean;
}

function setup(options: Options = {}) {
  const props = {
    zone: 'start:rule-teams',
    slot: options.slot ?? 'start',
    programName: 'Microsoft Teams',
    sound: options.sound === undefined ? sound() : options.sound,
    builtinSounds: BUILTIN_SOUNDS,
    testing: options.testing ?? false,
    playing: options.playing ?? false,
    dropActive: options.dropActive ?? false,
    onchange: vi.fn<(sound: SoundSpec | null) => void>(),
    ontest: vi.fn<(sound: SoundSpec) => void>(),
    onstop: vi.fn<() => void>(),
  };
  const view = render(SoundEditor, props);
  const user = userEvent.setup();
  /** Feeds the last change back in, like the parent does. */
  const applyLastChange = async () => {
    const next = props.onchange.mock.lastCall?.[0];
    await view.rerender({ sound: next ?? null });
  };
  return { ...props, ...view, user, applyLastChange };
}

const fileSound = (path: string) => sound({ source: { kind: 'file', path } });

describe('SoundEditor', () => {
  it('is a group named after its slot', () => {
    setup({ slot: 'exit' });

    expect(screen.getByRole('group', { name: 'Beim Schließen' })).toBeInTheDocument();
  });

  it('gives every control a name that says which program and slot it belongs to', () => {
    setup();

    expect(
      screen.getByRole('checkbox', { name: 'Sound abspielen beim Start von Microsoft Teams' }),
    ).toBeChecked();
    expect(
      screen.getByRole('combobox', { name: 'Sound beim Start von Microsoft Teams' }),
    ).toHaveValue('tada');
    expect(
      screen.getByRole('slider', { name: 'Lautstärke beim Start von Microsoft Teams' }),
    ).toHaveValue('70');
    expect(
      screen.getByRole('spinbutton', {
        name: 'Höchstens (Sekunden) beim Start von Microsoft Teams',
      }),
    ).toHaveValue(10);
    expect(
      screen.getByRole('button', { name: 'Sound beim Start von Microsoft Teams testen' }),
    ).toHaveTextContent('Testen');
  });

  it('shows the volume as text and tells screen readers the unit only once', () => {
    setup();

    // An <output> is a live region: hidden, so the value is not read twice.
    expect(screen.getByText('70 %')).toHaveAttribute('aria-hidden', 'true');
    expect(screen.getByRole('slider')).toHaveAttribute('aria-valuetext', '70 Prozent');
  });

  it('lists the built-in sounds and the own file option', () => {
    setup();

    const select = screen.getByRole('combobox');
    const group = within(select).getByRole('group', { name: 'Mitgeliefert' });
    expect(within(group).getAllByRole('option')).toHaveLength(6);
    expect(within(select).getByRole('option', { name: 'Eigene Datei …' })).toBeInTheDocument();
  });

  it('follows renamed built-in sounds', async () => {
    const { rerender } = setup();

    await rerender({
      builtinSounds: BUILTIN_SOUNDS.map((builtin) => ({ ...builtin, name: `${builtin.name}!` })),
    });

    expect(screen.getByRole('option', { name: 'Tada!' })).toHaveValue('tada');
  });

  it('marks itself as drop zone', () => {
    const { container } = setup();
    const label = screen.getByText('Lautstärke');
    Object.defineProperty(document, 'elementFromPoint', { value: () => label, configurable: true });

    expect(dropZoneAt({ x: 1, y: 1 }, 1, container.ownerDocument)).toBe('start:rule-teams');
  });

  describe('switching on and off', () => {
    it('hides the details while the sound is off', () => {
      setup({ sound: null });

      expect(screen.getByRole('checkbox')).not.toBeChecked();
      expect(screen.queryByRole('combobox')).not.toBeInTheDocument();
      expect(screen.queryByRole('button')).not.toBeInTheDocument();
    });

    it('switches on with the default sound', async () => {
      const { user, onchange } = setup({ sound: null });

      await user.click(screen.getByRole('checkbox'));

      expect(onchange).toHaveBeenCalledWith({
        source: { kind: 'builtin', id: 'fanfare' },
        volumePercent: 80,
        maxSeconds: 15,
      });
    });

    it('restores the previous sound when switched on again', async () => {
      const own = fileSound('/music/intro.mp3');
      const { user, onchange, applyLastChange } = setup({ sound: own });

      await user.click(screen.getByRole('checkbox'));
      expect(onchange).toHaveBeenLastCalledWith(null);
      await applyLastChange();

      await user.click(screen.getByRole('checkbox'));
      expect(onchange).toHaveBeenLastCalledWith(own);
    });
  });

  describe('source', () => {
    it('chooses a built-in sound', async () => {
      const { user, onchange } = setup();

      await user.selectOptions(screen.getByRole('combobox'), 'Boing');

      expect(onchange).toHaveBeenCalledWith({
        ...sound(),
        source: { kind: 'builtin', id: 'boing' },
      });
    });

    it('ignores unknown values', async () => {
      const { onchange } = setup();

      await fireEvent.change(screen.getByRole('combobox'), { target: { value: 'nope' } });

      expect(onchange).not.toHaveBeenCalled();
    });

    it('waits for a file before changing the settings when "Eigene Datei …" is chosen', async () => {
      const { user, onchange } = setup();

      await user.selectOptions(screen.getByRole('combobox'), 'Eigene Datei …');

      expect(onchange).not.toHaveBeenCalled();
      expect(screen.getByText('Noch keine Datei gewählt')).toBeInTheDocument();
      expect(
        screen.getByRole('button', { name: 'Sound beim Start von Microsoft Teams testen' }),
      ).toBeDisabled();
    });

    it('stays at "Eigene Datei …" when something else changes before a file is picked', async () => {
      const { user, onchange, applyLastChange } = setup();
      await user.selectOptions(screen.getByRole('combobox'), 'Eigene Datei …');

      await fireEvent.input(screen.getByRole('slider'), { target: { value: '40' } });
      await applyLastChange();

      expect(onchange).toHaveBeenLastCalledWith({ ...sound(), volumePercent: 40 });
      expect(screen.getByRole('combobox')).toHaveValue('file');
      expect(screen.getByText('Noch keine Datei gewählt')).toBeInTheDocument();
    });

    it('goes back to a built-in sound after "Eigene Datei …"', async () => {
      const { user, onchange } = setup();
      await user.selectOptions(screen.getByRole('combobox'), 'Eigene Datei …');

      await user.selectOptions(screen.getByRole('combobox'), 'Tada');

      expect(screen.queryByText('Noch keine Datei gewählt')).not.toBeInTheDocument();
      expect(onchange).toHaveBeenLastCalledWith(sound());
    });

    it('picks a file', async () => {
      vi.mocked(api.pickSoundFile).mockResolvedValueOnce('C:\\Musik\\intro.mp3');
      const { user, onchange } = setup();
      await user.selectOptions(screen.getByRole('combobox'), 'Eigene Datei …');

      await user.click(
        screen.getByRole('button', {
          name: 'Datei wählen … für den Sound beim Start von Microsoft Teams',
        }),
      );

      expect(onchange).toHaveBeenCalledWith(fileSound('C:\\Musik\\intro.mp3'));
    });

    it('keeps everything when the file dialog is cancelled', async () => {
      const { user, onchange } = setup();
      await user.selectOptions(screen.getByRole('combobox'), 'Eigene Datei …');

      await user.click(screen.getByRole('button', { name: /^Datei wählen/ }));

      expect(api.pickSoundFile).toHaveBeenCalledOnce();
      expect(onchange).not.toHaveBeenCalled();
    });

    it('shows the chosen file name and the full path as tooltip', () => {
      setup({ sound: fileSound('/home/me/sounds/intro.mp3') });

      expect(screen.getByRole('combobox')).toHaveValue('file');
      const name = screen.getByText('intro.mp3');
      expect(name).toHaveAttribute('title', '/home/me/sounds/intro.mp3');
      expect(screen.getByRole('button', { name: /^Datei wählen/ })).toHaveAccessibleDescription(
        'intro.mp3',
      );
      expect(screen.getByRole('button', { name: /testen$/ })).toBeEnabled();
    });
  });

  describe('volume and duration', () => {
    it('changes the volume', async () => {
      const { onchange } = setup();

      await fireEvent.input(screen.getByRole('slider'), { target: { value: '35' } });

      expect(onchange).toHaveBeenCalledWith({ ...sound(), volumePercent: 35 });
    });

    it('changes the maximum duration while typing', async () => {
      const { user, onchange } = setup();
      const seconds = screen.getByRole('spinbutton');

      await user.clear(seconds);
      await user.type(seconds, '45');

      expect(onchange).toHaveBeenLastCalledWith({ ...sound(), maxSeconds: 45 });
      expect(seconds).toHaveAccessibleDescription('0 = ganz abspielen');
    });

    it('does not report an unchanged duration', async () => {
      const { onchange } = setup();

      await fireEvent.input(screen.getByRole('spinbutton'), { target: { value: '10' } });

      expect(onchange).not.toHaveBeenCalled();
    });

    it('explains invalid durations and restores the saved value on leaving the field', async () => {
      const { user, onchange, container } = setup();
      const seconds = screen.getByRole('spinbutton');
      // The error is announced through a live region that exists before the error does.
      const live = container.querySelector('.field-error[aria-live="polite"]');
      expect(live).toBeEmptyDOMElement();

      await user.clear(seconds);
      await user.type(seconds, '900');

      expect(onchange).not.toHaveBeenCalledWith(expect.objectContaining({ maxSeconds: 900 }));
      expect(seconds).toHaveAttribute('aria-invalid', 'true');
      expect(seconds).toHaveAccessibleDescription(
        '0 = ganz abspielen Bitte eine ganze Zahl von 0 bis 600.',
      );
      expect(live).toHaveTextContent('Bitte eine ganze Zahl von 0 bis 600.');

      await user.tab();
      expect(seconds).toHaveValue(10);
      expect(seconds).toHaveAttribute('aria-invalid', 'false');
    });
  });

  describe('testing', () => {
    it('starts a test with the current sound', async () => {
      const { user, ontest } = setup();

      await user.click(screen.getByRole('button', { name: /testen$/ }));

      expect(ontest).toHaveBeenCalledWith(sound());
    });

    it('turns into a stop button while its test is playing, with dancing bars', async () => {
      const { user, onstop, container } = setup({ testing: true, playing: true });

      const stop = screen.getByRole('button', {
        name: 'Sound beim Start von Microsoft Teams stoppen',
      });
      expect(stop).toHaveTextContent('Stoppen');
      expect(container.querySelector('.eq--playing')).not.toBeNull();

      await user.click(stop);
      expect(onstop).toHaveBeenCalledOnce();
    });

    it('keeps the bars still while nothing plays', () => {
      const { container } = setup({ testing: true, playing: false });

      expect(container.querySelector('.eq--playing')).toBeNull();
    });
  });

  it('shows where to drop while files are dragged over it', () => {
    setup({ dropActive: true });

    expect(screen.getByText('Hier loslassen')).toHaveAttribute('aria-hidden', 'true');
  });
});
